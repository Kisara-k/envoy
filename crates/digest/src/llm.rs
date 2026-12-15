//! The language model: Anthropic's Messages API, asked for JSON that follows a schema. The only
//! module that knows the provider. The model is given no tools.

use std::time::Duration;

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

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    base: String,
    key: String,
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
    pub fn new(http: reqwest::Client, base: &str, key: String) -> Self {
        Self { http, base: base.trim_end_matches('/').to_string(), key }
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
            let mut request = self
                .http
                .post(format!("{}/v1/messages", self.base))
                .header("x-api-key", &self.key)
                .header("anthropic-version", API_VERSION)
                .timeout(Duration::from_secs(300));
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
    fn cost_uses_list_prices_and_is_zero_for_unknown_models() {
        let spent = Spent { input: 1_000_000, output: 100_000 };
        assert!((cost("claude-haiku-5-5", spent) - 0.15).abs() < 1e-9);
        assert_eq!(cost("some-other-model", spent), 0.0);
    }
}
