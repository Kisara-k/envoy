//! Stand-ins for everything outside: one local server that plays the sources and the model, and
//! the fake Google from the mail library's tests. No test calls a real service.
#![allow(dead_code)]

#[path = "../../../mail/tests/support/mod.rs"]
pub mod google;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use envoy_digest::{
    ChangeCtx, Config, DigestService, Endpoints, NoHost, NoLog, RunStatus, Settings, Source, SourceConfig, SourceKind,
};
use envoy_mail::{MailService, MemoryStore};
use serde_json::{Value, json};
use tiny_http::{Header, Response, Server};

pub use google::FakeGoogle;

#[derive(Clone, Debug)]
pub struct Seen {
    pub method: String,
    pub url: String,
    pub auth: String,
    pub body: String,
}

type Model = Box<dyn Fn(&Value) -> Value + Send>;

#[derive(Default)]
pub struct State {
    /// Path (without query) to status and body.
    pub routes: HashMap<String, (u16, String)>,
    pub log: Vec<Seen>,
    /// Answers a Messages request with the JSON the model should return, or a whole reply when it
    /// has a `stop_reason`.
    pub model: Option<Model>,
}

pub struct Fake {
    pub base: String,
    pub state: Arc<Mutex<State>>,
}

impl Fake {
    pub fn start() -> Self {
        let server = Server::http("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", server.server_addr().to_ip().unwrap().port());
        let state = Arc::new(Mutex::new(State::default()));
        let shared = state.clone();
        std::thread::spawn(move || {
            for mut request in server.incoming_requests() {
                let mut body = String::new();
                let _ = request.as_reader().read_to_string(&mut body);
                let header = |name: &'static str| {
                    request.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_string())
                };
                let auth = header("Authorization").or(header("x-api-key")).unwrap_or_default();
                let url = request.url().to_string();
                let path = url.split('?').next().unwrap_or_default().to_string();
                let (status, reply) = {
                    let mut state = shared.lock().unwrap();
                    state.log.push(Seen {
                        method: request.method().to_string(),
                        url: url.clone(),
                        auth,
                        body: body.clone(),
                    });
                    if path == "/v1/messages" {
                        let asked: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                        let answer = match &state.model {
                            Some(model) => model(&asked),
                            None => default_model(&asked),
                        };
                        if answer.get("http_status").is_some() {
                            (
                                answer["http_status"].as_u64().unwrap() as u16,
                                json!({ "error": { "message": "nope" } }).to_string(),
                            )
                        } else if answer.get("stop_reason").is_some() {
                            (200, answer.to_string())
                        } else {
                            let reply = json!({
                                "stop_reason": "end_turn",
                                "content": [{ "type": "thinking", "thinking": "" }, { "type": "text", "text": answer.to_string() }],
                                "usage": { "input_tokens": 1000, "output_tokens": 200 },
                            });
                            (200, reply.to_string())
                        }
                    } else {
                        state.routes.get(&path).cloned().unwrap_or((404, "not found".into()))
                    }
                };
                let kind =
                    if reply.trim_start().starts_with('{') { "application/json" } else { "text/html; charset=utf-8" };
                let response = Response::from_string(reply)
                    .with_status_code(status)
                    .with_header(Header::from_bytes("Content-Type", kind).unwrap());
                let _ = request.respond(response);
            }
        });
        Self { base, state }
    }

    pub fn set(&self, path: &str, body: impl Into<String>) {
        self.state.lock().unwrap().routes.insert(path.into(), (200, body.into()));
    }

    pub fn fail(&self, path: &str, status: u16) {
        self.state.lock().unwrap().routes.insert(path.into(), (status, "error".into()));
    }

    pub fn model(&self, model: impl Fn(&Value) -> Value + Send + 'static) {
        self.state.lock().unwrap().model = Some(Box::new(model));
    }

    /// Requests whose address contains `needle`.
    pub fn seen(&self, needle: &str) -> Vec<Seen> {
        self.state.lock().unwrap().log.iter().filter(|s| s.url.contains(needle)).cloned().collect()
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    pub fn endpoints(&self) -> Endpoints {
        Endpoints {
            hacker_news: self.base.clone(),
            reddit_auth: self.base.clone(),
            reddit_api: self.base.clone(),
            x_api: self.base.clone(),
            devpost: self.base.clone(),
            anthropic: self.base.clone(),
            claude_program: None,
            allow_local: true,
        }
    }
}

