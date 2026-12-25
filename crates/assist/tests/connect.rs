//! AC36: the connection for agents, driven with the library's client against the real server on
//! 127.0.0.1. The service, the record, the queue and the Assistant are the real ones in temporary
//! folders; the model is scripted. Stories, mail and chats are written straight into the stores, so
//! nothing is collected, no account signs in and nothing leaves this computer.

use std::collections::VecDeque;
use std::future::Future;
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use agent_kit::AgentName;
use agent_kit::connect::{AppClient, Apps, Registration};
use envoy_assist::{AppLink, Assist, AssistConfig, Assistant, LinkParts, OpenTarget};
use envoy_digest::ai::{
    ASSISTANT, Answer, AnswerRequest, Model, ModelFuture, ProviderId, Resolved, RunOutcome, RunRequest, Usage,
};
use envoy_digest::history::History;
use envoy_digest::{
    ChangeCtx, Config, DigestService, Endpoints, Error, Mark, NoHost, Source, SourceConfig, SourceKind,
};
use envoy_mail::{MailService, MemoryStore};
use envoy_whatsapp::Incoming;
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

const ACCOUNT: &str = "work@example.com";
const MAIL_TEXT: &str = "The lease ends on Friday.";
const CHAT_TEXT: &str = "Are you coming tonight?";

type Play = Box<dyn FnOnce(RunRequest) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send>;

fn play<F, Fut>(run: F) -> Play
where
    F: FnOnce(RunRequest) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    Box::new(move |request| Box::pin(run(request)))
}

#[derive(Default)]
struct Scripted(Mutex<VecDeque<Play>>);

impl Model for Scripted {
    fn answer<'a>(&'a self, _task: &'a str, _req: AnswerRequest) -> ModelFuture<'a, Answer> {
        Box::pin(async { Err(Error::Other("The Assistant uses run".into())) })
    }

    fn run<'a>(&'a self, task: &'a str, req: RunRequest) -> ModelFuture<'a, RunOutcome> {
        Box::pin(async move {
            assert_eq!(task, ASSISTANT);
            let next = self.0.lock().unwrap().pop_front().expect("a run nobody scripted");
            next(req.clone()).await;
            let stop = agent_kit::models::Stop::Done;
            let resolved = self.resolve(task)?;
            Ok(RunOutcome { text: String::new(), structured: None, stop, steps: 1, usage: Usage::default(), resolved })
        })
    }

    fn resolve(&self, _task: &str) -> envoy_digest::Result<Resolved> {
        Ok(Resolved {
            preset: "standard".into(),
            provider: ProviderId::Claude,
            model: "scripted".into(),
            reasoning: None,
        })
    }

