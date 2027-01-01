//! AC32: every change is recorded with who and why, and can be undone, restored and erased. The
//! service is built here without any stand-in server: no source is collected from the network (the
//! addresses are local ones, which are refused), no model is asked and no account signs in.

use std::path::Path;
use std::sync::Arc;

use agent_kit::AgentName;
use envoy_digest::history::{ChangeEntry, ChangeQuery, History, Keep, RequestState, Undone};
use envoy_digest::{
    Change, ChangeCtx, ChangeLog, Config, DigestService, Endpoints, KeyName, Mark, NoHost, OppStatus, Origin, RunWhat,
    SettingsPatch, Source, Target,
};
use envoy_mail::{MailService, MemoryStore};
use rusqlite::Connection;
use serde_json::{Value, json};

struct World {
    digest: DigestService,
    history: Arc<History>,
    whatsapp: Arc<envoy_whatsapp::Store>,
    dir: tempfile::TempDir,
}

fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemoryStore::default());
    let mail = MailService::open(envoy_mail::Config {
        data_dir: dir.path().to_path_buf(),
        endpoints: envoy_mail::Endpoints::default(),
        secrets: secrets.clone(),
    })
    .unwrap();
    let whatsapp = Arc::new(envoy_whatsapp::Store::open(dir.path()).unwrap());
    let history = Arc::new(History::open(&dir.path().join("history.db")).unwrap());
    let digest = DigestService::open(Config {
        data_dir: dir.path().to_path_buf(),
        endpoints: Endpoints::default(),
        secrets,
        mail: Arc::new(mail),
        whatsapp: whatsapp.clone(),
        host: Arc::new(NoHost),
        log: history.clone(),
    })
    .unwrap();
    World { digest, history, whatsapp, dir }
}

fn by(origin: Origin, label: &str) -> ChangeCtx {
    ChangeCtx { request: None, origin, label: label.into() }
}

fn owner(label: &str) -> ChangeCtx {
    ChangeCtx::owner(label)
}

fn patch(value: Value) -> SettingsPatch {
    value.as_object().unwrap().clone()
}

impl World {
    fn feed(&self, name: &str) -> Source {
        let source = serde_json::from_value(
            json!({ "kind": "feed", "name": name, "config": { "target": format!("http://127.0.0.1:1/{name}.xml") } }),
        )
        .unwrap();
        self.digest.save_source(&source, &owner(&format!("Add {name}"))).unwrap()
    }

    fn source(&self, id: i64) -> Option<Source> {
        self.digest.list_sources().unwrap().into_iter().find(|s| s.id == id)
    }

    fn switch(&self, id: i64, on: bool, ctx: &ChangeCtx) {
        let mut source = self.source(id).unwrap();
        source.enabled = on;
        self.digest.save_source(&source, ctx).unwrap();
    }

    fn set(&self, value: Value, ctx: &ChangeCtx) {
        self.digest.set_settings(&patch(value), ctx).unwrap();
    }

    fn database(&self) -> Connection {
        Connection::open(self.dir.path().join("envoy.db")).unwrap()
    }

    /// A collected story, as a run would have stored it.
    fn story(&self, source: i64, title: &str) -> i64 {
        let db = self.database();
        db.execute(
            "INSERT INTO items (source_id, external_id, title, found_ms) VALUES (?1, ?2, ?2, ?3)",
            rusqlite::params![source, title, chrono::Utc::now().timestamp_millis()],
        )
        .unwrap();
        db.last_insert_rowid()
    }

    fn mark(&self, id: i64) -> Value {
        serde_json::from_str(&self.digest.read_target(&Target::Item(id)).unwrap().unwrap()).unwrap()
    }

    /// Newest first.
    fn changes(&self) -> Vec<ChangeEntry> {
        self.history.changes(&self.digest, &ChangeQuery::default()).unwrap()
    }

    fn last(&self) -> ChangeEntry {
        self.changes().remove(0)
    }

    fn undo(&self, id: i64) -> Undone {
        self.history.undo_change(&self.digest, Origin::Owner, id).unwrap()
    }

    fn undo_request(&self, id: i64) -> Undone {
        self.history.undo_request(&self.digest, Origin::Owner, id).unwrap()
    }

    fn record_holds(&self, needle: &str) -> bool {
        holds(&self.dir.path().join("history.db"), needle)
    }
}

