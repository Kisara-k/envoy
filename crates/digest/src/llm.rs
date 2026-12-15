//! The language model, asked for JSON that follows a schema. The only module that knows how a model
//! is reached. Three ways, chosen in Settings:
//!
//! - the owner's own Claude Code program, signed in with their Claude plan (`claude -p`, no tools);
//! - any OpenAI-compatible chat endpoint, which covers OpenRouter and a local Ollama;
//! - Anthropic's Messages API with an API key.
//!
//! The model is given no tools on any of them.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::io::AsyncWriteExt;

use serde_json::{Value, json};

use crate::error::{Error, Result};

const WHO: &str = "Anthropic";
const API_VERSION: &str = "2026-10-21";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

/// Tokens one request used.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spent {
    pub input: u64,
    pub output: u64,
}

const WAIT: Duration = Duration::from_secs(300);
/// Windows refuses a command line over 32,767 characters; a longer system text goes in with the
/// question instead.
const ARG_LIMIT: usize = 20_000;

#[derive(Clone)]
pub enum Client {
    /// Claude Code on this computer, using whatever the owner signed it in with.
    ClaudeCode {
        program: PathBuf,
    },
    /// `{base}/chat/completions`. `key` is absent for a local server.
    Compatible {
        http: reqwest::Client,
        base: String,
        key: Option<String>,
    },
    Anthropic {
        http: reqwest::Client,
        base: String,
        key: String,
    },
}

/// Where Claude Code is installed: on the search path, or where its installer puts it.
pub fn find_claude() -> Option<PathBuf> {
    let name = if cfg!(windows) { "claude.exe" } else { "claude" };
    let on_path = std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).map(|dir| dir.join(name)).collect::<Vec<_>>())
        .unwrap_or_default();
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    on_path.into_iter().chain(home.map(|h| h.join(".local").join("bin").join(name))).find(|p| p.is_file())
}

/// US dollars per million tokens (input, output) at list price, read 2026-12-15. `None` for a
/// model that is not listed here, whose cost is then reported as unknown.
pub fn price(model: &str) -> Option<(f64, f64)> {
    Some(match model {
        "claude-haiku-5-5" => (0.10, 0.50),
        "claude-sonnet-5-5" | "claude-sonnet-5" => (2.0, 10.0),
        "claude-opus-5-5" => (4.0, 20.0),
        "claude-opus-5" => (5.0, 25.0),
        "claude-fable-5-2" => (8.0, 40.0),
        _ => return None,
    })
}

pub fn cost(model: &str, spent: Spent) -> f64 {
    price(model).map_or(0.0, |(i, o)| (spent.input as f64 * i + spent.output as f64 * o) / 1_000_000.0)
}

/// Models that can decline through a safety classifier and accept a server-side fallback.
fn takes_fallback(model: &str) -> bool {
    matches!(model, "claude-opus-5-5" | "claude-opus-5" | "claude-sonnet-5-5" | "claude-fable-5-2" | "claude-fable-5-1")
}

impl Client {
    pub fn anthropic(http: reqwest::Client, base: &str, key: String) -> Self {
        Client::Anthropic { http, base: base.trim_end_matches('/').to_string(), key }
    }

    pub fn compatible(http: reqwest::Client, base: &str, key: Option<String>) -> Self {
        let base = base.trim().trim_end_matches('/').trim_end_matches("/chat/completions").to_string();
        Client::Compatible { http, base, key }
    }

    /// What `spent` cost in US dollars, and whether that is unknown. A Claude plan is paid for
    /// already, so its requests cost nothing more; another endpoint's prices are not known here.
    pub fn cost(&self, model: &str, spent: Spent) -> (f64, bool) {
        match self {
            Client::ClaudeCode { .. } => (0.0, false),
            Client::Compatible { .. } => (0.0, true),
            Client::Anthropic { .. } => (cost(model, spent), price(model).is_none()),
        }
    }

