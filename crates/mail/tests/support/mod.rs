//! A stand-in for Google's sign-in and Gmail endpoints, enough for the core's tests.
//! It checks what a real server would: PKCE on the code exchange and a bearer token on every call.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use envoy_mail::{Config, Endpoints, MailService, MemoryStore, SecretStore};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tiny_http::{Header, Method, Response, Server};
use url::Url;

pub const CLIENT_ID: &str = "123-test.apps.googleusercontent.com";

#[derive(Clone)]
pub struct FakeMessage {
    pub id: String,
    pub labels: Vec<String>,
    pub date_ms: i64,
    pub from: String,
    pub subject: String,
    pub snippet: String,
    /// The `payload` returned for `format=full`; built from the fields above when absent.
    pub payload: Option<Value>,
}

#[derive(Clone)]
pub struct FakeThread {
    pub id: String,
    pub history_id: u64,
    pub messages: Vec<FakeMessage>,
}

impl FakeThread {
    pub fn simple(id: &str, date_ms: i64, from: &str, subject: &str) -> Self {
        Self {
            id: id.into(),
            history_id: 1,
            messages: vec![FakeMessage {
                id: format!("m-{id}"),
                labels: vec!["INBOX".into(), "UNREAD".into()],
                date_ms,
                from: from.into(),
                subject: subject.into(),
                snippet: format!("Snippet of {subject}"),
                payload: None,
            }],
        }
    }

    pub fn has(&self, label: &str) -> bool {
        self.messages.iter().any(|m| m.labels.iter().any(|l| l == label))
    }

    fn date(&self, label: Option<&str>) -> i64 {
        self.messages
            .iter()
            .filter(|m| label.is_none_or(|l| m.labels.iter().any(|x| x == l)))
            .map(|m| m.date_ms)
            .max()
            .unwrap_or(0)
    }
}

#[derive(Default)]
pub struct State {
    pub threads: HashMap<String, Vec<FakeThread>>,
    pub revoked: Vec<String>,
    /// The account the next visit to the sign-in page signs in as.
    pub next_login: String,
    /// Query parameters of the last sign-in page request.
    pub last_auth: HashMap<String, String>,
    /// Every request as `METHOD path?query`.
    pub log: Vec<String>,
    /// The next request whose path ends in this is refused once.
    pub fail_once: Option<String>,
    codes: HashMap<String, (String, String)>,
    access: HashMap<String, String>,
    refresh: HashMap<String, String>,
    counter: u64,
}

impl State {
    fn next(&mut self) -> u64 {
        self.counter += 1;
        self.counter + 1000
    }

    pub fn thread_mut(&mut self, account: &str, id: &str) -> &mut FakeThread {
        self.threads.get_mut(account).unwrap().iter_mut().find(|t| t.id == id).unwrap()
    }

    /// Changes a conversation the way another device would: new labels, new history id.
    pub fn touch(&mut self, account: &str, id: &str, edit: impl Fn(&mut Vec<String>)) {
        let history = self.next();
        let thread = self.thread_mut(account, id);
        thread.history_id = history;
        thread.messages.iter_mut().for_each(|m| edit(&mut m.labels));
    }

    pub fn count(&self, needle: &str) -> usize {
        self.log.iter().filter(|l| l.contains(needle)).count()
    }
}

pub struct FakeGoogle {
    pub state: Arc<Mutex<State>>,
    pub base: String,
}

impl FakeGoogle {
    pub fn start() -> Self {
        let server = Server::http("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", server.server_addr().to_ip().unwrap().port());
        let state = Arc::new(Mutex::new(State::default()));
        let shared = state.clone();
        std::thread::spawn(move || {
            for mut request in server.incoming_requests() {
                let mut body = String::new();
                let _ = request.as_reader().read_to_string(&mut body);
                let bearer = request
                    .headers()
                    .iter()
                    .find(|h| h.field.equiv("Authorization"))
                    .map(|h| h.value.as_str().trim_start_matches("Bearer ").to_string());
                let url = Url::parse(&format!("http://fake{}", request.url())).unwrap();
                let (status, reply, location) =
                    handle(&mut shared.lock().unwrap(), request.method(), &url, &body, bearer);
                let text = if reply.is_null() { String::new() } else { reply.to_string() };
                let mut response = Response::from_string(text)
                    .with_status_code(status)
                    .with_header(Header::from_bytes("Content-Type", "application/json").unwrap());
                if let Some(to) = location {
                    response = response.with_header(Header::from_bytes("Location", to).unwrap());
                }
                let _ = request.respond(response);
            }
        });
        Self { state, base }
    }