fn holds(path: &Path, needle: &str) -> bool {
    std::fs::read(path).unwrap().windows(needle.len()).any(|w| w == needle.as_bytes())
}

fn parsed(text: &Option<String>) -> Value {
    serde_json::from_str(text.as_deref().unwrap()).unwrap()
}

#[test]
fn every_change_is_listed_with_before_after_who_and_request() {
    let w = world();
    let feed = w.feed("Alpha");
    w.switch(feed.id, false, &by(Origin::Assistant, "switch it off"));
    w.set(json!({ "judgeLimit": 40, "profile": "Compilers." }), &by(Origin::Agent(AgentName::new("Helper")), "tune"));
    let story = w.story(feed.id, "A story about compilers");
    w.digest.mark_item(story, Mark::Saved, &owner("Save")).unwrap();
    w.digest.set_opportunity_status(story, Some(OppStatus::Applied), &owner("Applied")).unwrap();
    w.digest.delete_source(feed.id, &owner("Remove Alpha")).unwrap();

    let changes = w.changes();
    let what: Vec<&str> = changes.iter().rev().map(|c| c.what.as_str()).collect();
    assert_eq!(
        what,
        [
            "Added the source \"Alpha\"",
            "Switched off the source \"Alpha\"",
            "Changed settings: judge limit",
            "Edited the profile",
            "Changed a story: mark",
            "Changed a story: opportunity status",
            "Removed the source \"Alpha\"",
        ],
        "a removed source's stories have no title to show"
    );
    let off = &changes[5];
    assert_eq!((off.origin, off.label.as_str()), (Origin::Assistant, "switch it off"));
    assert_eq!(
        (parsed(&off.before)["enabled"].clone(), parsed(&off.after)["enabled"].clone()),
        (json!(true), json!(false))
    );
    assert!(!off.at.is_empty() && off.request.is_some());
    let (removed, added) = (&changes[0], &changes[6]);
    assert!(removed.after.is_none() && added.before.is_none());
    // Settings and profile saved together are one request; everything else has its own.
    assert_eq!(changes[3].request, changes[4].request);
    assert_eq!(changes[4].origin, Origin::Agent(AgentName::new("Helper")));
    let requests = w.history.requests(100).unwrap();
    assert_eq!(requests.len(), 6);
    assert_eq!(requests[0].label, "Remove Alpha");
    assert_eq!(requests[0].state, RequestState::Done);
    assert_eq!(w.history.requests(2).unwrap().len(), 2);
    let paged = w.history.changes(&w.digest, &ChangeQuery { before: Some(off.id), ..ChangeQuery::default() }).unwrap();
    assert_eq!(paged.len(), 1);
}

#[test]
fn a_story_is_named_by_its_title() {
    let w = world();
    let feed = w.feed("Alpha");
    let story = w.story(feed.id, "Zig reaches a milestone");
    w.digest.mark_item(story, Mark::Dismissed, &owner("Dismiss")).unwrap();
    assert_eq!(w.last().what, "Changed the story \"Zig reaches a milestone\": mark");
    w.undo(w.last().id);
    assert_eq!(w.mark(story)["mark"], "none");
}

#[test]
fn undoing_one_change_keeps_later_ones_and_an_undo_can_be_undone() {
    let w = world();
    w.set(json!({ "judgeLimit": 40 }), &owner("limit"));
    let first = w.last().id;
    w.set(json!({ "briefTime": "06:15" }), &owner("time"));
    let undone = w.undo(first);
    assert_eq!(undone.undone, [first]);
    assert!(undone.conflicts.is_empty() && undone.failed.is_empty());
    let settings = w.digest.settings().unwrap();
    assert_eq!((settings.judge_limit, settings.brief_time.as_str()), (300, "06:15"));
    assert!(w.changes().iter().any(|c| c.id == first && c.undone_by.is_some()));
    assert_eq!(w.last().undoes, Some(first));

    assert!(w.undo(first).undone.is_empty(), "already undone");
    w.undo_request(undone.request);
    assert_eq!(w.digest.settings().unwrap().judge_limit, 40);

    // Lines of the profile are merged.
    w.set(json!({ "profile": "Rust.\nCompilers." }), &owner("p1"));
    w.set(json!({ "profile": "Rust.\nCompilers.\nGames." }), &owner("p2"));
    let second = w.last().id;
    w.set(json!({ "profile": "Rust.\nCompilers.\nGames.\nRobots." }), &owner("p3"));
    w.undo(second);
    assert_eq!(w.digest.settings().unwrap().profile, "Rust.\nCompilers.\nRobots.");
}

