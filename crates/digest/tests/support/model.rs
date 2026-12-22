//! The scripted model: what every test runs tasks on, so that none reaches a model, the shared
//! folder or a stored key. Self-contained, so that another crate's tests can include this file with
//! `#[path]`.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use agent_kit::ToolResult;
use envoy_digest::ai::{
    ASSISTANT, Answer, AnswerRequest, BRIEF, JUDGE, JUDGE_MAIL, Model, ModelFuture, ProviderId, Resolved, Role,
    RunOutcome, RunRequest, Usage,
};
use envoy_digest::{Error, Result};
use serde_json::{Value, json};

/// What one call asked for.
#[derive(Clone, Debug)]
pub struct Asked {
    pub task: String,
    pub system: String,
    pub messages: Vec<(Role, String)>,
    pub schema: Option<Value>,
}

impl Asked {
    /// The user message of a single-request task.
    pub fn user(&self) -> &str {
        self.messages.first().map_or("", |m| m.1.as_str())
    }

    pub fn is_judging(&self) -> bool {
        self.task == JUDGE || self.task == JUDGE_MAIL
    }

    /// The stories or candidates carried, read back out of the block marked as content.
    pub fn carried(&self) -> Value {
        let block =
            self.user().split_once("<<<content>>>\n").and_then(|(_, rest)| rest.split_once("\n<<<end of content>>>"));
        block.and_then(|(inside, _)| serde_json::from_str(inside).ok()).unwrap_or(Value::Null)
    }
}

/// What the model does about one request.
pub enum Reply {
    /// The fixed form, as a provider that honours the schema returns it.
    Form(Value),
    /// The request fails.
    Fail(Error),
    /// `run` only: tool calls made in order, then the closing text.
    Tools(Vec<(String, Value)>, String),
}

/// An answer that is not in the required form, which is also how a declined one arrives.
pub fn declined() -> Reply {
    Reply::Fail(Error::BadAnswer("The model did not answer in the required form.".into()))
}

/// A failure of the model library's kind `kind`.
pub fn fails(kind: &'static str, message: &str) -> Reply {
    Reply::Fail(Error::Model { kind, message: message.into() })
}

type Script = Arc<dyn Fn(&Asked) -> Reply + Send + Sync>;

pub struct Scripted {
    script: Mutex<Script>,
    asked: Mutex<Vec<Asked>>,
    unset: Mutex<Vec<String>>,
}

impl Default for Scripted {
    fn default() -> Self {
        let script: Script = Arc::new(|asked: &Asked| Reply::Form(default_answer(asked)));
        Self { script: Mutex::new(script), asked: Mutex::default(), unset: Mutex::default() }
    }
}

impl Scripted {
    /// Answers every later request with `script`.
    pub fn script(&self, script: impl Fn(&Asked) -> Reply + Send + Sync + 'static) {
        *self.script.lock().unwrap() = Arc::new(script);
    }

    /// Answers every later request with the form `form` returns.
    pub fn answers(&self, form: impl Fn(&Asked) -> Value + Send + Sync + 'static) {
        self.script(move |asked| Reply::Form(form(asked)));
    }

    /// Leaves a task without a model.
    pub fn unchoose(&self, task: &str) {
        self.unset.lock().unwrap().push(task.into());
    }

    pub fn choose_all(&self) {
        self.unset.lock().unwrap().clear();
    }

    /// Every request made so far, in order.
    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }

    fn take(
        &self,
        task: &str,
        system: &str,
        messages: &[envoy_digest::ai::Message],
        schema: &Option<Value>,
    ) -> Result<(Resolved, Reply)> {
        let on = self.resolve(task)?;
        let asked = Asked {
            task: task.into(),
            system: system.into(),
            messages: messages.iter().map(|m| (m.role, m.content.clone())).collect(),
            schema: schema.clone(),
        };
        self.asked.lock().unwrap().push(asked.clone());
        let script = self.script.lock().unwrap().clone();
        Ok((on, script(&asked)))
    }
}

/// Tokens every scripted answer reports.
pub const TOKENS: Usage = Usage { input_tokens: 1000, output_tokens: 200 };