    /// One request that must answer with JSON following `schema`. `effort` is `low`, `medium` or
    /// `high`. Retries twice when the service is busy.
    pub async fn json(
        &self,
        model: &str,
        effort: &str,
        system: &str,
        user: &str,
        schema: &Value,
    ) -> Result<(Value, Spent)> {
        match self {
            Client::ClaudeCode { program } => claude_code(program, model, effort, system, user, schema).await,
            Client::Compatible { http, base, key } => {
                compatible(http, base, key.as_deref(), model, system, user, schema).await
            }
            Client::Anthropic { http, base, key } => {
                anthropic(http, base, key, model, effort, system, user, schema).await
            }
        }
    }
}

/// Runs Claude Code once, without tools, settings, skills, MCP servers or a saved session, in an
/// empty folder. API keys are taken out of its environment so that the owner's plan is what
/// answers and nothing is billed per request by surprise.
async fn claude_code(
    program: &Path,
    model: &str,
    effort: &str,
    system: &str,
    user: &str,
    schema: &Value,
) -> Result<(Value, Spent)> {
    const WHO: &str = "Claude Code";
    let folder = std::env::temp_dir().join("envoy-claude");
    std::fs::create_dir_all(&folder).map_err(|e| Error::Other(format!("Could not prepare a folder for {WHO}: {e}")))?;
    let (system_arg, input) = if system.len() <= ARG_LIMIT {
        (system.to_string(), user.to_string())
    } else {
        ("Follow the instructions at the start of the message.".to_string(), format!("{system}\n\n-----\n\n{user}"))
    };
    let mut command = tokio::process::Command::new(program);
    command
        .args(["-p", "--model", model, "--effort", effort, "--tools", "", "--strict-mcp-config"])
        .args(["--disable-slash-commands", "--setting-sources", "", "--no-session-persistence"])
        .args(["--output-format", "json", "--json-schema", &schema.to_string()])
        .args(["--system-prompt", &system_arg])
        .current_dir(&folder)
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .env_remove("ANTHROPIC_BASE_URL")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashes up beside the app.
    let mut child = command.spawn().map_err(|e| Error::NeedsSetup(format!("{WHO} could not be started: {e}")))?;
    let mut stdin = child.stdin.take().expect("stdin was piped");
    let write = async move {
        // A program that exits early closes the pipe; its own message says why.
        let _ = stdin.write_all(input.as_bytes()).await;
        drop(stdin);
    };
    let (_, output) = tokio::time::timeout(WAIT, async { tokio::join!(write, child.wait_with_output()) })
        .await
        .map_err(|_| Error::Other(format!("{WHO} did not answer in time")))?;
    let output = output.map_err(|e| Error::Other(format!("{WHO} stopped: {e}")))?;
    match serde_json::from_slice::<Value>(&output.stdout) {
        Ok(reply) => read_claude_code(&reply),
        Err(_) => {
            let said = String::from_utf8_lossy(if output.stderr.is_empty() { &output.stdout } else { &output.stderr });
            Err(claude_code_error(said.trim(), None))
        }
    }
}

fn claude_code_error(said: &str, status: Option<u64>) -> Error {
    let lower = said.to_lowercase();
    if status == Some(401)
        || lower.contains("/login")
        || lower.contains("not logged in")
        || lower.contains("authenticat")
    {
        Error::NeedsSetup(
            "Claude Code is not signed in. Run claude in a terminal and sign in with your Claude plan".into(),
        )
    } else if status == Some(429) || lower.contains("usage limit") || lower.contains("rate limit") {
        Error::RateLimited("Your Claude plan".into())
    } else {
        Error::Other(format!("Claude Code answered: {}", crate::text::clip(said, 200)))
    }
}

