//! AC31: one write layer. Every change takes the same path whoever makes it: it is recorded, its
//! side effects reach the host, and what changed is reported.

mod support;

use std::sync::{Arc, Mutex};

use envoy_digest::{
    Change, ChangeCtx, ChangeLog, Changed, Config, DigestService, Error, Host, ItemFilter, KeyName, Mark, NoHost,
    NoLog, OppStatus, Origin, Result, RunWhat, SettingsPatch, SourceKind, Target,
};
use rusqlite::Connection;
use serde_json::{Value, json};
use support::{World, owner, quiet, rss, source, world};

const DAY_MS: i64 = 86_400_000;

/// What reached the host.
#[derive(Default)]
struct Told {
    read_only: Mutex<Vec<bool>>,
    autostart: Mutex<Vec<bool>>,
    changed: Mutex<Vec<Changed>>,
}

impl Told {
    fn take(&self) -> Vec<Changed> {
        std::mem::take(&mut self.changed.lock().unwrap())
    }
}

impl Host for Told {
    fn set_read_only(&self, on: bool) {
        self.read_only.lock().unwrap().push(on);
    }
    fn set_autostart(&self, on: bool) {
        self.autostart.lock().unwrap().push(on);
    }
    fn changed(&self, changed: &[Changed]) {
        self.changed.lock().unwrap().extend_from_slice(changed);
    }
}

/// A record of changes that can be told to refuse.
#[derive(Default)]
struct Log {
    records: Mutex<Vec<(ChangeCtx, Change)>>,
    retracted: Mutex<Vec<i64>>,
    /// Refuse the record with this number (the first is 1).
    refuse: Mutex<Option<usize>>,
    /// Called while recording, before the write is committed.
    look: Mutex<Option<Box<dyn Fn() + Send>>>,
}

impl ChangeLog for Log {
    fn record(&self, ctx: &ChangeCtx, change: &Change) -> Result<i64> {
        if let Some(look) = &*self.look.lock().unwrap() {
            look();
        }
        let mut records = self.records.lock().unwrap();
        if *self.refuse.lock().unwrap() == Some(records.len() + 1) {
            return Err(Error::Other("the record is full".into()));
        }
        records.push((ctx.clone(), change.clone()));
        Ok(records.len() as i64)
    }

    fn retract(&self, id: i64) {
        self.retracted.lock().unwrap().push(id);
    }

    fn group(&self, ctx: &ChangeCtx) -> Result<ChangeCtx> {
        Ok(ChangeCtx { request: ctx.request.or(Some(7)), ..ctx.clone() })
    }
}

impl Log {
    fn take(&self) -> Vec<(ChangeCtx, Change)> {
        std::mem::take(&mut self.records.lock().unwrap())
    }
}

/// Another service on the same data folder, as the command line or a second caller has.
fn second(w: &World, host: Arc<dyn Host>, log: Arc<dyn ChangeLog>) -> DigestService {
    DigestService::open(Config {
        data_dir: w.dir.path().to_path_buf(),
        endpoints: w.fake.endpoints(),
        secrets: w.secrets.clone(),
        mail: w.mail.clone(),
        whatsapp: w.whatsapp.clone(),
        host,
        log,
    })
    .unwrap()
}

fn watched(w: &World) -> (DigestService, Arc<Told>, Arc<Log>) {
    let (told, log) = (Arc::new(Told::default()), Arc::new(Log::default()));
    let service = second(w, told.clone(), log.clone());
    told.take();
    (service, told, log)
}

fn patch(value: Value) -> SettingsPatch {
    value.as_object().unwrap().clone()
}

fn database(w: &World) -> Connection {
    Connection::open(w.dir.path().join("envoy.db")).unwrap()
}

fn parsed(text: &Option<String>) -> Value {
    serde_json::from_str(text.as_deref().unwrap()).unwrap()
}