    pub fn endpoints(&self) -> Endpoints {
        Endpoints {
            auth_url: format!("{}/auth", self.base),
            token_url: format!("{}/token", self.base),
            revoke_url: format!("{}/revoke", self.base),
            api_base: self.base.clone(),
        }
    }

    pub fn service(&self, dir: &std::path::Path, secrets: Arc<MemoryStore>) -> MailService {
        MailService::open(Config { data_dir: dir.to_path_buf(), endpoints: self.endpoints(), secrets }).unwrap()
    }

    pub fn add_account(&self, email: &str, threads: Vec<FakeThread>) {
        self.state.lock().unwrap().threads.insert(email.into(), threads);
    }

    pub fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// Signs `email` in through the whole browser flow, with the stand-in playing the browser.
    pub async fn connect(&self, service: &MailService, email: &str) {
        self.lock().next_login = email.into();
        service.sign_in(None, &browser).await.unwrap();
    }
}

/// Plays the browser: visits the sign-in page and follows its redirect back to the app.
pub fn browser(url: &str) {
    let url = url.to_string();
    tokio::spawn(async move {
        let _ = reqwest::get(url).await;
    });
}

/// A service with the OAuth client already set, on a fresh folder with in-memory secrets.
pub fn ready(fake: &FakeGoogle) -> (MailService, tempfile::TempDir, Arc<MemoryStore>) {
    let dir = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemoryStore::default());
    let service = fake.service(dir.path(), secrets.clone());
    service.set_oauth_client(CLIENT_ID, Some("test-secret")).unwrap();
    // The service starts read-only; most tests exercise the actions, so they open it up.
    service.set_read_only(false);
    (service, dir, secrets)
}

pub fn secret(store: &MemoryStore, key: &str) -> Option<String> {
    store.get(key).unwrap()
}

fn form(body: &str) -> HashMap<String, String> {
    url::form_urlencoded::parse(body.as_bytes()).into_owned().collect()
}

fn error(status: u16, message: &str) -> (u16, Value, Option<String>) {
    (status, json!({ "error": { "code": status, "message": message } }), None)
}