/// The result object that `claude -p --output-format json` prints.
fn read_claude_code(reply: &Value) -> Result<(Value, Spent)> {
    let spent = Spent {
        input: ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"]
            .iter()
            .filter_map(|k| reply.pointer(&format!("/usage/{k}")).and_then(Value::as_u64))
            .sum(),
        output: reply.pointer("/usage/output_tokens").and_then(Value::as_u64).unwrap_or(0),
    };
    let said = reply.get("result").and_then(Value::as_str).unwrap_or_default();
    if reply.get("is_error").and_then(Value::as_bool) == Some(true) {
        return Err(claude_code_error(said, reply.get("api_error_status").and_then(Value::as_u64)));
    }
    if reply.get("stop_reason").and_then(Value::as_str) == Some("refusal") {
        return Err(Error::Refused);
    }
    match reply.get("structured_output") {
        Some(value) if !value.is_null() => Ok((value.clone(), spent)),
        _ => Ok((json_in(said)?, spent)),
    }
}

/// The JSON object in a model's text. Small local models wrap it in words or a code fence.
fn json_in(text: &str) -> Result<Value> {
    let bad = || Error::BadAnswer("The model's answer was not valid JSON".into());
    if let Ok(value) = serde_json::from_str(text.trim()) {
        return Ok(value);
    }
    let (start, end) = (text.find('{').ok_or_else(bad)?, text.rfind('}').ok_or_else(bad)?);
    if end < start {
        return Err(bad());
    }
    serde_json::from_str(&text[start..=end]).map_err(|_| bad())
}

/// An OpenAI-compatible chat endpoint: OpenRouter, Ollama, LM Studio and the like.
async fn compatible(
    http: &reqwest::Client,
    base: &str,
    key: Option<&str>,
    model: &str,
    system: &str,
    user: &str,
    schema: &Value,
) -> Result<(Value, Spent)> {
    const WHO: &str = "The model endpoint";
    let body = json!({
        "model": model,
        "messages": [{ "role": "system", "content": system }, { "role": "user", "content": user }],
        "response_format": { "type": "json_schema", "json_schema": { "name": "answer", "strict": true, "schema": schema } },
        "stream": false,
    });
    let mut attempt = 0;
    loop {
        attempt += 1;
        let mut request = http.post(format!("{base}/chat/completions")).timeout(WAIT);
        if let Some(key) = key {
            request = request.bearer_auth(key);
        }
        let reply = request.json(&body).send().await.map_err(|e| Error::http(WHO, e))?;
        let status = reply.status();
        if status.is_success() {
            let value: Value = reply.json().await.map_err(|e| Error::http(WHO, e))?;
            return read_compatible(&value);
        }
        let text = reply.text().await.unwrap_or_default();
        let message = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v.pointer("/error/message").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_default();
        match status.as_u16() {
            401 | 403 => {
                return Err(Error::NeedsSetup("The model endpoint rejected the key. Check it in Settings".into()));
            }
            404 => {
                return Err(Error::NeedsSetup(format!(
                    "The model endpoint does not know {model}. Check the address and the model names in Settings"
                )));
            }
            429 | 500..=599 if attempt <= 2 => tokio::time::sleep(Duration::from_secs(2 * attempt)).await,
            429 => return Err(Error::RateLimited(WHO.into())),
            _ => {
                return Err(Error::Other(format!("{WHO} answered {status}: {}", crate::text::clip(&message, 200))));
            }
        }
    }
}

fn read_compatible(reply: &Value) -> Result<(Value, Spent)> {
    let spent = Spent {
        input: reply.pointer("/usage/prompt_tokens").and_then(Value::as_u64).unwrap_or(0),
        output: reply.pointer("/usage/completion_tokens").and_then(Value::as_u64).unwrap_or(0),
    };
    let choice =
        reply.pointer("/choices/0").ok_or_else(|| Error::BadAnswer("The model answered without text".into()))?;
    match choice.get("finish_reason").and_then(Value::as_str) {
        Some("length") => return Err(Error::BadAnswer("The model's answer was cut off".into())),
        Some("content_filter") => return Err(Error::Refused),
        _ => {}
    }
    if choice.pointer("/message/refusal").and_then(Value::as_str).is_some_and(|r| !r.is_empty()) {
        return Err(Error::Refused);
    }
    let text = choice
        .pointer("/message/content")
        .and_then(Value::as_str)
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| Error::BadAnswer("The model answered without text".into()))?;
    Ok((json_in(text)?, spent))
}