#[test]
fn read_only_and_autostart_reach_the_host_from_any_caller() {
    let w = world();
    let (digest, told, _) = watched(&w);
    // Opening applies read-only, and leaves starting with Windows as the system has it.
    assert_eq!(*told.read_only.lock().unwrap(), [true]);
    assert!(told.autostart.lock().unwrap().is_empty());

    for origin in [Origin::Owner, Origin::Assistant, Origin::Franziska] {
        for (read_only, autostart) in [(false, true), (true, false)] {
            let ctx = ChangeCtx { request: None, origin, label: "switch".into() };
            digest.set_settings(&patch(json!({ "readOnly": read_only, "autostart": autostart })), &ctx).unwrap();
            assert_eq!(told.read_only.lock().unwrap().last(), Some(&read_only));
            assert_eq!(told.autostart.lock().unwrap().last(), Some(&autostart));
        }
    }
}

#[test]
fn saving_one_field_leaves_a_field_changed_in_between() {
    let w = world();
    let (first, ..) = watched(&w);
    let (other, ..) = watched(&w);
    let loaded = first.settings().unwrap();
    assert!(loaded.franziska_access);
    other.set_settings(&patch(json!({ "judgeLimit": 500, "profile": "Compilers." })), &owner()).unwrap();
    let saved = first.set_settings(&patch(json!({ "briefTime": "06:15" })), &owner()).unwrap();
    assert_eq!((saved.brief_time.as_str(), saved.judge_limit, saved.profile.as_str()), ("06:15", 500, "Compilers."));
    assert!(first.set_settings(&patch(json!({ "briefTim": "06:15" })), &owner()).is_err(), "unknown name");
    assert!(first.set_settings(&patch(json!({ "judgeLimit": "many" })), &owner()).is_err(), "wrong type");
    assert_eq!(first.settings().unwrap(), saved);
}

#[test]
fn every_change_is_recorded_and_reported() {
    let w = world();
    let (digest, told, log) = watched(&w);

    digest.set_settings(&patch(json!({ "judgeLimit": 40, "profile": "Compilers." })), &owner()).unwrap();
    assert_eq!(told.take(), [Changed::Settings, Changed::Profile]);
    let records = log.take();
    assert_eq!(records.len(), 2);
    assert!(records.iter().all(|(ctx, _)| ctx.request == Some(7)), "one request for both");
    assert_eq!(parsed(&records[0].1.before)["judgeLimit"], 300);
    assert_eq!(parsed(&records[0].1.after)["judgeLimit"], 40);
    assert!(parsed(&records[0].1.after).get("profile").is_none());
    assert_eq!((records[1].1.target.clone(), records[1].1.after.as_deref()), (Target::Profile, Some("Compilers.")));

    // Nothing differs: nothing to record or report.
    digest.set_settings(&patch(json!({ "judgeLimit": 40 })), &owner()).unwrap();
    assert!(told.take().is_empty() && log.take().is_empty());

    let added = digest.save_source(&source(SourceKind::Feed, "A", &w.fake.url("/a.xml")), &owner()).unwrap();
    assert_eq!(told.take(), [Changed::Source(added.id)]);
    let records = log.take();
    assert_eq!((records[0].0.request, records[0].1.before.clone()), (None, None));
    assert_eq!(parsed(&records[0].1.after)["name"], "A");

    let mut off = added.clone();
    off.enabled = false;
    digest.save_source(&off, &owner()).unwrap();
    assert_eq!(told.take(), [Changed::Source(added.id)]);
    let records = log.take();
    assert_eq!(parsed(&records[0].1.before)["enabled"], true);
    assert_eq!(parsed(&records[0].1.after)["enabled"], false);

    digest.delete_source(added.id, &owner()).unwrap();
    assert_eq!(told.take(), [Changed::Source(added.id)]);
    assert_eq!(log.take()[0].1.after, None);
    digest.delete_source(added.id, &owner()).unwrap();
    assert!(told.take().is_empty() && log.take().is_empty(), "already gone");
    assert!(matches!(digest.save_source(&off, &owner()), Err(Error::NotFound)));

    // Keys are reported, so that the window looks again, and never recorded.
    digest.set_key(KeyName::X, "secret-token").unwrap();
    assert_eq!(told.take(), [Changed::Keys]);
    assert!(log.take().is_empty());
}