fn handle(
    state: &mut State,
    method: &Method,
    url: &Url,
    body: &str,
    bearer: Option<String>,
) -> (u16, Value, Option<String>) {
    let path = url.path().to_string();
    let query: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    let param = |name: &str| query.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
    state.log.push(format!("{method} {path}?{}", url.query().unwrap_or("")));

    match (method, path.as_str()) {
        (Method::Get, "/auth") => {
            state.last_auth = query.iter().cloned().collect();
            let redirect = param("redirect_uri").unwrap_or_default();
            let code = format!("code-{}", state.next());
            let challenge = param("code_challenge").unwrap_or_default();
            state.codes.insert(code.clone(), (state.next_login.clone(), challenge));
            let to = format!("{redirect}/?code={code}&state={}", param("state").unwrap_or_default());
            (302, json!({}), Some(to))
        }
        (Method::Post, "/token") => {
            let f = form(body);
            if f.get("client_id").map(String::as_str) != Some(CLIENT_ID) {
                return (401, json!({ "error": "invalid_client" }), None);
            }
            let email = match f.get("grant_type").map(String::as_str) {
                Some("authorization_code") => {
                    let Some((email, challenge)) = f.get("code").and_then(|c| state.codes.remove(c)) else {
                        return (400, json!({ "error": "invalid_grant" }), None);
                    };
                    let verifier = f.get("code_verifier").cloned().unwrap_or_default();
                    if URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())) != challenge {
                        return (400, json!({ "error": "invalid_grant", "error_description": "bad verifier" }), None);
                    }
                    email
                }
                Some("refresh_token") => {
                    let token = f.get("refresh_token").cloned().unwrap_or_default();
                    match state.refresh.get(&token) {
                        Some(email) if !state.revoked.contains(email) => email.clone(),
                        _ => return (400, json!({ "error": "invalid_grant" }), None),
                    }
                }
                _ => return (400, json!({ "error": "unsupported_grant_type" }), None),
            };
            let access = format!("access-{}", state.next());
            state.access.insert(access.clone(), email.clone());
            let mut reply = json!({
                "access_token": access, "expires_in": 3600, "token_type": "Bearer",
                "scope": "https://www.googleapis.com/auth/gmail.modify",
            });
            if f.get("grant_type").map(String::as_str) == Some("authorization_code") {
                let refresh = format!("refresh-secret-{}", state.next());
                state.refresh.insert(refresh.clone(), email);
                reply["refresh_token"] = json!(refresh);
            }
            (200, reply, None)
        }
        (Method::Post, "/revoke") => {
            if let Some(token) = form(body).get("token") {
                state.refresh.remove(token);
            }
            (200, json!({}), None)
        }
        _ => {
            let Some(account) = bearer.and_then(|t| state.access.get(&t).cloned()) else {
                return error(401, "Invalid Credentials");
            };
            if state.revoked.contains(&account) {
                return error(401, "Invalid Credentials");
            }
            gmail(state, method, &path, &query, body, &account)
        }
    }
}

