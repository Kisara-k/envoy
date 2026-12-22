//! Stand-ins for everything outside: one local server that plays the sources, a scripted model, and
//! the fake Google from the mail library's tests. No test calls a real service.
#![allow(dead_code)]

#[path = "../../../mail/tests/support/mod.rs"]
pub mod google;
pub mod model;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use envoy_digest::{
    ChangeCtx, Config, DigestService, Endpoints, NoHost, NoLog, RunStatus, Settings, Source, SourceConfig, SourceKind,
};
use envoy_mail::{MailService, MemoryStore};
use serde_json::json;
use tiny_http::{Header, Response, Server};

pub use google::FakeGoogle;
#[allow(unused_imports)]
pub use model::{Asked, Reply, Scripted, declined, default_answer, fails};

#[derive(Clone, Debug)]
pub struct Seen {
    pub method: String,
    pub url: String,
    pub auth: String,
    pub body: String,
}

#[derive(Default)]
pub struct State {
    /// Path (without query) to status and body.
    pub routes: HashMap<String, (u16, String)>,
    pub log: Vec<Seen>,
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
                    state.routes.get(&path).cloned().unwrap_or((404, "not found".into()))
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
            allow_local: true,
        }
    }
}

/// Keys held in memory, for tests that use the real model library.
#[derive(Default)]
pub struct Keys(Mutex<HashMap<String, String>>);

impl envoy_digest::ai::SecretStore for Keys {
    fn get(&self, account: &str) -> agent_kit::models::Result<Option<String>> {
        Ok(self.0.lock().unwrap().get(account).cloned())
    }

    fn set(&self, account: &str, value: &str) -> agent_kit::models::Result<()> {
        self.0.lock().unwrap().insert(account.into(), value.into());
        Ok(())
    }

    fn delete(&self, account: &str) -> agent_kit::models::Result<()> {
        self.0.lock().unwrap().remove(account);
        Ok(())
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
    pub model: Arc<Scripted>,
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
    let model = Arc::new(Scripted::default());
    let digest = digest.with_model(model.clone());
    World { fake, google, mail, digest, secrets, dir, whatsapp, model }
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
