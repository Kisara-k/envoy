//! AC33: the saved filter of a view, the noise share of a source and "since you last looked".
//! Stories are written straight into the database, as a run would have left them; the model is
//! scripted and nothing is collected from anywhere.

mod support;

use std::sync::Arc;

use envoy_digest::history::{ChangeQuery, History};
use envoy_digest::{
    Config, DigestService, Endpoints, ItemFilter, Lane, ListName, NoHost, Origin, Source, SourceKind, ViewFilter, ai,
};
use envoy_mail::{MailService, MemoryStore};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use support::{Reply, Scripted, declined, fails, owner, source};

const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 24 * HOUR_MS;

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn day(ahead: i64) -> String {
    (chrono::Local::now() + chrono::TimeDelta::days(ahead)).format("%Y-%m-%d").to_string()
}

struct World {
    digest: DigestService,
    history: Arc<History>,
    model: Arc<Scripted>,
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
        whatsapp,
        host: Arc::new(NoHost),
        log: history.clone(),
    })
    .unwrap();
    let model = Arc::new(Scripted::default());
    let digest = digest.with_model(model.clone());
    World { digest, history, model, dir }
}

/// How a story was judged.
struct Story<'a> {
    title: &'a str,
    lane: &'a str,
    score: u32,
    deadline: Option<String>,
    found_ms: i64,
}

fn story(title: &str) -> Story<'_> {
    Story { title, lane: "opportunity", score: 8, deadline: None, found_ms: now() - HOUR_MS }
}

impl World {
    fn feed(&self, name: &str) -> Source {
        let feed = source(SourceKind::Feed, name, &format!("http://127.0.0.1:1/{name}.xml"));
        self.digest.save_source(&feed, &owner()).unwrap()
    }

    fn db(&self) -> Connection {
        Connection::open(self.dir.path().join("envoy.db")).unwrap()
    }

    fn add(&self, source: i64, story: Story<'_>) -> i64 {
        let db = self.db();
        let opp = story.deadline.map(|d| json!({ "deadline": d }).to_string());
        db.execute(
            "INSERT INTO items (source_id, external_id, title, text, found_ms, judged_ms, lane, score, why, opp)
             VALUES (?1, ?2, ?2, ?3, ?4, ?4, ?5, ?6, 'Because', ?7)",
            params![
                source,
                story.title,
                format!("Text of {}", story.title),
                story.found_ms,
                story.lane,
                story.score,
                opp
            ],
        )
        .unwrap();
        db.last_insert_rowid()
    }

    /// Answers "yes" for the titles that hold `word`.
    fn fits_when(&self, word: &'static str) {
        self.model.answers(move |asked| {
            let answers: Vec<Value> = asked
                .carried()
                .as_array()
                .unwrap()
                .iter()
                .map(|s| json!({ "n": s["n"], "fits": s["title"].as_str().unwrap().contains(word) }))
                .collect();
            json!({ "answers": answers })
        });
    }

    fn titles(&self, name: ListName) -> Vec<String> {
        let list = futures::executor::block_on(self.digest.view(name, &ItemFilter::default())).unwrap();
        let mut titles: Vec<String> = list.items.into_iter().map(|i| i.title).collect();
        titles.sort();
        titles
    }

    /// How many stories all requests so far carried.
    fn asked(&self) -> usize {
        self.model.asked().iter().map(|a| a.carried().as_array().unwrap().len()).sum()
    }
}

fn solo() -> ViewFilter {
    ViewFilter { deadline_within_days: Some(14), condition: Some("can enter alone".into()), ..ViewFilter::default() }
}

#[tokio::test]
async fn a_filter_shows_only_what_matches_asks_once_per_story_and_is_cleared_by_undo() {
    let w = world();
    let feed = w.feed("Contests").id;
    for (title, deadline) in
        [("Solo cup", Some(3)), ("Team cup", Some(5)), ("Solo later", Some(40)), ("Solo undated", None)]
    {
        w.add(feed, Story { deadline: deadline.map(day), ..story(title) });
    }
    w.add(feed, Story { lane: "knowledge", deadline: Some(day(3)), ..story("Solo article") });
    w.fits_when("Solo");

    let saved = w.digest.set_view(ListName::Opportunities, Some(&solo()), &owner()).unwrap();
    assert_eq!(saved, Some(solo()));
    let list = w.digest.view(ListName::Opportunities, &ItemFilter::default()).await.unwrap();
    assert_eq!(list.filter, Some(solo()));
    assert_eq!(list.items.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["Solo cup"]);
    assert_eq!((list.unchecked, list.problem.clone(), list.limited), (0, None, false));

    // Only what passed the fields was asked about, once, without tools and marked as content.
    assert_eq!(w.asked(), 2);
    let asked = w.model.asked();
    assert!(asked[0].task == ai::JUDGE && asked[0].system.contains("can enter alone"));
    assert!(asked[0].schema.is_some() && asked[0].user().contains("<<<content>>>"));
    w.digest.view(ListName::Opportunities, &ItemFilter::default()).await.unwrap();
    assert_eq!(w.asked(), 2);
    // A story that arrives later is the only one asked about then.
    w.add(feed, Story { deadline: Some(day(2)), ..story("Solo new") });
    w.digest.view(ListName::Opportunities, &ItemFilter::default()).await.unwrap();
    assert_eq!(w.asked(), 3);

    let change = w.history.changes(&w.digest, &ChangeQuery::default()).unwrap().remove(0);
    assert_eq!(change.what, "Set the filter of the opportunities view");
    w.history.undo_change(&w.digest, Origin::Owner, change.id).unwrap();
    assert_eq!(w.digest.view_filter(ListName::Opportunities).unwrap(), None);
    let all = w.digest.view(ListName::Opportunities, &ItemFilter::default()).await.unwrap();
    assert_eq!((all.filter, all.items.len()), (None, 5));
    assert_eq!(w.asked(), 3);
}

