//! AC5: every action reaches the server for the whole conversation and shows in the next list.

mod support;

use envoy_mail::{Action, View};
use support::{FakeGoogle, FakeThread, ready};

const ADA: &str = "ada@example.org";

#[tokio::test]
async fn actions_change_the_conversation_on_the_server() {
    let fake = FakeGoogle::start();
    let mut two = FakeThread::simple("t1", 2_000, "Bob <bob@x.org>", "Lunch");
    let mut reply = two.messages[0].clone();
    reply.id = "m-t1-2".into();
    reply.date_ms = 2_500;
    two.messages.push(reply);
    fake.add_account(ADA, vec![two, FakeThread::simple("t2", 1_000, "Cy <cy@x.org>", "Dinner")]);
    let (service, _dir, _secrets) = ready(&fake);
    fake.connect(&service, ADA).await;

    let inbox = View::inbox();
    let row = |page: &envoy_mail::ThreadPage, id: &str| page.threads.iter().find(|t| t.id == id).cloned();
    let page = service.list_threads(&inbox, None).await.unwrap();
    assert!(row(&page, "t1").unwrap().unread);
    assert_eq!(service.mailbox(ADA).await.unwrap().inbox_unread, 2);

    service.modify_thread(ADA, "t1", Action::MarkRead).await.unwrap();
    assert!(fake.lock().thread_mut(ADA, "t1").messages.iter().all(|m| !m.labels.contains(&"UNREAD".to_string())));
    let page = service.list_threads(&inbox, None).await.unwrap();
    assert!(!row(&page, "t1").unwrap().unread);
    let mailbox = service.mailbox(ADA).await.unwrap();
    assert_eq!(mailbox.inbox_unread, 1);
    assert!(mailbox.labels.iter().any(|l| l.name == "Receipts" && !l.system));

    service.modify_thread(ADA, "t1", Action::MarkUnread).await.unwrap();
    service.modify_thread(ADA, "t1", Action::Star).await.unwrap();
    let page = service.list_threads(&inbox, None).await.unwrap();
    let t1 = row(&page, "t1").unwrap();
    assert!(t1.unread && t1.starred);

    service.modify_thread(ADA, "t1", Action::Unstar).await.unwrap();
    service.modify_thread(ADA, "t1", Action::Archive).await.unwrap();
    assert!(!fake.lock().thread_mut(ADA, "t1").has("INBOX"));
    let page = service.list_threads(&inbox, None).await.unwrap();
    assert!(row(&page, "t1").is_none(), "an archived conversation leaves the inbox");
    let all = service.list_threads(&View::default(), None).await.unwrap();
    assert!(!row(&all, "t1").unwrap().starred, "but stays in all mail");

    service.modify_thread(ADA, "t1", Action::MoveToInbox).await.unwrap();
    assert!(row(&service.list_threads(&inbox, None).await.unwrap(), "t1").is_some());

    service.modify_thread(ADA, "t2", Action::Trash).await.unwrap();
    assert!(fake.lock().thread_mut(ADA, "t2").has("TRASH"));
    assert!(row(&service.list_threads(&inbox, None).await.unwrap(), "t2").is_none());
    let bin = service.list_threads(&View { label: Some("TRASH".into()), ..View::default() }, None).await.unwrap();
    assert!(row(&bin, "t2").is_some());
    assert_eq!(fake.lock().count("POST /gmail/v1/users/me/threads/t2/trash"), 1);

    let gone = service.modify_thread(ADA, "missing", Action::Star).await.unwrap_err();
    assert_eq!(gone.kind(), "not_found");
}

/// AC28: in read-only mode no action reaches Gmail, and the service starts that way.
#[tokio::test]
async fn read_only_mode_refuses_every_action_before_it_reaches_gmail() {
    let fake = FakeGoogle::start();
    fake.add_account(ADA, vec![FakeThread::simple("t1", 2_000, "Bob <bob@x.org>", "Lunch")]);
    let (service, dir, secrets) = ready(&fake);
    let fresh = fake.service(dir.path(), secrets);
    assert!(fresh.read_only(), "a new service is read-only until told otherwise");

    fake.connect(&service, ADA).await;
    service.set_read_only(true);
    let before = fake.lock().thread_mut(ADA, "t1").messages[0].labels.clone();
    for action in [
        Action::MarkRead,
        Action::MarkUnread,
        Action::Star,
        Action::Unstar,
        Action::Archive,
        Action::MoveToInbox,
        Action::Trash,
    ] {
        let err = service.modify_thread(ADA, "t1", action).await.unwrap_err();
        assert_eq!(err.kind(), "read_only");
    }
    assert_eq!(fake.lock().count("POST /gmail"), 0, "nothing was sent to Gmail");
    assert_eq!(fake.lock().thread_mut(ADA, "t1").messages[0].labels, before);

    // Reading still works.
    let page = service.list_threads(&View::inbox(), None).await.unwrap();
    assert!(page.threads.iter().any(|t| t.id == "t1" && t.unread));
}