#[allow(clippy::too_many_arguments)]
async fn anthropic(
    http: &reqwest::Client,
    base: &str,
    key: &str,
    model: &str,
    effort: &str,
    system: &str,
    user: &str,
    schema: &Value,
) -> Result<(Value, Spent)> {
    {
        let mut body = json!({
            "model": model,
            "max_tokens": 16000,
            "system": system,
            "messages": [{ "role": "user", "content": user }],
            "output_config": { "effort": effort, "format": { "type": "json_schema", "schema": schema } },
        });
        let mut fallback = takes_fallback(model);
        if fallback {
            body["fallbacks"] = json!("default");
        }
        let mut attempt = 0;
        loop {
            attempt += 1;
            let mut request = http
                .post(format!("{base}/v1/messages"))
                .header("x-api-key", key)
                .header("anthropic-version", API_VERSION)
                .timeout(WAIT);
            if fallback {
                request = request.header("anthropic-beta", FALLBACK_BETA);
            }
            let reply = request.json(&body).send().await.map_err(|e| Error::http(WHO, e))?;
            let status = reply.status();
            if status.is_success() {
                let value: Value = reply.json().await.map_err(|e| Error::http(WHO, e))?;
                return read(&value);
            }
            let retry_after =
                reply.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
            let text = reply.text().await.unwrap_or_default();
            let message = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v.pointer("/error/message").and_then(Value::as_str).map(str::to_string))
                .unwrap_or_default();
            match status.as_u16() {
                // The fallback option is the one part of the request this app can do without.
                400 if fallback && message.contains("fallback") => {
                    fallback = false;
                    body.as_object_mut().unwrap().remove("fallbacks");
                }
                401 | 403 => {
                    return Err(Error::NeedsSetup("Anthropic rejected the API key. Check it in Settings".into()));
                }
                429 | 500..=599 if attempt <= 2 => {
                    tokio::time::sleep(Duration::from_secs(retry_after.unwrap_or(2 * attempt).min(30))).await;
                }
                429 => return Err(Error::RateLimited(WHO.into())),
                _ => {
                    return Err(Error::Other(format!(
                        "Anthropic answered {status}: {}",
                        crate::text::clip(&message, 200)
                    )));
                }
            }
        }
    }
}