    fn ui<'a>(&'a self, _cmd: &'a str, _args: Value) -> ModelFuture<'a, Value> {
        Box::pin(async { Ok(json!({ "presets": {} })) })
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64
}

struct World {
    link: AppLink,
    client: AppClient,
    runner: JoinHandle<()>,
    model: Arc<Scripted>,
    service: Arc<DigestService>,
    assist: Assist,
    shown: Arc<Mutex<Vec<OpenTarget>>>,
    dir: tempfile::TempDir,
}

impl Drop for World {
    fn drop(&mut self) {
        self.runner.abort();
    }
}

fn registration(dir: &Path) -> Option<Registration> {
    Apps::at(dir.join("shared")).find("envoy.test").unwrap()
}

impl World {
    async fn new() -> World {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(MemoryStore::default());
        let mail = Arc::new(
            MailService::open(envoy_mail::Config {
                data_dir: dir.path().to_path_buf(),
                endpoints: envoy_mail::Endpoints::default(),
                secrets: secrets.clone(),
            })
            .unwrap(),
        );
        seed_mail(dir.path());
        let chats = Arc::new(envoy_whatsapp::Store::open(dir.path()).unwrap());
        let message = Incoming {
            chat: "4911@s.whatsapp.net".into(),
            is_group: false,
            group_name: None,
            id: "c1".into(),
            sender_name: "Ada".into(),
            ts_ms: now_ms(),
            text: CHAT_TEXT.into(),
            from_me: false,
        };
        chats.record(&message).unwrap();
        let history = Arc::new(History::open(&dir.path().join("history.db")).unwrap());
        let model = Arc::new(Scripted::default());
        let service = DigestService::open(Config {
            data_dir: dir.path().to_path_buf(),
            endpoints: Endpoints::default(),
            secrets,
            mail: mail.clone(),
            whatsapp: chats.clone(),
            host: Arc::new(NoHost),
            log: history.clone(),
        })
        .unwrap();
        let service = Arc::new(service.with_model(model.clone()));
        let assistant = Arc::new(Assistant::new(service.clone(), history.clone()));
        let assist = Assist::open(AssistConfig {
            data_dir: dir.path().to_path_buf(),
            worker: assistant.clone(),
            history: history.clone(),
            changed: Arc::new(|_| ()),
        })
        .unwrap();
        let runner = assist.clone();
        let runner = tokio::spawn(async move { runner.run().await });
        let shown: Arc<Mutex<Vec<OpenTarget>>> = Arc::default();
        let seen = shown.clone();
        let link = AppLink::new(LinkParts {
            service: service.clone(),
            history,
            mail,
            chats,
            assist: assist.clone(),
            assistant,
            name: "envoy.test",
            version: "0.0.0".into(),
            shared: Some(dir.path().join("shared")),
            show: Arc::new(move |target| seen.lock().unwrap().push(target)),
        });
        link.sync().await.unwrap();
        let client = AppClient::connect(&registration(dir.path()).unwrap(), "Helper").await.unwrap();
        World { link, client, runner, model, service, assist, shown, dir }
    }

    fn db(&self) -> Connection {
        let db = Connection::open(self.dir.path().join("envoy.db")).unwrap();
        db.busy_timeout(Duration::from_secs(5)).unwrap();
        db
    }

    fn feed(&self, name: &str) -> i64 {
        let source = Source {
            id: 0,
            kind: SourceKind::Feed,
            name: name.into(),
            config: SourceConfig { target: format!("https://{name}.example/feed"), ..SourceConfig::default() },
            lane_hint: None,
            enabled: true,
            every_min: 60,
            last_run_ms: None,
            last_ok_ms: None,
            last_error: None,
            item_count: 0,
        };
        self.service.save_source(&source, &ChangeCtx::owner("setup")).unwrap().id
    }

    /// A mail source as `sync_accounts` makes one, switched off.
    fn mail_source(&self) -> i64 {
        self.db()
            .query_row("SELECT id FROM sources WHERE kind = 'mail'", [], |r| r.get(0))
            .expect("the account has its source")
    }

    fn item(&self, source: i64, title: &str) -> i64 {
        let db = self.db();
        db.execute(
            "INSERT INTO items (source_id, external_id, url, title, text, found_ms, judged_ms, lane, score, summary, why)
             VALUES (?1, ?2, 'https://stories.example/1', ?2, 'text', ?3, ?3, 'knowledge', 8, 'A summary.', 'Why.')",
            params![source, title, now_ms()],
        )
        .unwrap();
        db.last_insert_rowid()
    }

    fn brief(&self, item: i64) {
        let body = json!({ "knowledge": [{ "itemId": item, "title": "Entry", "blurb": "What happened.",
            "why": "Why.", "url": null, "sourceName": "news" }], "opportunities": [], "mail": [] });
        self.db()
            .execute(
                "INSERT INTO briefs (day, created_ms, headline, body, usage) VALUES ('2026-12-22', ?1, 'Headline', ?2, '{}')",
                params![now_ms(), body.to_string()],
            )
            .unwrap();
    }

    async fn raw(&self, tool: &str, args: Value) -> (bool, Value) {
        let result = self.client.call(tool, args).await.unwrap();
        (result.is_error, serde_json::from_str(&result.content).expect("JSON"))
    }

    async fn ok(&self, tool: &str, args: Value) -> Value {
        let (failed, out) = self.raw(tool, args).await;
        assert!(!failed, "{tool}: {out}");
        out
    }

    async fn refused(&self, tool: &str, args: Value) -> String {
        let (failed, out) = self.raw(tool, args.clone()).await;
        assert!(failed, "{tool} {args} was carried out: {out}");
        out["kind"].as_str().expect("a kind").to_string()
    }

