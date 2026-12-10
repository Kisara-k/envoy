//! AC3, AC7, AC8 and the offline part of AC9.

mod support;

use std::collections::HashSet;

use mailroom_core::{Config, Endpoints, MailService, ThreadSummary, View};
use support::{FakeGoogle, FakeThread, ready};

const ADA: &str = "ada@example.org";
const GRACE: &str = "grace@example.org";

/// Ada's mail is dense and recent, Grace's sparse and reaching further back, so the pages of the
/// two accounts cover very different spans of time.
fn seed(fake: &FakeGoogle) {
    let ada =
        (0..60).map(|i| FakeThread::simple(&format!("a{i}"), 100_000 - i * 10, "Bob <bob@x.org>", &format!("Ada {i}")));
    let grace = (0..40)
        .map(|i| FakeThread::simple(&format!("g{i}"), 100_005 - i * 1000, "Cy <cy@x.org>", &format!("Grace {i}")));
    fake.add_account(ADA, ada.collect());
    fake.add_account(GRACE, grace.collect());
}

async fn connected(fake: &FakeGoogle) -> (MailService, tempfile::TempDir, std::sync::Arc<mailroom_core::MemoryStore>) {
    seed(fake);
    let (service, dir, secrets) = ready(fake);
    fake.connect(&service, ADA).await;
    fake.connect(&service, GRACE).await;
    (service, dir, secrets)
}

fn strictly_newest_first(rows: &[ThreadSummary]) -> bool {
    rows.windows(2).all(|w| w[0].date_ms > w[1].date_ms)
}

#[tokio::test]
async fn combined_list_is_newest_first_and_only_appends() {
    let fake = FakeGoogle::start();
    let (service, _dir, _secrets) = connected(&fake).await;

    let first = service.list_threads(&View::inbox(), None).await.unwrap();
    assert!(first.errors.is_empty() && !first.stale);
    assert!(first.threads.len() >= 25, "a first page should fill the screen, got {}", first.threads.len());
    assert!(strictly_newest_first(&first.threads));
    assert!(first.threads.iter().any(|t| t.account_id == ADA) && first.threads.iter().any(|t| t.account_id == GRACE));
    let row = first.threads.iter().find(|t| t.id == "a0").unwrap();
    assert_eq!(
        (row.subject.as_str(), row.senders.as_slice(), row.unread, row.starred),
        ("Ada 0", &["Bob".to_string()][..], true, false)
    );

    let mut all = first.threads.clone();
    let mut cursor = first.cursor;
    let mut pages = 1;
    while let Some(c) = cursor {
        let page = service.list_threads(&View::inbox(), Some(&c)).await.unwrap();
        assert!(!page.threads.is_empty() || page.cursor.is_none());
        all.extend(page.threads);
        cursor = page.cursor;
        pages += 1;
        assert!(pages < 30, "paging does not end");
    }
    // Appending page after page never puts a newer conversation below an older one.
    assert!(strictly_newest_first(&all), "pages are out of order when appended");
    assert_eq!(all.len(), 100);
    assert_eq!(all.iter().map(|t| (&t.account_id, &t.id)).collect::<HashSet<_>>().len(), 100);
}

#[tokio::test]
async fn account_label_and_search_reach_only_what_was_chosen() {
    let fake = FakeGoogle::start();
    let (service, _dir, _secrets) = connected(&fake).await;
    fake.lock().touch(ADA, "a3", |labels| labels.push("STARRED".into()));
    fake.lock().log.clear();

    let view = View { account: Some(GRACE.into()), label: Some("INBOX".into()), query: None };
    let page = service.list_threads(&view, None).await.unwrap();
    assert!(page.threads.iter().all(|t| t.account_id == GRACE));
    assert_eq!(fake.lock().count("GET /gmail/v1/users/me/threads?"), 1, "only the chosen account is asked");

    let starred = View { label: Some("STARRED".into()), ..View::default() };
    let page = service.list_threads(&starred, None).await.unwrap();
    assert_eq!(page.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a3"]);
    assert!(page.threads[0].starred);
    assert!(fake.lock().count("labelIds=STARRED") == 2);

    let search = View { query: Some("grace 17".into()), ..View::default() };
    let page = service.list_threads(&search, None).await.unwrap();
    assert_eq!(page.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["g17"]);
    assert!(page.cursor.is_none());
    assert_eq!(fake.lock().count("q=grace+17"), 2);
}

#[tokio::test]
async fn an_unchanged_refresh_costs_one_request_per_account() {
    let fake = FakeGoogle::start();
    let (service, _dir, _secrets) = connected(&fake).await;
    let first = service.list_threads(&View::inbox(), None).await.unwrap();

    fake.lock().log.clear();
    let again = service.list_threads(&View::inbox(), None).await.unwrap();
    assert_eq!(again.threads, first.threads);
    {
        let state = fake.lock();
        assert_eq!(state.count("GET /gmail/v1/users/me/threads?"), 2, "{:?}", state.log);
        assert_eq!(state.count("GET /gmail/v1/users/me/threads/"), 0, "{:?}", state.log);
        assert_eq!(state.log.len(), 2, "{:?}", state.log);
    }

    // Read on another device: the history id moves, and only that conversation is fetched again.
    fake.lock().touch(ADA, "a1", |labels| labels.retain(|l| l != "UNREAD"));
    fake.lock().log.clear();
    let changed = service.list_threads(&View::inbox(), None).await.unwrap();
    assert!(!changed.threads.iter().find(|t| t.id == "a1").unwrap().unread);
    let state = fake.lock();
    assert_eq!(state.count("GET /gmail/v1/users/me/threads/"), 1, "{:?}", state.log);
    assert_eq!(state.count("GET /gmail/v1/users/me/threads/a1"), 1);
}

#[tokio::test]
async fn offline_shows_the_last_known_list_marked_stale() {
    let fake = FakeGoogle::start();
    let (service, dir, secrets) = connected(&fake).await;
    let known = service.list_threads(&View::inbox(), None).await.unwrap();
    drop(service);

    // Same data, but Google cannot be reached (nothing listens on port 9).
    let dead = "http://127.0.0.1:9".to_string();
    let endpoints =
        Endpoints { auth_url: dead.clone(), token_url: dead.clone(), revoke_url: dead.clone(), api_base: dead };
    let offline = MailService::open(Config { data_dir: dir.path().to_path_buf(), endpoints, secrets }).unwrap();
    let page = offline.list_threads(&View::inbox(), None).await.unwrap();
    assert!(page.stale);
    assert_eq!(page.threads, known.threads);
    assert_eq!(page.errors.len(), 2);
    assert!(page.errors.iter().all(|e| e.kind == "offline"));
    assert!(page.cursor.is_none());

    // A view never fetched has nothing to fall back on, and says so.
    let other = offline.list_threads(&View { label: Some("SENT".into()), ..View::default() }, None).await.unwrap();
    assert!(other.threads.is_empty() && !other.stale && other.errors.len() == 2);
}