/// The JSON in a reply. A reply can begin with thinking blocks, so the text block is found by type.
fn read(reply: &Value) -> Result<(Value, Spent)> {
    let spent = Spent {
        input: ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"]
            .iter()
            .filter_map(|k| reply.pointer(&format!("/usage/{k}")).and_then(Value::as_u64))
            .sum(),
        output: reply.pointer("/usage/output_tokens").and_then(Value::as_u64).unwrap_or(0),
    };
    match reply.get("stop_reason").and_then(Value::as_str) {
        Some("refusal") => return Err(Error::Refused),
        Some("max_tokens") => return Err(Error::BadAnswer("The model's answer was cut off".into())),
        _ => {}
    }
    let text = reply
        .get("content")
        .and_then(Value::as_array)
        .and_then(|blocks| blocks.iter().rev().find(|b| b.get("type").and_then(Value::as_str) == Some("text")))
        .and_then(|b| b.get("text"))
        .and_then(Value::as_str)
        .ok_or_else(|| Error::BadAnswer("The model answered without text".into()))?;
    let value =
        serde_json::from_str(text).map_err(|_| Error::BadAnswer("The model's answer was not valid JSON".into()))?;
    Ok((value, spent))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_the_text_block_after_any_thinking() {
        let reply = json!({
            "stop_reason": "end_turn",
            "content": [{ "type": "thinking", "thinking": "", "signature": "x" }, { "type": "text", "text": "{\"a\":1}" }],
            "usage": { "input_tokens": 10, "cache_read_input_tokens": 5, "output_tokens": 7 },
        });
        let (value, spent) = read(&reply).unwrap();
        assert_eq!(value, json!({ "a": 1 }));
        assert_eq!(spent, Spent { input: 15, output: 7 });
        assert!(matches!(read(&json!({ "stop_reason": "refusal", "content": [] })), Err(Error::Refused)));
        assert!(
            read(&json!({ "stop_reason": "end_turn", "content": [{ "type": "text", "text": "not json" }] })).is_err()
        );
    }

    #[test]
    fn claude_code_results_are_read_and_its_failures_named() {
        let ok = json!({
            "is_error": false, "stop_reason": "tool_use", "result": "{\"a\":1}", "structured_output": { "a": 1 },
            "usage": { "input_tokens": 2, "cache_creation_input_tokens": 1312, "output_tokens": 80 },
        });
        assert_eq!(read_claude_code(&ok).unwrap(), (json!({ "a": 1 }), Spent { input: 1314, output: 80 }));
        let text_only = json!({ "is_error": false, "result": "Here you go:\n```json\n{\"a\":2}\n```" });
        assert_eq!(read_claude_code(&text_only).unwrap().0, json!({ "a": 2 }));
        let signed_out = json!({ "is_error": true, "result": "Not logged in · Please run /login" });
        assert!(matches!(read_claude_code(&signed_out), Err(Error::NeedsSetup(_))));
        let limit = json!({ "is_error": true, "result": "Claude usage limit reached", "api_error_status": 429 });
        assert!(matches!(read_claude_code(&limit), Err(Error::RateLimited(_))));
        assert!(matches!(read_claude_code(&json!({ "is_error": false, "result": "no" })), Err(Error::BadAnswer(_))));
    }

    /// Asks the installed, signed-in Claude Code for real. Uses the owner's plan, so it runs only
    /// when asked for: `cargo test -p envoy-digest --lib -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn claude_code_answers_through_the_schema() {
        let client = Client::ClaudeCode { program: find_claude().expect("Claude Code is installed") };
        let schema = json!({
            "type": "object",
            "properties": { "sum": { "type": "integer" } },
            "required": ["sum"],
            "additionalProperties": false,
        });
        let (answer, spent) =
            client.json("claude-haiku-5-5", "low", "You add numbers.", "What is 19 + 23?", &schema).await.unwrap();
        assert_eq!(answer, json!({ "sum": 42 }));
        assert!(spent.output > 0);
    }

    #[test]
    fn compatible_answers_are_read() {
        let reply = json!({
            "choices": [{ "finish_reason": "stop", "message": { "content": "<think>hm</think>{\"a\":1}" } }],
            "usage": { "prompt_tokens": 9, "completion_tokens": 4 },
        });
        assert_eq!(read_compatible(&reply).unwrap(), (json!({ "a": 1 }), Spent { input: 9, output: 4 }));
        let cut = json!({ "choices": [{ "finish_reason": "length", "message": { "content": "{" } }] });
        assert!(matches!(read_compatible(&cut), Err(Error::BadAnswer(_))));
        let plan = Client::ClaudeCode { program: "claude".into() };
        assert_eq!(plan.cost("claude-opus-5-5", Spent { input: 1_000_000, output: 0 }), (0.0, false));
    }

    #[test]
    fn cost_uses_list_prices_and_is_zero_for_unknown_models() {
        let spent = Spent { input: 1_000_000, output: 100_000 };
        assert!((cost("claude-haiku-5-5", spent) - 0.15).abs() < 1e-9);
        assert_eq!(cost("some-other-model", spent), 0.0);
    }
}