#[test]
fn a_request_that_switched_off_three_sources_is_undone_and_redone_whole() {
    let w = world();
    let ids: Vec<i64> = ["A", "B", "C"].iter().map(|n| w.feed(n).id).collect();
    let ctx = w.digest.group(&by(Origin::Assistant, "drop the noisy feeds")).unwrap();
    ids.iter().for_each(|id| w.switch(*id, false, &ctx));
    let request = ctx.request.unwrap();
    assert!(w.history.requests(10).unwrap().iter().any(|r| r.id == request && r.changes == 3));

    let on = |w: &World| ids.iter().map(|id| w.source(*id).unwrap().enabled).collect::<Vec<_>>();
    let undone = w.undo_request(request);
    assert_eq!((undone.undone.len(), on(&w)), (3, vec![true; 3]));
    assert!(undone.notes.is_empty());
    w.undo_request(undone.request);
    assert_eq!(on(&w), vec![false; 3]);
}

#[test]
fn a_request_of_the_caller_is_opened_and_closed() {
    let w = world();
    let request = w.history.begin_request(Origin::Assistant, "tidy up").unwrap();
    assert!(w.history.requests(10).unwrap().is_empty(), "nothing changed yet");
    let ctx = ChangeCtx { request: Some(request), ..by(Origin::Assistant, "tidy up") };
    w.set(json!({ "judgeLimit": 40 }), &ctx);
    assert_eq!(w.history.requests(10).unwrap()[0].state, RequestState::Open);
    w.history.end_request(request, Some("The model stopped")).unwrap();
    assert_eq!(w.history.requests(10).unwrap()[0].state, RequestState::Stopped("The model stopped".into()));
}

/// What the Undo on the "removed" notification does: find the newest change to the source, take it back.
#[test]
fn undo_right_after_removing_a_source_brings_all_of_it_back_once() {
    let w = world();
    let feed = w.feed("Alpha");
    w.feed("Beta");
    w.switch(feed.id, false, &owner("Switch off"));
    let story = w.story(feed.id, "Kept story");
    w.digest.mark_item(story, Mark::Saved, &owner("Save")).unwrap();
    let (source, mark, count) = (w.source(feed.id), w.mark(story), w.digest.list_sources().unwrap().len());
    let newest = || {
        let query = json!({ "target": { "kind": "source", "id": feed.id.to_string() }, "limit": 1 });
        w.history.changes(&w.digest, &serde_json::from_value::<ChangeQuery>(query).unwrap()).unwrap().remove(0)
    };

    w.digest.delete_source(feed.id, &owner("Remove Alpha")).unwrap();
    assert!(w.source(feed.id).is_none());
    let removal = newest();
    assert!(removal.undoable && removal.after.is_none());
    assert_eq!(w.undo(removal.id).undone, [removal.id]);
    assert_eq!((w.source(feed.id), w.mark(story), w.digest.list_sources().unwrap().len()), (source, mark, count));

    // A second undo, also after a later change, leaves the source as it is now.
    w.switch(feed.id, true, &owner("Switch on"));
    let now = w.source(feed.id);
    if let Ok(again) = w.history.undo_change(&w.digest, Origin::Owner, removal.id) {
        assert!(again.undone.is_empty(), "{again:?}");
    }
    assert_eq!(w.source(feed.id), now);
}

#[tokio::test]
async fn a_removed_source_comes_back_with_its_stories_for_seven_days_and_says_so_after() {
    let w = world();
    let feed = w.feed("Alpha");
    w.story(feed.id, "Kept story");
    w.digest.delete_source(feed.id, &owner("Remove")).unwrap();
    let removal = w.last().id;
    let undone = w.undo(removal);
    assert!(undone.notes.is_empty());
    assert_eq!(w.source(feed.id).unwrap().item_count, 1);

    w.undo_request(undone.request);
    assert!(w.source(feed.id).is_none());
    let eight_days_ago = chrono::Utc::now().timestamp_millis() - 8 * 86_400_000;
    w.database().execute("UPDATE sources SET removed_ms = ?1 WHERE id = ?2", [eight_days_ago, feed.id]).unwrap();
    // The tidy after a run deletes it. No source is switched on, so nothing is fetched.
    w.digest.run(RunWhat::Collect, &|_| {}).await.unwrap();
    let kept: i64 = w.database().query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0)).unwrap();
    assert_eq!(kept, 0);

    // The newest change that left it removed: the undo of the undo.
    let again = w.changes().into_iter().find(|c| c.after.is_none() && c.undone_by.is_none()).unwrap();
    let undone = w.undo(again.id);
    let back = w.source(feed.id).unwrap();
    assert_eq!((back.name.as_str(), back.item_count), ("Alpha", 0));
    assert_eq!(
        undone.notes,
        ["No stories from the source \"Alpha\" are kept. They are collected again at the next run."]
    );
}