#[tokio::test]
async fn a_filter_keeps_to_the_fields_of_its_view_and_combines_with_the_views_own_choice() {
    let w = world();
    let (a, b) = (w.feed("A").id, w.feed("B").id);
    w.add(a, Story { lane: "knowledge", ..story("Rust in A") });
    w.add(a, Story { lane: "none", score: 1, ..story("Rust aside") });
    w.add(b, Story { lane: "knowledge", ..story("Rust in B") });

    let filter = ViewFilter { source_id: Some(a), query: Some("  rust ".into()), ..ViewFilter::default() };
    let saved = w.digest.set_view(ListName::Library, Some(&filter), &owner()).unwrap().unwrap();
    assert_eq!(saved.query.as_deref(), Some("rust"));
    assert_eq!(w.titles(ListName::Library), ["Rust aside", "Rust in A"]);
    let relevant = ItemFilter { relevant_only: true, ..ItemFilter::default() };
    assert_eq!(w.digest.view(ListName::Library, &relevant).await.unwrap().items.len(), 1);
    assert!(w.model.asked().is_empty(), "fields need no model");

    let lane = ViewFilter { lane: Some(Lane::Knowledge), ..ViewFilter::default() };
    assert!(w.digest.set_view(ListName::Inbox, Some(&lane), &owner()).is_err());
    let gone = ViewFilter { source_id: Some(999), ..ViewFilter::default() };
    assert!(w.digest.set_view(ListName::Library, Some(&gone), &owner()).is_err());
    // An empty filter clears.
    assert_eq!(w.digest.set_view(ListName::Library, Some(&ViewFilter::default()), &owner()).unwrap(), None);
    assert_eq!(w.titles(ListName::Library).len(), 3);
}

#[tokio::test]
async fn a_condition_that_cannot_be_answered_says_why_and_messages_go_to_their_own_task() {
    let w = world();
    let feed = w.feed("Contests").id;
    w.add(feed, story("Solo cup"));
    let filter = ViewFilter { condition: Some("can enter alone".into()), ..ViewFilter::default() };
    w.digest.set_view(ListName::Opportunities, Some(&filter), &owner()).unwrap();
    w.model.script(|_| fails("no_model", "No model is chosen for Judge items."));
    let list = w.digest.view(ListName::Opportunities, &ItemFilter::default()).await.unwrap();
    assert_eq!((list.items.len(), list.unchecked), (0, 1));
    assert_eq!(list.problem.as_deref(), Some("No model is chosen for Judge items."));
    // A declined story counts as not fitting and is not asked about again.
    w.model.script(|_| declined());
    let list = w.digest.view(ListName::Opportunities, &ItemFilter::default()).await.unwrap();
    assert_eq!((list.items.len(), list.unchecked, list.problem), (0, 0, None));

    // Mail of a switched-on account is asked of the mail task; a switched-off one is never asked.
    let db = w.db();
    db.execute(
        "INSERT INTO sources (kind, name, config, enabled) VALUES ('mail', 'me@example.com', '{}', 1),
         ('mail', 'off@example.com', '{}', 0)",
        [],
    )
    .unwrap();
    let ids: Vec<i64> = db
        .prepare("SELECT id FROM sources WHERE kind = 'mail' ORDER BY enabled DESC")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    w.add(ids[0], Story { lane: "mail", ..story("Reply to Sam") });
    w.add(ids[1], Story { lane: "mail", ..story("Reply to nobody") });
    w.model.script(|asked| {
        let answers: Vec<Value> =
            asked.carried().as_array().unwrap().iter().map(|s| json!({ "n": s["n"], "fits": true })).collect();
        Reply::Form(json!({ "answers": answers }))
    });
    let before = w.model.asked().len();
    w.digest.set_view(ListName::Inbox, Some(&filter), &owner()).unwrap();
    assert_eq!(w.titles(ListName::Inbox), ["Reply to Sam"]);
    let asked = w.model.asked().split_off(before);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].task, ai::JUDGE_MAIL);
    assert!(!asked[0].user().contains("nobody"));
}