fn gmail(
    state: &mut State,
    method: &Method,
    path: &str,
    query: &[(String, String)],
    body: &str,
    account: &str,
) -> (u16, Value, Option<String>) {
    let param = |name: &str| query.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
    let Some(rest) = path.strip_prefix("/gmail/v1/users/me") else { return error(404, "Not Found") };
    let parts: Vec<&str> = rest.trim_matches('/').split('/').collect();
    if state.fail_once.as_ref().is_some_and(|end| path.ends_with(end.as_str())) {
        state.fail_once = None;
        return error(400, "Refused for the test");
    }
    match (method, parts.as_slice()) {
        (Method::Get, ["profile"]) => (200, json!({ "emailAddress": account }), None),
        (Method::Get, ["labels"]) => (
            200,
            json!({ "labels": [
                { "id": "INBOX", "name": "INBOX", "type": "system" },
                { "id": "Label_1", "name": "Receipts", "type": "user" },
            ] }),
            None,
        ),
        (Method::Get, ["labels", id]) => {
            let unread = state.threads[account].iter().filter(|t| t.has(id) && t.has("UNREAD")).count();
            (200, json!({ "id": id, "name": id, "type": "system", "threadsUnread": unread }), None)
        }
        (Method::Get, ["threads"]) => {
            let label = param("labelIds");
            // Search operators (in:, newer_than:, -category:) are Gmail's business; only plain words are matched here.
            let text = param("q")
                .map(|q| {
                    q.split_whitespace()
                        .filter(|w| !w.contains(':') && !w.starts_with('-'))
                        .collect::<Vec<_>>()
                        .join(" ")
                        .to_lowercase()
                })
                .filter(|q| !q.is_empty());
            let mut found: Vec<&FakeThread> = state.threads[account]
                .iter()
                .filter(|t| label.as_deref().is_none_or(|l| t.has(l)))
                .filter(|t| label.as_deref() == Some("TRASH") || !t.has("TRASH"))
                .filter(|t| {
                    text.as_deref().is_none_or(|q| t.messages.iter().any(|m| m.subject.to_lowercase().contains(q)))
                })
                .collect();
            found.sort_by_key(|t| std::cmp::Reverse(t.date(label.as_deref())));
            let size: usize = param("maxResults").and_then(|v| v.parse().ok()).unwrap_or(100);
            let from: usize = param("pageToken").and_then(|v| v.parse().ok()).unwrap_or(0);
            let page: Vec<Value> = found
                .iter()
                .skip(from)
                .take(size)
                .map(|t| json!({ "id": t.id, "snippet": "", "historyId": t.history_id.to_string() }))
                .collect();
            let mut reply = json!({ "threads": page, "resultSizeEstimate": found.len() });
            if from + size < found.len() {
                reply["nextPageToken"] = json!((from + size).to_string());
            }
            (200, reply, None)
        }
        (Method::Get, ["threads", id]) => {
            let Some(thread) = state.threads[account].iter().find(|t| t.id == *id) else {
                return error(404, "Requested entity was not found.");
            };
            let full = param("format").as_deref() == Some("full");
            let messages: Vec<Value> = thread
                .messages
                .iter()
                .map(|m| {
                    let headers = json!([
                        { "name": "From", "value": m.from }, { "name": "Subject", "value": m.subject },
                    ]);
                    let payload = match (&m.payload, full) {
                        (Some(p), true) => p.clone(),
                        (_, true) => json!({
                            "mimeType": "text/plain", "filename": "", "headers": headers,
                            "body": { "size": m.snippet.len(), "data": URL_SAFE_NO_PAD.encode(&m.snippet) },
                        }),
                        (_, false) => json!({ "mimeType": "text/plain", "headers": headers }),
                    };
                    json!({
                        "id": m.id, "threadId": thread.id, "labelIds": m.labels, "snippet": m.snippet,
                        "internalDate": m.date_ms.to_string(), "payload": payload,
                    })
                })
                .collect();
            (200, json!({ "id": thread.id, "historyId": thread.history_id.to_string(), "messages": messages }), None)
        }
        (Method::Post, ["threads", id, "modify"]) => {
            let change: Value = serde_json::from_str(body).unwrap_or_default();
            let list = |key: &str| -> Vec<String> {
                change[key]
                    .as_array()
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                    .unwrap_or_default()
            };
            let (add, remove) = (list("addLabelIds"), list("removeLabelIds"));
            if !state.threads[account].iter().any(|t| t.id == *id) {
                return error(404, "Requested entity was not found.");
            }
            state.touch(account, id, |labels| {
                labels.retain(|l| !remove.contains(l));
                add.iter()
                    .filter(|l| !labels.contains(l))
                    .cloned()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .for_each(|l| labels.push(l));
            });
            (200, json!({ "id": id }), None)
        }
        (Method::Post, ["threads", id, "trash"]) => {
            if !state.threads[account].iter().any(|t| t.id == *id) {
                return error(404, "Requested entity was not found.");
            }
            state.touch(account, id, |labels| {
                labels.retain(|l| l != "INBOX" && l != "SPAM" && l != "TRASH");
                labels.push("TRASH".into());
            });
            (200, json!({ "id": id }), None)
        }
        // Google documents only that the messages leave the bin, so nothing else comes back here.
        (Method::Post, ["threads", id, "untrash"]) => {
            if !body.is_empty() {
                return error(400, "The request body must be empty");
            }
            if !state.threads[account].iter().any(|t| t.id == *id) {
                return error(404, "Requested entity was not found.");
            }
            state.touch(account, id, |labels| labels.retain(|l| l != "TRASH"));
            (200, json!({ "id": id }), None)
        }
        (Method::Post, ["messages", "batchModify"]) => {
            let change: Value = serde_json::from_str(body).unwrap_or_default();
            let list = |key: &str| -> Vec<String> { serde_json::from_value(change[key].clone()).unwrap_or_default() };
            let (ids, add) = (list("ids"), list("addLabelIds"));
            let threads = state.threads.get_mut(account).unwrap();
            for m in threads.iter_mut().flat_map(|t| &mut t.messages).filter(|m| ids.contains(&m.id)) {
                m.labels.extend(add.iter().filter(|l| !m.labels.contains(l)).cloned().collect::<Vec<_>>());
            }
            // The real one answers with an empty body.
            (200, Value::Null, None)
        }
        _ => error(404, "Not Found"),
    }
}