#[test]
fn switching_a_chat_source_back_on_says_its_stories_are_collected_again() {
    let w = world();
    w.whatsapp.set_linked(true).unwrap();
    w.digest.sync_accounts().unwrap();
    let chat = w.digest.list_sources().unwrap().remove(0);
    w.switch(chat.id, true, &owner("on"));
    w.story(chat.id, "A message");
    w.switch(chat.id, false, &owner("off"));
    assert_eq!(w.source(chat.id).unwrap().item_count, 0);

    let undone = w.undo(w.last().id);
    assert!(w.source(chat.id).unwrap().enabled);
    assert_eq!(undone.notes.len(), 1);
    assert!(undone.notes[0].contains("collected again"));
}

#[test]
fn what_cannot_be_undone_is_reported_and_the_rest_of_the_request_is_undone() {
    let w = world();
    w.whatsapp.set_linked(true).unwrap();
    w.digest.sync_accounts().unwrap();
    let chat = w.digest.list_sources().unwrap().remove(0);
    let feed = w.feed("Alpha");
    let story = w.story(feed.id, "Passing story");

    let ctx = w.digest.group(&by(Origin::Assistant, "many things")).unwrap();
    w.set(json!({ "judgeLimit": 40 }), &ctx);
    w.switch(chat.id, true, &ctx);
    w.digest.mark_item(story, Mark::Saved, &ctx).unwrap();

    w.database().execute("DELETE FROM items WHERE id = ?1", [story]).unwrap();
    w.whatsapp.set_linked(false).unwrap();
    w.digest.sync_accounts().unwrap();

    let undone = w.undo_request(ctx.request.unwrap());
    assert_eq!(undone.undone.len(), 1);
    assert!(undone.conflicts.is_empty());
    let messages: Vec<&str> = undone.failed.iter().map(|b| b.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "That story is no longer kept, so this cannot be undone.",
            "The account behind the source \"WhatsApp\" was removed, so this cannot be undone.",
        ]
    );
    assert_eq!(w.digest.settings().unwrap().judge_limit, 300);
}

/// What a row says about undo, as the window and a connected agent get it.
fn reach(entry: &ChangeEntry) -> (Value, String) {
    let row = serde_json::to_value(entry).unwrap();
    (row["undoable"].clone(), row["undoNote"].as_str().unwrap_or_default().to_string())
}