impl Model for Scripted {
    fn answer<'a>(&'a self, task: &'a str, req: AnswerRequest) -> ModelFuture<'a, Answer> {
        Box::pin(async move {
            let (resolved, reply) = self.take(task, &req.system, &req.messages, &req.schema)?;
            match reply {
                Reply::Form(value) => {
                    Ok(Answer { text: value.to_string(), structured: Some(value), usage: TOKENS, resolved })
                }
                Reply::Fail(e) => Err(e),
                Reply::Tools(..) => Err(Error::Other("`answer` has no tools".into())),
            }
        })
    }

    fn run<'a>(&'a self, task: &'a str, req: RunRequest) -> ModelFuture<'a, RunOutcome> {
        Box::pin(async move {
            let (resolved, reply) = self.take(task, &req.system, &req.messages, &req.schema)?;
            let (calls, text, structured) = match reply {
                Reply::Form(value) => (Vec::new(), value.to_string(), Some(value)),
                Reply::Tools(calls, text) => (calls, text, None),
                Reply::Fail(e) => return Err(e),
            };
            let mut steps = 0;
            let mut results: Vec<ToolResult> = Vec::new();
            for (name, args) in calls {
                if req.cancel.is_cancelled() || steps >= req.limits.max_steps {
                    break;
                }
                steps += 1;
                results.push(req.tools.call(&name, args).await);
            }
            let stop = if req.cancel.is_cancelled() {
                agent_kit::models::Stop::Cancelled
            } else {
                agent_kit::models::Stop::Done
            };
            Ok(RunOutcome { text, structured, stop, steps, usage: TOKENS, resolved })
        })
    }

    fn resolve(&self, task: &str) -> Result<Resolved> {
        let (preset, name) = match task {
            JUDGE => ("quick", "Judge items"),
            JUDGE_MAIL => ("quick", "Judge mail and messages"),
            BRIEF => ("deep", "Write the brief"),
            ASSISTANT => ("standard", "Assistant"),
            other => {
                return Err(Error::Model { kind: "config", message: format!("The task {other} is not registered.") });
            }
        };
        if self.unset.lock().unwrap().iter().any(|t| t == task) {
            return Err(Error::Model { kind: "no_model", message: format!("No model is chosen for {name}.") });
        }
        Ok(Resolved {
            preset: preset.into(),
            provider: ProviderId::Claude,
            model: format!("scripted-{preset}"),
            reasoning: None,
        })
    }

    fn ui<'a>(&'a self, cmd: &'a str, _args: Value) -> ModelFuture<'a, Value> {
        Box::pin(async move { Err(Error::Other(format!("A scripted model has no Models page: {cmd}"))) })
    }
}

fn verdict(n: i64, lane: &str, score: i64) -> Value {
    json!({ "n": n, "lane": lane, "score": score, "summary": format!("Summary of {n}."), "why": "Fits the profile.",
            "tags": ["test"], "organizer": "", "deadline": "", "eligibility": "", "mode": "", "cost": "", "team": "", "prize": "" })
}

/// Judges every story as worth knowing (mail as needing attention, opportunity sites as
/// opportunities) with score 8, and composes a brief of every candidate.
pub fn default_answer(asked: &Asked) -> Value {
    let carried = asked.carried();
    if asked.is_judging() {
        let stories = carried
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                let lane = if s["from"].as_str().unwrap_or_default().starts_with("their mailbox") {
                    "mail"
                } else if s.get("note").is_some() {
                    "opportunity"
                } else {
                    "knowledge"
                };
                verdict(s["n"].as_i64().unwrap(), lane, 8)
            })
            .collect::<Vec<_>>();
        json!({ "stories": stories })
    } else {
        let entries = |key: &str, extra: bool| {
            carried[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| {
                    let mut e = json!({ "n": c["n"], "title": format!("About {}", c["title"].as_str().unwrap()),
                                        "blurb": "What happened.", "why": "Why it matters.", "action": "" });
                    if extra {
                        for k in ["deadline", "deadline_quote", "eligibility", "eligibility_quote"] {
                            e[k] = json!("");
                        }
                    }
                    e
                })
                .collect::<Vec<_>>()
        };
        json!({ "headline": "Today in brief.", "knowledge": entries("knowledge_candidates", false),
                "opportunities": entries("opportunity_candidates", true), "mail": entries("mail_candidates", false) })
    }
}