#[test]
fn a_change_is_recorded_before_it_is_written_and_a_refused_one_is_not_written() {
    let w = world();
    let (digest, told, log) = watched(&w);
    let db = database(&w);
    let count = move || db.query_row("SELECT COUNT(*) FROM sources", [], |r| r.get::<_, i64>(0)).unwrap();
    *log.look.lock().unwrap() = Some(Box::new(move || assert_eq!(count(), 0, "not yet visible")));
    digest.save_source(&source(SourceKind::Feed, "A", "https://a.example/f.xml"), &owner()).unwrap();
    *log.look.lock().unwrap() = None;
    log.take();
    told.take();

    // The second of two records is refused: the first is taken back and nothing is written.
    *log.refuse.lock().unwrap() = Some(2);
    let both = patch(json!({ "judgeLimit": 40, "profile": "Compilers." }));
    assert!(digest.set_settings(&both, &owner()).is_err());
    assert_eq!(*log.retracted.lock().unwrap(), [1]);
    let settings = digest.settings().unwrap();
    assert_eq!((settings.judge_limit, settings.profile.as_str()), (300, ""));
    assert!(told.take().is_empty());

    *log.refuse.lock().unwrap() = Some(log.records.lock().unwrap().len() + 1);
    assert!(digest.save_source(&source(SourceKind::Feed, "B", "https://b.example/f.xml"), &owner()).is_err());
    assert_eq!(digest.list_sources().unwrap().len(), 1);
}

#[tokio::test]
async fn a_removed_source_leaves_every_list_and_is_deleted_after_seven_days() {
    let w = world();
    w.digest.set_key(KeyName::Anthropic, "k").unwrap();
    w.fake.set(
        "/a.xml",
        rss(&[("Zig compiler reaches a self-hosting milestone", "https://s.example/zig", "Release notes.")]),
    );
    w.fake.set(
        "/b.xml",
        rss(&[("Zig compiler reaches a self-hosting milestone", "https://s.example/zig", "The same story.")]),
    );
    let a = w.digest.save_source(&source(SourceKind::Feed, "A", &w.fake.url("/a.xml")), &owner()).unwrap();
    w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    w.digest.save_source(&source(SourceKind::Feed, "B", &w.fake.url("/b.xml")), &owner()).unwrap();
    w.digest.run(RunWhat::Brief, &quiet).await.unwrap();
    let list = |w: &World| w.digest.list_items(&ItemFilter::default()).unwrap();
    assert_eq!((list(&w).len(), list(&w)[0].coverage), (1, 1));
    let item = list(&w)[0].id;
    w.digest.mark_item(item, Mark::Saved, &owner()).unwrap();

    w.digest.delete_source(a.id, &owner()).unwrap();
    let left = list(&w);
    assert_eq!(left.len(), 1, "the other source's copy stands on its own");
    assert_ne!(left[0].id, item);
    assert!(w.digest.list_sources().unwrap().iter().all(|s| s.id != a.id));
    let brief = w.digest.overview().unwrap().brief.unwrap();
    assert!(brief.knowledge[0].item.is_none(), "the brief keeps its words, not the story");

    let kept = |w: &World| -> (i64, i64) {
        let db = database(w);
        let count = |sql: &str| db.query_row(sql, [a.id], |r| r.get(0)).unwrap();
        (count("SELECT COUNT(*) FROM sources WHERE id = ?1"), count("SELECT COUNT(*) FROM items WHERE source_id = ?1"))
    };
    let age = |days: i64| {
        let then = chrono::Utc::now().timestamp_millis() - days * DAY_MS;
        database(&w).execute("UPDATE sources SET removed_ms = ?1 WHERE id = ?2", [then, a.id]).unwrap();
    };
    age(6);
    w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert_eq!(kept(&w), (1, 1));
    age(8);
    w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert_eq!(kept(&w), (0, 0));
    // Its number is never given to another source.
    let next = w.digest.save_source(&source(SourceKind::Feed, "C", &w.fake.url("/a.xml")), &owner()).unwrap();
    assert!(next.id > a.id + 1);
}