/// The stories or candidates a Messages request carried, read back out of its user message.
pub fn carried(asked: &Value) -> Value {
    let text = asked["messages"][0]["content"].as_str().unwrap_or_default();
    let at = text.find(['[', '{']).unwrap_or(0);
    serde_json::from_str(&text[at..]).unwrap_or(Value::Null)
}

pub fn is_judging(asked: &Value) -> bool {
    asked["messages"][0]["content"].as_str().unwrap_or_default().starts_with("Judge these")
}

fn verdict(n: i64, lane: &str, score: i64) -> Value {
    json!({ "n": n, "lane": lane, "score": score, "summary": format!("Summary of {n}."), "why": "Fits the profile.",
            "tags": ["test"], "organizer": "", "deadline": "", "eligibility": "", "mode": "", "cost": "", "team": "", "prize": "" })
}

/// Judges every story as worth knowing (mail as needing attention, opportunity sites as
/// opportunities) with score 8, and composes a brief of every candidate.
pub fn default_model(asked: &Value) -> Value {
    let carried = carried(asked);
    if is_judging(asked) {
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

pub struct World {
    pub fake: Fake,
    pub google: FakeGoogle,
    pub mail: Arc<MailService>,
    pub digest: DigestService,
    pub secrets: Arc<MemoryStore>,
    pub dir: tempfile::TempDir,
    pub whatsapp: Arc<envoy_whatsapp::Store>,
}

/// Both services on a fresh folder, pointed at the stand-ins, with in-memory secrets.
pub fn world() -> World {
    let fake = Fake::start();
    let google = FakeGoogle::start();
    let (mail, dir, secrets) = google::ready(&google);
    let mail = Arc::new(mail);
    let whatsapp = Arc::new(envoy_whatsapp::Store::open(dir.path()).unwrap());
    let digest = DigestService::open(Config {
        data_dir: dir.path().to_path_buf(),
        endpoints: fake.endpoints(),
        secrets: secrets.clone(),
        mail: mail.clone(),
        whatsapp: whatsapp.clone(),
        host: Arc::new(NoHost),
        log: Arc::new(NoLog::default()),
    })
    .unwrap();
    // Tests stand in for Anthropic's API; the default engine would start a program.
    let settings = envoy_digest::Settings { engine: envoy_digest::Engine::Anthropic, ..Default::default() };
    save(&digest, &settings).unwrap();
    World { fake, google, mail, digest, secrets, dir, whatsapp }
}

pub fn quiet(_: &RunStatus) {}

/// The context of a change made by hand.
pub fn owner() -> ChangeCtx {
    ChangeCtx::owner("test")
}

/// Saves every field, for tests that set several at once.
pub fn save(digest: &DigestService, settings: &Settings) -> envoy_digest::Result<Settings> {
    let patch = serde_json::to_value(settings).unwrap().as_object().unwrap().clone();
    digest.set_settings(&patch, &owner())
}

pub fn source(kind: SourceKind, name: &str, target: &str) -> Source {
    serde_json::from_value(json!({ "kind": kind, "name": name, "config": SourceConfig { target: target.into(), ..SourceConfig::default() } }))
        .unwrap()
}

pub fn rss(items: &[(&str, &str, &str)]) -> String {
    let now = chrono::Utc::now().to_rfc2822();
    let body: String = items
        .iter()
        .map(|(title, link, text)| {
            format!("<item><title>{title}</title><link>{link}</link><guid>{link}</guid><pubDate>{now}</pubDate><description><![CDATA[{text}]]></description></item>")
        })
        .collect();
    format!(
        r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Feed</title><link>https://example.org</link><description>d</description>{body}</channel></rss>"#
    )
}

/// True when any file in the folder holds the text.
pub fn folder_holds(dir: &std::path::Path, needle: &str) -> bool {
    std::fs::read_dir(dir).unwrap().flatten().any(|entry| {
        std::fs::read(entry.path()).is_ok_and(|bytes| bytes.windows(needle.len()).any(|w| w == needle.as_bytes()))
    })
}