#[tokio::test]
async fn each_change_says_what_undo_does_not_bring_back() {
    let w = world();
    let row = |id: i64| reach(&w.changes().into_iter().find(|c| c.id == id).unwrap());
    let whole = (json!(true), String::new());
    w.whatsapp.set_linked(true).unwrap();
    w.digest.sync_accounts().unwrap();
    let chat = w.digest.list_sources().unwrap().remove(0);

    // Comes back whole: a public source added or switched, settings, the profile, a mark.
    let feed = w.feed("Alpha");
    assert_eq!(reach(&w.last()), whole);
    w.switch(feed.id, false, &owner("off"));
    assert_eq!(reach(&w.last()), whole);
    w.set(json!({ "judgeLimit": 40, "keepDays": 60, "profile": "Compilers." }), &owner("tune"));
    assert!(w.changes()[..2].iter().all(|c| reach(c) == whole));
    let story = w.story(feed.id, "Passing story");
    w.digest.mark_item(story, Mark::Saved, &owner("Save")).unwrap();
    let marked = w.last().id;
    assert_eq!(row(marked), whole);
    w.undo(marked);
    assert_eq!(row(marked), (json!(false), String::new()), "done already");
    let again = w.last().id;
    assert_eq!(row(again), whole, "an undo can be undone");

    // A shorter time to keep stories: what was deleted meanwhile is gone.
    w.set(json!({ "keepDays": 10 }), &owner("shorter"));
    let (undoable, note) = reach(&w.last());
    assert!(undoable == true && note.contains("deleted because of it do not come back"), "{note}");

    // Mail and WhatsApp keep nothing once switched off.
    w.switch(chat.id, true, &owner("on"));
    let on = w.last().id;
    let (undoable, note) = row(on);
    assert!(undoable == true && note.contains("Undo also deletes what was collected"), "{note}");
    w.switch(chat.id, false, &owner("off"));
    let off = w.last().id;
    let (undoable, note) = row(off);
    assert!(undoable == true && note.contains("was deleted for good"), "{note}");

    // A removed source keeps its stories for seven days.
    w.digest.delete_source(feed.id, &owner("Remove")).unwrap();
    let removed = w.last().id;
    let (undoable, note) = row(removed);
    assert!(undoable == true && note.contains("kept for seven days"), "{note}");
    let eight_days_ago = chrono::Utc::now().timestamp_millis() - 8 * 86_400_000;
    w.database().execute("UPDATE sources SET removed_ms = ?1 WHERE id = ?2", [eight_days_ago, feed.id]).unwrap();
    w.digest.run(RunWhat::Collect, &|_| {}).await.unwrap();
    let (undoable, note) = row(removed);
    assert!(undoable == true && note.contains("no longer kept"), "{note}");

    // The story went with its source, and the account is gone: these say why, as undo itself does.
    w.whatsapp.set_linked(false).unwrap();
    w.digest.sync_accounts().unwrap();
    for id in [again, off] {
        let (undoable, note) = row(id);
        assert_eq!(undoable, json!(false));
        assert_eq!(w.undo(id).failed[0].message, note);
    }

    // Erasing is final, also for the neighbour that held the same text.
    w.set(json!({ "profile": "Secret." }), &owner("p1"));
    let secret = w.last().id;
    w.set(json!({ "profile": "Harmless." }), &owner("p2"));
    let next = w.last().id;
    w.history.erase(secret, true).unwrap();
    for id in [secret, next] {
        let (undoable, note) = row(id);
        assert!(undoable == false && note.contains("erased for good"), "{note}");
        assert_eq!(w.undo(id).failed[0].message, note);
    }
    let requests = w.history.requests(3).unwrap();
    assert_eq!(requests.iter().map(|r| (r.changes, r.erased)).collect::<Vec<_>>(), [(1, 1), (1, 1), (1, 0)]);
}

#[test]
fn a_field_changed_again_is_a_question_settled_either_way() {
    let w = world();
    for (keep, expected) in [(Keep::Current, 90), (Keep::Wanted, 300)] {
        w.set(json!({ "judgeLimit": 300 }), &owner("reset"));
        w.set(json!({ "judgeLimit": 40 }), &owner("first"));
        let first = w.last().id;
        w.set(json!({ "judgeLimit": 90 }), &owner("second"));
        let undone = w.undo(first);
        assert!(undone.undone.is_empty() && undone.failed.is_empty());
        assert_eq!(undone.conflicts.len(), 1);
        w.history.resolve(&w.digest, Origin::Owner, &undone.conflicts[0], keep).unwrap();
        assert_eq!(w.digest.settings().unwrap().judge_limit, expected);
    }
}

#[test]
fn an_earlier_profile_is_restored() {
    let w = world();
    w.set(json!({ "profile": "First." }), &owner("p1"));
    let first = w.last().id;
    w.set(json!({ "profile": "Second." }), &owner("p2"));
    let versions = w.history.profile_versions().unwrap();
    let texts: Vec<_> = versions.iter().map(|v| v.content.as_deref().unwrap()).collect();
    assert_eq!(texts, ["Second.", "First."]);

    let restored = w.history.restore_profile(&w.digest, Origin::Owner, first).unwrap();
    assert_eq!(w.digest.settings().unwrap().profile, "First.");
    w.undo_request(restored.request);
    assert_eq!(w.digest.settings().unwrap().profile, "Second.");
}