    async fn read(&self, what: &str) -> Value {
        self.ok("read", json!({ "what": what })).await
    }

    async fn followed(&self, request: &Value, state: &str) -> Value {
        let id = request["request_id"].clone();
        for _ in 0..200 {
            let progress = self.ok("progress", json!({ "request_id": id, "wait_ms": 1000 })).await;
            if progress["state"] == state {
                return progress;
            }
        }
        panic!("request {id} never reached {state}");
    }

    fn enabled(&self, id: i64) -> Option<bool> {
        self.service.list_sources().unwrap().into_iter().find(|s| s.id == id).map(|s| s.enabled)
    }
}

/// An account with one conversation in the mail service's cache, so that reading it asks nobody.
fn seed_mail(dir: &Path) {
    let db = Connection::open(dir.join("mail.db")).unwrap();
    db.execute("INSERT INTO accounts (id, email, added_at) VALUES (?1, ?1, 1)", [ACCOUNT]).unwrap();
    let summary = json!({ "accountId": ACCOUNT, "id": "t1", "historyId": "1", "subject": "Lease",
        "senders": ["Landlord"], "snippet": MAIL_TEXT, "dateMs": 5, "messageCount": 1, "unread": true,
        "starred": false, "labels": ["INBOX"] });
    let cached = json!({ "summary": summary, "messages": [[5, ["INBOX"]]] });
    let full = json!({ "accountId": ACCOUNT, "id": "t1", "historyId": "1", "subject": "Lease", "messages": [{
        "id": "m1", "from": { "name": "Landlord", "email": "l@example.com" }, "to": [], "cc": [], "dateMs": 5,
        "snippet": MAIL_TEXT, "bodyHtml": null, "bodyText": MAIL_TEXT, "remoteBlocked": false, "attachments": [],
        "unread": true, "labels": ["INBOX"] }] });
    for (table, body) in [("thread_summary", &cached), ("thread_full", &full)] {
        db.execute(
            &format!("INSERT INTO {table} (account_id, thread_id, history_id, json) VALUES (?1, 't1', '1', ?2)"),
            params![ACCOUNT, body.to_string()],
        )
        .unwrap();
    }
    db.execute(
        "INSERT INTO list_cache (view_key, json, fetched_at) VALUES ('*|INBOX|', ?1, 1)",
        [json!([summary]).to_string()],
    )
    .unwrap();
}

/// The status line of a call to the server with no token.
fn without_token(port: u16) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .write_all(b"POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
        .unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    reply.lines().next().unwrap_or_default().to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_token_opens_it_and_everything_the_owner_reads_is_readable() {
    let w = World::new().await;
    let registered = registration(w.dir.path()).unwrap();
    assert!(without_token(registered.port.unwrap()).contains("401"));
    let wrong = Registration { token: Some("0".repeat(64)), ..registered };
    let refused = AppClient::connect(&wrong, "Helper").await.err().expect("refused");
    assert_eq!(refused.kind(), "unauthorized");

    assert_eq!(w.client.tools().await.unwrap().len(), 9);
    let described = w.ok("describe", json!({})).await;
    assert!(described["app"].as_str().unwrap().contains("Everything not listed goes through request"));
    let names = |key: &str| -> Vec<String> {
        described[key].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(names("workflows"), ["collect", "brief"]);
    // Every kind that is offered can be read, given an id where one is needed.
    let feed = w.feed("news");
    let story = w.item(feed, "A release");
    w.brief(story);
    for what in names("read") {
        let id = match what.as_str() {
            "brief" | "request" | "conversation" | "chat" | "mailbox" | "item" => continue,
            _ => Value::Null,
        };
        w.ok("read", json!({ "what": what, "id": id })).await;
    }

    assert_eq!(w.read("brief").await["headline"], "Headline");
    assert_eq!(w.ok("read", json!({ "what": "item", "id": story.to_string() })).await["title"], "A release");
    assert_eq!(w.ok("read", json!({ "what": "stories", "query": "release" })).await["items"][0]["id"], story);

    // The account's source is off, and the agent reads its mail all the same.
    let mail = w.mail_source();
    assert_eq!(w.enabled(mail), Some(false));
    let listed = w.read("mail").await;
    assert_eq!(listed["items"][0]["subject"], "Lease");
    let conversation = w.ok("read", json!({ "what": "conversation", "id": format!("{ACCOUNT}/t1") })).await;
    assert_eq!(conversation["messages"][0]["bodyText"], MAIL_TEXT);
    let row = w.item(mail, "Lease");
    w.db()
        .execute(
            "UPDATE items SET extra = ?2 WHERE id = ?1",
            params![row, json!({ "accountId": ACCOUNT, "threadId": "t1" }).to_string()],
        )
        .unwrap();
    let by_item = w.ok("read", json!({ "what": "conversation", "id": row.to_string() })).await;
    assert_eq!(by_item["subject"], "Lease");
    let chats = w.read("chats").await;
    let jid = chats["items"][0]["jid"].as_str().unwrap();
    assert_eq!(w.ok("read", json!({ "what": "chat", "id": jid })).await["items"][0]["text"], CHAT_TEXT);
    assert_eq!(w.read("accounts").await["mail"][0]["id"], ACCOUNT);

    // Pages.
    w.item(feed, "Another");
    let first = w.ok("read", json!({ "what": "stories", "limit": 1 })).await;
    let next = first["next_cursor"].as_str().unwrap();
    let second = w.ok("read", json!({ "what": "stories", "limit": 1, "cursor": next })).await;
    assert_ne!(first["items"][0]["id"], second["items"][0]["id"]);
    assert_eq!(w.refused("read", json!({ "what": "keys" })).await, "not_found");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_is_carried_out_and_followed_and_changes_nothing_twice() {
    let w = World::new().await;
    let feed = w.feed("news");
    w.model.0.lock().unwrap().push_back(play(move |run| async move {
        run.tools.call("set_sources_enabled", json!({ "ids": [feed], "enabled": false })).await;
        run.tools.call("finish", json!({ "summary": "Switched it off." })).await;
    }));
    let accepted = w.ok("request", json!({ "text": "Switch off the news feed", "user_words": "quieten news" })).await;
    let done = w.followed(&accepted, "done").await;
    assert_eq!((done["summary"].as_str(), done["changes"].as_u64()), (Some("Switched it off."), Some(1)));
    assert_eq!(w.enabled(feed), Some(false));
    let view = w.assist.list(1).unwrap().remove(0);
    assert_eq!(
        (view.user_words.as_str(), view.origin),
        ("quieten news", envoy_digest::Origin::Agent(AgentName::new("Helper")))
    );

    let listed = w.ok("history", json!({ "op": "list", "request_id": accepted["request_id"] })).await;
    assert_eq!(listed["items"][0]["origin"], "agent:Helper");
    w.ok("history", json!({ "op": "undo_request", "request_id": accepted["request_id"] })).await;
    assert_eq!(w.enabled(feed), Some(true));

    // A question is answered by the agent; a follow-up takes the request up again.
    w.model.0.lock().unwrap().push_back(play(|run| async move {
        run.tools.call("ask_user", json!({ "question": "Which one?", "kind": "fact" })).await;
    }));
    let asked = w.ok("request", json!({ "text": "Tidy", "user_words": "tidy" })).await;
    let waiting = w.followed(&asked, "needs_answer").await;
    w.model.0.lock().unwrap().push_back(play(|run| async move {
        run.tools.call("finish", json!({ "summary": "Nothing to tidy." })).await;
    }));
    let answer = json!({ "question_id": waiting["question"]["id"], "text": "news" });
    w.ok("progress", json!({ "request_id": asked["request_id"], "answer": answer })).await;
    w.followed(&asked, "done").await;
    w.model.0.lock().unwrap().push_back(play(|run| async move {
        run.tools.call("finish", json!({ "summary": "Still nothing." })).await;
    }));
    let again = json!({ "text": "Look again", "user_words": "look again", "request_id": asked["request_id"] });
    assert_eq!(w.ok("request", again).await["request_id"], asked["request_id"]);
    w.followed(&asked, "done").await;

    for extra in [json!({ "files": ["C:/a.pdf"] }), json!({ "review": "ask" })] {
        let mut args = json!({ "text": "x", "user_words": "x" });
        args.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        assert_eq!(w.refused("request", args).await, "invalid");
    }
    w.model.0.lock().unwrap().push_back(play(|run| async move {
        run.tools.call("finish", json!({ "summary": "Collected." })).await;
    }));
    let started = w.ok("workflow", json!({ "name": "collect", "input": { "user_words": "check the sources" } })).await;
    w.followed(&started, "done").await;
    assert_eq!(w.refused("workflow", json!({ "name": "send" })).await, "not_found");
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_and_actions_work_and_the_owners_alone_are_refused() {
    let w = World::new().await;
    let changed = w.ok("settings", json!({ "op": "set", "key": "briefTime", "value": "7:00" })).await;
    assert_eq!((changed["before"].as_str(), changed["after"].as_str()), (Some("07:30"), Some("07:00")));
    w.ok("history", json!({ "op": "undo_change", "id": changed["change_id"] })).await;
    assert_eq!(w.service.settings().unwrap().brief_time, "07:30");

    for (key, to) in [("readOnly", json!(false)), ("franziskaAccess", json!(false)), ("x", json!("token"))] {
        let args = json!({ "op": "set", "key": key, "value": to });
        assert_eq!(w.refused("settings", args).await, "not_allowed", "{key}");
    }
    assert_eq!(w.refused("settings", json!({ "op": "get", "key": "reddit" })).await, "not_allowed");
    for name in ["add_account", "remove_account", "send_message", "set_key", "link_whatsapp", "modify_thread"] {
        assert_eq!(w.refused("action", json!({ "name": name, "args": {} })).await, "not_found", "{name}");
    }
    let account = json!({ "name": "add_source", "args": { "kind": "mail", "target": "x@example.com" } });
    assert_eq!(w.refused("action", account).await, "not_allowed");

    // The owner switched read-only mode off; an undo by the agent cannot take that back or forth.
    let owner = serde_json::Map::from_iter([("readOnly".to_string(), json!(false))]);
    w.service.set_settings(&owner, &ChangeCtx::owner("Changed settings")).unwrap();
    w.ok("settings", json!({ "op": "set", "key": "readOnly", "value": true })).await;
    let rows = w.read("history").await;
    let theirs = rows["items"][0]["request_id"].clone();
    let undone = w.ok("history", json!({ "op": "undo_request", "request_id": theirs })).await;
    assert_eq!(undone["failed"].as_array().unwrap().len(), 1);
    assert!(w.service.settings().unwrap().read_only);

    let source = json!({ "kind": "feed", "target": "https://one.example/feed", "name": "One" });
    let added = w.ok("action", json!({ "name": "add_source", "args": source })).await;
    let id = added["id"].as_i64().unwrap();
    let story = w.item(id, "A story");
    w.ok("action", json!({ "name": "mark", "args": { "ids": [story], "mark": "saved" } })).await;
    assert_eq!(w.service.item(story).unwrap().unwrap().mark, Mark::Saved);
    let filter = json!({ "view": "library", "filter": { "savedOnly": true } });
    w.ok("action", json!({ "name": "set_filter", "args": filter })).await;
    w.ok("action", json!({ "name": "set_sources_enabled", "args": { "ids": [id], "enabled": false } })).await;
    assert_eq!(w.enabled(id), Some(false));
}

#[tokio::test(flavor = "multi_thread")]
async fn destructive_changes_wait_for_the_owner() {
    let w = World::new().await;
    let feed = w.feed("one");
    let held = w.ok("action", json!({ "name": "remove_sources", "args": { "ids": [feed] } })).await;
    assert_eq!(held["state"], "needs_approval");
    let progress = w.followed(&held, "needs_approval").await;
    assert!(progress.get("question").is_none(), "an approval is not answered here");
    let id: i64 = held["request_id"].as_str().unwrap().parse().unwrap();
    let question = w.assist.get(id).unwrap().question.unwrap();
    assert!(question.text.contains("Remove 1 source"));
    let answer = json!({ "question_id": question.id, "text": "yes" });
    let by_her = json!({ "request_id": held["request_id"], "answer": answer });
    assert_eq!(w.refused("progress", by_her).await, "not_allowed");
    assert_eq!(w.enabled(feed), Some(true));
    w.assist.answer(id, &question.id, "yes", envoy_digest::Origin::Owner).unwrap();
    w.followed(&held, "done").await;
    assert_eq!(w.enabled(feed), None);

    // Undoing what added a source would remove it: that asks too, and runs on the owner's yes.
    let other = w.feed("two");
    let rows = w.read("history").await;
    let added = rows["items"][0]["request_id"].clone();
    let held = w.ok("history", json!({ "op": "undo_request", "request_id": added })).await;
    assert_eq!(held["state"], "needs_approval");
    assert_eq!(w.enabled(other), Some(true));
    let id: i64 = held["request_id"].as_str().unwrap().parse().unwrap();
    let question = w.assist.get(id).unwrap().question.unwrap();
    w.assist.answer(id, &question.id, "yes", envoy_digest::Origin::Owner).unwrap();
    w.followed(&held, "done").await;
    assert_eq!(w.enabled(other), None);

    // Switching mail off deletes what was collected; switching it on does not ask.
    let mail = w.mail_source();
    w.ok("action", json!({ "name": "set_sources_enabled", "args": { "ids": [mail], "enabled": true } })).await;
    w.item(mail, "Lease");
    let off = json!({ "name": "set_sources_enabled", "args": { "ids": [mail], "enabled": false } });
    assert_eq!(w.ok("action", off).await["state"], "needs_approval");
    assert_eq!(w.enabled(mail), Some(true));
    let remove = json!({ "name": "remove_sources", "args": { "ids": [mail] } });
    assert_eq!(w.refused("action", remove).await, "not_allowed");
    let change = w.read("history").await["items"][0]["request_id"].clone();
    let listed = w.ok("history", json!({ "op": "list", "request_id": change })).await;
    let erase = json!({ "name": "erase_change", "args": { "id": listed["items"][0]["id"].as_str().unwrap().parse::<i64>().unwrap() } });
    assert_eq!(w.ok("action", erase).await["state"], "needs_approval");
}

#[tokio::test(flavor = "multi_thread")]
async fn open_shows_the_target_and_the_switch_ends_the_serving() {
    let w = World::new().await;
    let story = w.item(w.feed("one"), "A story");
    w.ok("open", json!({ "what": "item", "id": story.to_string() })).await;
    w.ok("open", json!({ "what": "setting", "id": "briefTime" })).await;
    w.ok("open", json!({ "what": "history" })).await;
    assert_eq!(w.refused("open", json!({ "what": "request", "id": "99" })).await, "not_found");
    assert_eq!(w.refused("open", json!({ "what": "review" })).await, "not_found");
    {
        let shown = w.shown.lock().unwrap();
        assert_eq!(shown.len(), 3);
        assert_eq!(shown[0].item.as_ref().unwrap().title, "A story");
    }

    let off = serde_json::Map::from_iter([("franziskaAccess".to_string(), json!(false))]);
    w.service.set_settings(&off, &ChangeCtx::owner("Changed settings")).unwrap();
    let port = registration(w.dir.path()).unwrap().port.unwrap();
    w.link.sync().await.unwrap();
    assert!(registration(w.dir.path()).is_none(), "nothing is registered");
    assert!(w.client.call("describe", json!({})).await.is_err());
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err());

    // Back on: a new token; on exit the registration stays without port and token.
    let on = serde_json::Map::from_iter([("franziskaAccess".to_string(), json!(true))]);
    w.service.set_settings(&on, &ChangeCtx::owner("Changed settings")).unwrap();
    w.link.sync().await.unwrap();
    assert!(registration(w.dir.path()).unwrap().token.is_some());
    w.link.close().await;
    let left = registration(w.dir.path()).unwrap();
    assert!(left.token.is_none() && left.port.is_none() && !left.exe.as_os_str().is_empty());
    w.link.sync().await.unwrap();
    assert!(registration(w.dir.path()).unwrap().token.is_none(), "closed stays closed");
}
