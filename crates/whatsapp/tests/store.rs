use envoy_whatsapp::{Incoming, Store};

fn message(chat: &str, id: &str, from: &str, ts: i64, text: &str) -> Incoming {
    Incoming {
        chat: chat.into(),
        is_group: chat.ends_with("@g.us"),
        group_name: None,
        id: id.into(),
        sender_name: from.into(),
        ts_ms: ts,
        text: text.into(),
        from_me: false,
    }
}

const ANA: &str = "15550001@s.whatsapp.net";
const BEN: &str = "15550002@s.whatsapp.net";
const TEAM: &str = "1203630@g.us";

#[test]
fn messages_are_stored_once_with_chat_sender_and_time() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert!(store.record(&message(ANA, "a1", "Ana", 1_000, "Can you send the form today?")).unwrap());
    assert!(!store.record(&message(ANA, "a1", "Ana", 1_000, "Can you send the form today?")).unwrap());
    assert!(store.record(&message(ANA, "a2", "Ana", 2_000, "[image] the form")).unwrap());
    assert!(!store.record(&message(ANA, "a3", "Ana", 3_000, "   ")).unwrap(), "empty text is not stored");

    let chats = store.chats().unwrap();
    assert_eq!(chats.len(), 1);
    assert_eq!((chats[0].name.as_str(), chats[0].is_group, chats[0].last_ms), ("Ana", false, 2_000));
    let messages = store.messages(ANA, 10).unwrap();
    assert_eq!(
        messages.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
        ["Can you send the form today?", "[image] the form"]
    );
    assert_eq!(store.counts().unwrap(), (1, 2));
}

#[test]
fn a_chat_is_named_after_the_other_person_or_the_group() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let mut mine = message(BEN, "b1", "Me Myself", 1_000, "Hi Ben");
    mine.from_me = true;
    store.record(&mine).unwrap();
    assert_eq!(store.chat(BEN).unwrap().unwrap().name, "+15550002", "the owner's name never names a chat");
    store.record(&message(BEN, "b2", "Ben", 2_000, "Hi")).unwrap();
    assert_eq!(store.chat(BEN).unwrap().unwrap().name, "Ben");

    store.record(&message(TEAM, "t1", "Cy", 3_000, "lunch?")).unwrap();
    assert_eq!(store.chat(TEAM).unwrap().unwrap().name, "Group chat");
    let mut named = message(TEAM, "t2", "Cy", 4_000, "ok");
    named.group_name = Some("Lab team".into());
    store.record(&named).unwrap();
    assert_eq!(store.chat(TEAM).unwrap().unwrap().name, "Lab team");
}

#[test]
fn news_is_what_others_wrote_and_the_owner_has_not_answered() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store.record(&message(ANA, "a1", "Ana", 1_000, "old question")).unwrap();
    store.record(&message(ANA, "a2", "Ana", 5_000, "new question")).unwrap();
    store.record(&message(BEN, "b1", "Ben", 6_000, "are you coming?")).unwrap();
    let mut answer = message(BEN, "b2", "Me", 7_000, "yes");
    answer.from_me = true;
    store.record(&answer).unwrap();
    store.record(&message(TEAM, "t1", "Cy", 8_000, "lunch?")).unwrap();

    let direct = store.news(2_000, false, 10).unwrap();
    assert_eq!(direct.iter().map(|n| n.chat.name.as_str()).collect::<Vec<_>>(), ["Ana"]);
    assert_eq!(direct[0].messages.len(), 2, "earlier messages come along as context");
    let all = store.news(2_000, true, 10).unwrap();
    assert_eq!(all.iter().map(|n| n.chat.jid.as_str()).collect::<Vec<_>>(), [TEAM, ANA]);
    assert!(store.news(9_000, true, 10).unwrap().is_empty());
}

#[test]
fn clearing_and_tidying_remove_messages() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store.set_linked(true).unwrap();
    let day = 86_400_000;
    store.record(&message(ANA, "a1", "Ana", day, "old")).unwrap();
    store.record(&message(BEN, "b1", "Ben", 40 * day, "recent")).unwrap();
    store.tidy(41 * day, 30).unwrap();
    assert_eq!(store.counts().unwrap(), (1, 1));
    assert!(store.linked().unwrap());
    store.clear().unwrap();
    assert_eq!(store.counts().unwrap(), (0, 0));
    assert!(!store.linked().unwrap());
}