#[test]
fn an_erased_change_is_gone_for_good_and_no_key_is_ever_recorded() {
    let w = world();
    w.digest.set_key(KeyName::X, "secret-token-4711").unwrap();
    w.set(json!({ "profile": "xylophone-diary" }), &owner("p1"));
    let secret = w.last().id;
    w.set(json!({ "profile": "Harmless." }), &owner("p2"));
    w.set(json!({ "judgeLimit": 40 }), &owner("limit"));
    assert!(w.record_holds("xylophone-diary"));
    assert!(!w.record_holds("secret-token-4711"));

    assert!(w.history.erase(secret, false).is_err(), "needs confirming");
    assert!(w.record_holds("xylophone-diary"));
    w.history.erase(secret, true).unwrap();
    assert!(!w.record_holds("xylophone-diary"), "also where it was the text before a later change");
    let entry = w.changes().into_iter().find(|c| c.id == secret).unwrap();
    assert!(entry.erased && entry.before.is_none() && entry.after.is_none());
    assert!(w.history.restore_profile(&w.digest, Origin::Owner, secret).is_err());
    let undone = w.undo(secret);
    assert_eq!(undone.failed[0].message, "The recorded text was erased for good, so this cannot be undone.");
    assert_eq!(w.digest.settings().unwrap().profile, "Harmless.");
}

#[test]
fn only_the_owner_can_undo_read_only_mode_away() {
    let w = world();
    w.set(json!({ "readOnly": false }), &owner("open up"));
    w.set(json!({ "readOnly": true }), &by(Origin::Assistant, "close"));
    let closed = w.last();
    for origin in [Origin::Assistant, Origin::Agent(AgentName::new("Helper"))] {
        let undone = w.history.undo_request(&w.digest, origin, closed.request.unwrap()).unwrap();
        assert_eq!(undone.failed[0].message, "Only you can switch read-only mode off.");
        assert!(w.digest.settings().unwrap().read_only);
    }
    w.undo(closed.id);
    assert!(!w.digest.settings().unwrap().read_only);
}

#[test]
fn a_write_that_fails_leaves_no_record() {
    let w = world();
    let ctx = owner("never happens");
    let change = Change { target: Target::Profile, before: Some(String::new()), after: Some("x".into()) };
    let id = w.history.record(&ctx, &change).unwrap();
    w.history.retract(id);
    assert!(w.changes().is_empty() && w.history.requests(10).unwrap().is_empty());
}

/// The window and the command line each hold the record.
#[test]
fn two_processes_can_write_the_record_at_once() {
    const EACH: usize = 40;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.db");
    std::thread::scope(|scope| {
        for name in ["window", "command line"] {
            let path = &path;
            scope.spawn(move || {
                let history = History::open(path).unwrap();
                for n in 0..EACH {
                    let change = Change {
                        target: Target::Profile,
                        before: Some(n.to_string()),
                        after: Some(format!("{name} {n}")),
                    };
                    history.record(&owner(name), &change).unwrap();
                    history.requests(5).unwrap();
                }
            });
        }
    });
    let history = History::open(&path).unwrap();
    assert_eq!(history.profile_versions().unwrap().len(), 2 * EACH);
    assert_eq!(history.requests(usize::MAX).unwrap().len(), 2 * EACH);
}

#[test]
fn what_was_saved_before_agents_had_names_still_reads_and_undoes() {
    let w = world();
    w.set(json!({ "agentAccess": false }), &owner("access"));
    w.set(json!({ "judgeLimit": 40 }), &by(Origin::Agent(AgentName::new("Helper")), "tune"));
    let path = w.dir.path().join("history.db");
    let old = Connection::open(&path).unwrap();
    old.execute_batch(
        "PRAGMA journal_mode=TRUNCATE;
         UPDATE changes SET origin = 'franziska' WHERE origin LIKE 'agent%';
         UPDATE changes SET before = replace(before, 'agentAccess', 'franziskaAccess'),
                            after = replace(after, 'agentAccess', 'franziskaAccess');",
    )
    .unwrap();
    w.database()
        .execute_batch(
            "UPDATE settings SET value = replace(value, 'agentAccess', 'franziskaAccess') WHERE key = 'settings'",
        )
        .unwrap();
    assert!(!w.digest.settings().unwrap().agent_access);

    let history = History::open(&path).unwrap();
    let changes = history.changes(&w.digest, &ChangeQuery::default()).unwrap();
    assert_eq!(changes[0].origin, Origin::Agent(AgentName::new("Franziska")));
    history.undo_change(&w.digest, Origin::Owner, changes[1].id).unwrap();
    assert!(w.digest.settings().unwrap().agent_access);
}