#[test]
fn the_noise_share_counts_recent_judged_stories_and_needs_ten_of_them() {
    let w = world();
    let (noisy, few, old) = (w.feed("Noisy").id, w.feed("Few").id, w.feed("Old").id);
    for n in 0..12 {
        // Eight of the first ten are not worth showing: by lane or by a low score.
        let (lane, score) = match n {
            0..=5 => ("none", 6),
            6..=8 => ("knowledge", 3),
            _ => ("knowledge", 4),
        };
        w.add(noisy, Story { lane, score, ..story(&format!("n{n}")) });
    }
    for n in 0..9 {
        w.add(few, Story { lane: "none", ..story(&format!("f{n}")) });
    }
    for n in 0..11 {
        w.add(old, Story { lane: "none", found_ms: now() - 29 * DAY_MS, ..story(&format!("o{n}")) });
    }
    let noise = w.digest.source_noise().unwrap();
    assert_eq!(noise.len(), 1);
    let n = &noise[0];
    assert_eq!((n.source_id, n.judged, n.not_worth), (noisy, 12, 9));
    assert!((n.share - 0.75).abs() < 1e-9);
    w.add(few, Story { lane: "knowledge", ..story("tenth") });
    let few_noise = w.digest.source_noise().unwrap().into_iter().find(|n| n.source_id == few).unwrap();
    assert!((few_noise.share - 0.9).abs() < 1e-9 && few_noise.share >= envoy_digest::NOISY_SHARE);
}

#[test]
fn since_you_last_looked_lists_what_came_after() {
    let w = world();
    let feed = w.feed("Contests").id;
    let off = w.feed("Off").id;
    let db = w.db();
    let put = |key: &str, value: i64| {
        db.execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)", params![key, value.to_string()])
            .unwrap();
    };

    let first = w.digest.seen().unwrap();
    assert_eq!(first.away_from_ms, None);
    // Never away: everything counts, also what arrived before the latest look.
    w.add(feed, Story { found_ms: now() - HOUR_MS, ..story("First find") });
    let new = w.digest.arrived_since(None).unwrap();
    assert_eq!(new.since_ms, 0);
    assert_eq!(new.stories.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["First find"]);
    // A short gap is not an absence.
    put("last_seen_ms", now() - 11 * HOUR_MS);
    assert_eq!(w.digest.seen().unwrap().away_from_ms, None);
    let left = now() - 2 * DAY_MS;
    put("last_seen_ms", left);
    // Still away: what came since the last look.
    assert_eq!(w.digest.arrived_since(None).unwrap().since_ms, left);
    let back = w.digest.seen().unwrap();
    assert_eq!(back.away_from_ms, Some(left));
    assert!(back.last_seen_ms > left);
    assert_eq!(w.digest.seen().unwrap().away_from_ms, Some(left));

    db.execute("INSERT INTO sources (kind, name, config, enabled) VALUES ('whatsapp', 'WhatsApp', '{}', 1)", [])
        .unwrap();
    let chats = db.last_insert_rowid();
    w.add(chats, Story { lane: "mail", ..story("Priya") });
    w.add(chats, Story { lane: "mail", found_ms: left - HOUR_MS, ..story("Older chat") });
    w.add(chats, Story { lane: "none", score: 2, ..story("Small talk") });
    w.add(feed, Story { deadline: Some(day(2)), ..story("Closing soon") });
    w.add(feed, Story { deadline: Some(day(-1)), ..story("Missed") });
    w.add(feed, Story { deadline: Some(day(30)), ..story("Far off") });
    w.add(feed, Story { deadline: Some(day(3)), found_ms: left - HOUR_MS, ..story("Already known") });
    let brief = |at: i64, name: &str| {
        db.execute(
            "INSERT INTO briefs (day, created_ms, headline, body, usage) VALUES (?1, ?2, ?1, '{}', '{}')",
            params![name, at],
        )
        .unwrap();
    };
    brief(left - HOUR_MS, "2000-01-01");
    brief(now() - HOUR_MS, "2000-01-02");
    for (id, at) in [(feed, now() - HOUR_MS), (off, now() - HOUR_MS)] {
        db.execute("UPDATE sources SET last_error = 'No answer', last_run_ms = ?2 WHERE id = ?1", params![id, at])
            .unwrap();
    }
    db.execute("UPDATE sources SET enabled = 0 WHERE id = ?1", [off]).unwrap();

    let arrived = w.digest.arrived_since(None).unwrap();
    assert_eq!(arrived.since_ms, left);
    assert_eq!(arrived.briefs.iter().map(|b| b.day.as_str()).collect::<Vec<_>>(), ["2000-01-02"]);
    assert_eq!(arrived.important.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["Priya"]);
    assert_eq!(arrived.deadlines.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["Missed", "Closing soon"]);
    assert_eq!(arrived.failing.iter().map(|s| s.id).collect::<Vec<_>>(), [feed]);
    assert!(w.digest.arrived_since(Some(now() + HOUR_MS)).unwrap().important.is_empty());
}

#[test]
fn looking_is_not_a_recorded_change() {
    let w = world();
    w.digest.seen().unwrap();
    assert!(w.history.changes(&w.digest, &ChangeQuery::default()).unwrap().is_empty());
}