#[tokio::test]
async fn every_target_can_be_read_and_put_back_without_a_record() {
    let w = world();
    w.digest.set_key(KeyName::Anthropic, "k").unwrap();
    w.fake.set("/a.xml", rss(&[("A story about compilers and their tools", "https://a.example/1", "text")]));
    let (digest, told, log) = watched(&w);
    let feed = digest.save_source(&source(SourceKind::Feed, "A", &w.fake.url("/a.xml")), &owner()).unwrap();
    digest.run(RunWhat::Collect, &quiet).await.unwrap();
    let item = digest.list_items(&ItemFilter::default()).unwrap()[0].id;

    let targets = [Target::Source(feed.id), Target::Settings, Target::Profile, Target::Item(item)];
    let before: Vec<_> = targets.iter().map(|t| digest.read_target(t).unwrap()).collect();

    digest.delete_source(feed.id, &owner()).unwrap();
    digest
        .set_settings(&patch(json!({ "readOnly": false, "notify": false, "profile": "New words." })), &owner())
        .unwrap();
    digest.mark_item(item, Mark::More, &owner()).unwrap();
    digest.set_important(item, Some(true), &owner()).unwrap();
    digest.set_opportunity_status(item, Some(OppStatus::Interested), &owner()).unwrap();
    assert_eq!(digest.read_target(&Target::Source(feed.id)).unwrap(), None);
    log.take();
    told.take();

    for (target, content) in targets.iter().zip(&before) {
        digest.apply_target(target, content.as_deref()).unwrap();
        assert_eq!(&digest.read_target(target).unwrap(), content, "{target:?}");
    }
    assert!(log.take().is_empty());
    assert_eq!(told.take(), [Changed::Source(feed.id), Changed::Settings, Changed::Profile, Changed::Item(item)]);
    assert_eq!(told.read_only.lock().unwrap().last(), Some(&true), "putting settings back applies them");
    assert_eq!(digest.list_items(&ItemFilter::default()).unwrap().len(), 1);

    let view = Target::View("library".into());
    assert_eq!(digest.read_target(&view).unwrap(), None);
    digest.apply_target(&view, Some(r#"{"lane":"knowledge"}"#)).unwrap();
    assert_eq!(digest.read_target(&view).unwrap().as_deref(), Some(r#"{"lane":"knowledge"}"#));
    digest.apply_target(&view, None).unwrap();
    assert_eq!(digest.read_target(&view).unwrap(), None);

    digest.apply_target(&Target::Source(feed.id), None).unwrap();
    assert!(digest.list_sources().unwrap().is_empty());
    assert!(digest.apply_target(&Target::Settings, None).is_err());
    assert!(digest.apply_target(&Target::Item(item + 100), before[3].as_deref()).is_err());
}

#[test]
fn a_write_by_a_second_service_is_noticed_by_the_first() {
    let w = world();
    let (first, told, _) = watched(&w);
    first.set_settings(&patch(json!({ "notify": false })), &owner()).unwrap();
    told.take();
    assert!(!first.notice_external_changes().unwrap(), "its own writes are not news");
    assert!(told.take().is_empty());

    let other = second(&w, Arc::new(NoHost), Arc::new(NoLog::default()));
    other.set_settings(&patch(json!({ "readOnly": false, "autostart": true })), &owner()).unwrap();
    assert!(first.notice_external_changes().unwrap());
    assert_eq!(told.take(), [Changed::Everything]);
    assert_eq!(told.read_only.lock().unwrap().last(), Some(&false));
    assert_eq!(told.autostart.lock().unwrap().last(), Some(&true));
    assert!(!first.notice_external_changes().unwrap());
}

#[test]
fn listing_writes_nothing_and_accounts_are_followed_when_asked() {
    let w = world();
    let (digest, told, log) = watched(&w);
    w.whatsapp.set_linked(true).unwrap();
    assert!(digest.list_sources().unwrap().is_empty());
    digest.overview().unwrap();
    assert!(told.take().is_empty());

    digest.sync_accounts().unwrap();
    let chat = digest.list_sources().unwrap().remove(0);
    assert_eq!((chat.kind, chat.enabled), (SourceKind::WhatsApp, false));
    assert_eq!(told.take(), [Changed::Source(chat.id)]);
    digest.sync_accounts().unwrap();
    assert!(told.take().is_empty() && log.take().is_empty(), "Envoy's own changes are not recorded");
}

/// A database from before sources could be marked removed keeps everything it held.
#[test]
fn an_older_database_is_brought_up_to_date() {
    let w = world();
    let dir = tempfile::tempdir().unwrap();
    let db = Connection::open(dir.path().join("envoy.db")).unwrap();
    db.execute_batch(
        "CREATE TABLE sources (
             id INTEGER PRIMARY KEY, kind TEXT NOT NULL, name TEXT NOT NULL, config TEXT NOT NULL,
             lane_hint TEXT, enabled INTEGER NOT NULL DEFAULT 1, every_min INTEGER NOT NULL DEFAULT 180,
             state TEXT NOT NULL DEFAULT '{}', last_run_ms INTEGER, last_ok_ms INTEGER, last_error TEXT);
         CREATE TABLE items (
             id INTEGER PRIMARY KEY, source_id INTEGER NOT NULL, external_id TEXT NOT NULL, url TEXT,
             canon_url TEXT, title TEXT NOT NULL, author TEXT NOT NULL DEFAULT '', text TEXT NOT NULL DEFAULT '',
             published_ms INTEGER, found_ms INTEGER NOT NULL, same_as INTEGER, extra TEXT NOT NULL DEFAULT '{}',
             judged_ms INTEGER, lane TEXT, score INTEGER, summary TEXT, why TEXT, tags TEXT, opp TEXT,
             mark TEXT NOT NULL DEFAULT 'none', opp_status TEXT, brief_id INTEGER, important INTEGER,
             notified INTEGER NOT NULL DEFAULT 0, UNIQUE (source_id, external_id));
         CREATE TABLE briefs (
             id INTEGER PRIMARY KEY, day TEXT NOT NULL UNIQUE, created_ms INTEGER NOT NULL,
             headline TEXT NOT NULL, body TEXT NOT NULL, usage TEXT NOT NULL);
         CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         INSERT INTO sources (id, kind, name, config) VALUES (3, 'feed', 'Old', '{\"target\":\"https://o.example\"}');
         INSERT INTO items (id, source_id, external_id, title, found_ms, mark, important)
             VALUES (9, 3, 'x', 'Kept story', 1, 'saved', 1);
         INSERT INTO settings (key, value) VALUES ('settings', '{\"profile\":\"Mine.\",\"readOnly\":false}');
         PRAGMA user_version = 2;",
    )
    .unwrap();
    drop(db);
    let digest = DigestService::open(Config {
        data_dir: dir.path().to_path_buf(),
        endpoints: w.fake.endpoints(),
        secrets: w.secrets.clone(),
        mail: w.mail.clone(),
        whatsapp: w.whatsapp.clone(),
        host: Arc::new(NoHost),
        log: Arc::new(NoLog::default()),
    })
    .unwrap();
    let sources = digest.list_sources().unwrap();
    assert_eq!((sources[0].id, sources[0].name.as_str(), sources[0].item_count), (3, "Old", 1));
    let item = digest.list_items(&ItemFilter::default()).unwrap().remove(0);
    assert_eq!((item.id, item.mark, item.important_set), (9, Mark::Saved, Some(true)));
    let settings = digest.settings().unwrap();
    assert_eq!((settings.profile.as_str(), settings.read_only, settings.franziska_access), ("Mine.", false, true));
}
