//! AC1, AC2 and the sign-in part of AC9.

mod support;

use std::sync::Arc;

use mailroom_core::{Error, MemoryStore, View};
use support::{CLIENT_ID, FakeGoogle, FakeThread, browser, ready, secret};

fn two_accounts(fake: &FakeGoogle) {
    fake.add_account("Ada@example.org", vec![FakeThread::simple("a1", 2_000, "Bob <bob@x.org>", "Hello Ada")]);
    fake.add_account("grace@example.org", vec![FakeThread::simple("g1", 1_000, "Cy <cy@x.org>", "Hello Grace")]);
}

#[tokio::test]
async fn sign_in_needs_the_oauth_client_first() {
    let fake = FakeGoogle::start();
    let dir = tempfile::tempdir().unwrap();
    let service = fake.service(dir.path(), Arc::new(MemoryStore::default()));
    assert!(!service.oauth_client_ready().unwrap());
    let err = service.sign_in(None, &browser).await.unwrap_err();
    assert_eq!(err.kind(), "needs_client");

    assert!(service.set_oauth_client("not a client id", None).is_err());
    service.set_oauth_client(&format!(r#"{{"installed":{{"client_id":"{CLIENT_ID}"}}}}"#), None).unwrap();
    assert!(service.oauth_client_ready().unwrap());
}

#[tokio::test]
async fn two_accounts_connect_with_pkce_over_loopback() {
    let fake = FakeGoogle::start();
    two_accounts(&fake);
    let (service, _dir, _secrets) = ready(&fake);

    fake.connect(&service, "Ada@example.org").await;
    {
        let state = fake.lock();
        let auth = &state.last_auth;
        assert_eq!(auth["code_challenge_method"], "S256");
        assert!(auth["code_challenge"].len() >= 43);
        assert!(auth["redirect_uri"].starts_with("http://127.0.0.1:"));
        assert_eq!(auth["scope"], "https://www.googleapis.com/auth/gmail.modify");
        assert_eq!(auth["access_type"], "offline");
        assert!(auth["prompt"].contains("consent"));
        assert_eq!(auth["client_id"], CLIENT_ID);
    }
    fake.connect(&service, "grace@example.org").await;

    let accounts = service.list_accounts().unwrap();
    let emails: Vec<&str> = accounts.iter().map(|a| a.email.as_str()).collect();
    assert_eq!(emails, ["Ada@example.org", "grace@example.org"]);
    assert_eq!(accounts[0].id, "ada@example.org");

    // Signing in again as a connected account replaces its credential, not the row.
    fake.connect(&service, "Ada@example.org").await;
    assert_eq!(service.list_accounts().unwrap().len(), 2);
}

#[tokio::test]
async fn a_request_with_the_wrong_state_does_not_end_sign_in() {
    let fake = FakeGoogle::start();
    two_accounts(&fake);
    let (service, _dir, _secrets) = ready(&fake);
    fake.lock().next_login = "grace@example.org".into();

    let intruder_then_browser = |url: &str| {
        let url = url.to_string();
        tokio::spawn(async move {
            let parsed = url::Url::parse(&url).unwrap();
            let redirect = parsed.query_pairs().find(|(k, _)| k == "redirect_uri").unwrap().1.into_owned();
            let probe = reqwest::get(format!("{redirect}/?code=stolen&state=guess")).await.unwrap();
            assert_eq!(probe.status(), 404);
            let _ = reqwest::get(url).await;
        });
    };
    let account = service.sign_in(None, &intruder_then_browser).await.unwrap();
    assert_eq!(account.id, "grace@example.org");
}

#[tokio::test]
async fn sign_in_can_be_cancelled() {
    let fake = FakeGoogle::start();
    let (service, _dir, _secrets) = ready(&fake);
    let service = Arc::new(service);
    let waiting = {
        let service = service.clone();
        tokio::spawn(async move { service.sign_in(None, &|_| {}).await })
    };
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    service.cancel_sign_in();
    assert!(matches!(waiting.await.unwrap(), Err(Error::Cancelled)));
}

#[tokio::test]
async fn accounts_survive_a_restart_and_removal_leaves_nothing() {
    let fake = FakeGoogle::start();
    two_accounts(&fake);
    let (service, dir, secrets) = ready(&fake);
    fake.connect(&service, "Ada@example.org").await;
    fake.connect(&service, "grace@example.org").await;
    assert_eq!(service.list_threads(&View::inbox(), None).await.unwrap().threads.len(), 2);
    let refresh = secret(&secrets, "refresh-token:ada@example.org").expect("refresh token stored as a secret");
    drop(service);

    // A new service on the same folder has no access token in memory and must renew it.
    let service = fake.service(dir.path(), secrets.clone());
    assert_eq!(service.list_accounts().unwrap().len(), 2);
    let page = service.list_threads(&View::inbox(), None).await.unwrap();
    assert_eq!(page.threads.len(), 2);
    assert!(page.errors.is_empty());

    // N1: no credential in the database or its journal.
    for entry in std::fs::read_dir(dir.path()).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(&refresh) && !text.contains("refresh-secret") && !text.contains("access-"));
        assert!(!text.contains("test-secret"));
    }

    service.remove_account("ada@example.org").await.unwrap();
    assert_eq!(service.list_accounts().unwrap().len(), 1);
    assert_eq!(secret(&secrets, "refresh-token:ada@example.org"), None);
    let page = service.list_threads(&View::inbox(), None).await.unwrap();
    assert!(page.threads.iter().all(|t| t.account_id == "grace@example.org"));
    drop(service);
    let db = std::fs::read(dir.path().join("mailroom.db")).unwrap();
    assert!(!String::from_utf8_lossy(&db).contains("Hello Ada"), "removed account's mail is still cached");
}

#[tokio::test]
async fn a_revoked_account_is_reported_as_needing_sign_in() {
    let fake = FakeGoogle::start();
    two_accounts(&fake);
    let (service, dir, secrets) = ready(&fake);
    fake.connect(&service, "Ada@example.org").await;
    fake.connect(&service, "grace@example.org").await;
    drop(service);

    fake.lock().revoked.push("Ada@example.org".into());
    let service = fake.service(dir.path(), secrets);
    let page = service.list_threads(&View::inbox(), None).await.unwrap();
    assert_eq!(page.threads.len(), 1, "the healthy account is still listed");
    assert_eq!(page.errors.len(), 1);
    assert_eq!(page.errors[0].account_id, "ada@example.org");
    assert_eq!(page.errors[0].kind, "needs_sign_in");
    let ada = service.list_accounts().unwrap().into_iter().find(|a| a.id == "ada@example.org").unwrap();
    assert!(ada.needs_sign_in);

    // Signing in again clears it.
    fake.lock().revoked.clear();
    fake.connect(&service, "Ada@example.org").await;
    assert!(service.list_accounts().unwrap().iter().all(|a| !a.needs_sign_in));
    assert!(service.list_threads(&View::inbox(), None).await.unwrap().errors.is_empty());
}
