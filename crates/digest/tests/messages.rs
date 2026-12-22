//! AC23 to AC25: WhatsApp chats reach the model only when switched on, one row per conversation,
//! and what counts as important follows the verdict unless the owner says otherwise.

mod support;

use envoy_digest::{ItemFilter, KeyName, RunWhat, Source, SourceKind};
use envoy_whatsapp::Incoming;
use serde_json::{Value, json};
use support::{carried, default_model, is_judging, owner, quiet, world};

const ANA: &str = "15550001@s.whatsapp.net";
const BEN: &str = "15550002@s.whatsapp.net";
const CY: &str = "15550003@s.whatsapp.net";
const DEE: &str = "15550004@s.whatsapp.net";
const TEAM: &str = "1203630@g.us";

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn said(chat: &str, id: &str, who: &str, ago_ms: i64, text: &str) -> Incoming {
    Incoming {
        chat: chat.into(),
        is_group: chat.ends_with("@g.us"),
        group_name: chat.ends_with("@g.us").then(|| "Lab team".into()),
        id: id.into(),
        sender_name: who.into(),
        ts_ms: now() - ago_ms,
        text: text.into(),
        from_me: who == "Me",
    }
}

/// Chats that mention "today" need the owner; everything else in a chat is small talk.
fn model(asked: &Value) -> Value {
    if !is_judging(asked) {
        return default_model(asked);
    }
    let stories: Vec<Value> = carried(asked)
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let needs = s["text"].as_str().unwrap_or_default().contains("today");
            json!({ "n": s["n"], "lane": if needs { "mail" } else { "none" }, "score": if needs { 9 } else { 2 },
                    "summary": "What the chat is about.", "why": if needs { "Asks for something today." } else { "Small talk." },
                    "tags": [], "organizer": "", "deadline": "", "eligibility": "", "mode": "", "cost": "", "team": "", "prize": "" })
        })
        .collect();
    json!({ "stories": stories })
}

fn inbox(w: &support::World, important_only: bool) -> Vec<envoy_digest::Item> {
    w.digest.list_items(&ItemFilter { private_only: true, important_only, ..Default::default() }).unwrap()
}

fn names(items: &[envoy_digest::Item]) -> Vec<&str> {
    let mut names: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
    names.sort_unstable();
    names
}

fn chat_source(w: &support::World) -> Option<Source> {
    w.digest.sync_accounts().unwrap();
    w.digest.list_sources().unwrap().into_iter().find(|s| s.kind == SourceKind::WhatsApp)
}

#[tokio::test]
async fn chats_are_judged_only_when_switched_on_and_importance_follows_the_owner() {
    let w = world();
    w.fake.model(model);
    w.digest.set_key(KeyName::Anthropic, "k").unwrap();
    w.fake.set("/trap", "<html><body>This page arrived in a chat and must never be fetched by Envoy.</body></html>");

    // Not linked: there is no source to switch on.
    assert!(chat_source(&w).is_none());

    w.whatsapp.set_linked(true).unwrap();
    let trap = w.fake.url("/trap");
    for message in [
        said(ANA, "a1", "Ana", 60_000, &format!("Can you send the signed form today? It is at {trap}")),
        said(BEN, "b1", "Ben", 50_000, "haha nice one"),
        said(CY, "c1", "Cy", 40_000, "are you coming today?"),
        said(CY, "c2", "Me", 30_000, "yes, see you there"),
        said(TEAM, "t1", "Eli", 20_000, "who wants lunch today?"),
    ] {
        w.whatsapp.record(&message).unwrap();
    }
    let source = chat_source(&w).expect("a linked account has a source");
    assert!(!source.enabled, "off until the owner switches it on");
    assert!(w.digest.delete_source(source.id, &owner()).is_err());

    let bodies = |w: &support::World| w.fake.seen("/v1/messages").iter().map(|s| s.body.clone()).collect::<Vec<_>>();
    w.digest.run(RunWhat::Brief, &quiet).await.unwrap();
    assert!(bodies(&w).iter().all(|b| !b.contains("signed form") && !b.contains("lunch")), "no chat text while off");
    assert!(inbox(&w, false).is_empty());

    // Switched on: direct chats the owner has not answered, each as one row.
    let mut on = source.clone();
    on.enabled = true;
    w.digest.save_source(&on, &owner()).unwrap();
    let before = bodies(&w).len();
    let report = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert!(report.errors.is_empty(), "{report:?}");
    assert_eq!(report.new_items, 2);
    let asked: Vec<Value> = bodies(&w)[before..].iter().map(|b| serde_json::from_str(b).unwrap()).collect();
    assert_eq!(asked.len(), 1);
    let stories = carried(&asked[0]);
    assert_eq!(stories.as_array().unwrap().len(), 2);
    assert!(stories.as_array().unwrap().iter().all(|s| s["from"] == "their WhatsApp chats"));

    assert_eq!(names(&inbox(&w, false)), ["Ana", "Ben"]);
    let important = inbox(&w, true);
    assert_eq!(names(&important), ["Ana"]);
    assert_eq!(important[0].chat.as_deref(), Some(ANA));
    assert_eq!(important[0].why, "Asks for something today.");
    assert_eq!(important[0].url, None);
    assert_eq!(report.important.iter().map(|n| n.from.as_str()).collect::<Vec<_>>(), ["Ana"]);
    let again = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert!(again.important.is_empty() && again.new_items == 0, "{again:?}");

    // A later message replaces the chat's row instead of adding one.
    w.whatsapp.record(&said(BEN, "b2", "Ben", 5_000, "also, the room changed for today")).unwrap();
    let report = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert_eq!(names(&inbox(&w, false)), ["Ana", "Ben"]);
    assert_eq!(names(&inbox(&w, true)), ["Ana", "Ben"]);
    assert_eq!(report.important.iter().map(|n| n.from.as_str()).collect::<Vec<_>>(), ["Ben"]);

    // The owner overrules both ways, and the next judging request is told.
    let id = |name: &str| inbox(&w, false).iter().find(|i| i.title == name).unwrap().id;
    w.digest.set_important(id("Ana"), Some(false), &owner()).unwrap();
    assert_eq!(names(&inbox(&w, true)), ["Ben"]);
    w.whatsapp.record(&said(DEE, "d1", "Dee", 4_000, "happy birthday!")).unwrap();
    let before = bodies(&w).len();
    w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert_eq!(names(&inbox(&w, true)), ["Ben"]);
    w.digest.set_important(id("Dee"), Some(true), &owner()).unwrap();
    assert_eq!(names(&inbox(&w, true)), ["Ben", "Dee"]);
    let system =
        serde_json::from_str::<Value>(&bodies(&w)[before]).unwrap()["system"].as_str().unwrap_or_default().to_string();
    assert!(system.contains("- not important to them: \"Ana\" from Ana"), "{system}");
    // The owner's word stays when the chat goes on.
    w.whatsapp.record(&said(ANA, "a2", "Ana", 3_000, "today please!")).unwrap();
    w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    let ana = inbox(&w, false).into_iter().find(|i| i.title == "Ana").unwrap();
    assert_eq!((ana.important, ana.important_set, ana.score), (false, Some(false), Some(9)));
    w.digest.set_important(ana.id, None, &owner()).unwrap();
    assert_eq!(names(&inbox(&w, true)), ["Ana", "Ben", "Dee"]);

    // Groups only when asked for, and leaving them out again removes what was collected.
    let mut groups = on.clone();
    groups.config.groups = true;
    w.digest.save_source(&groups, &owner()).unwrap();
    w.whatsapp.record(&said(TEAM, "t2", "Eli", 2_000, "nobody?")).unwrap();
    w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert!(names(&inbox(&w, false)).contains(&"Lab team"));
    w.digest.save_source(&on, &owner()).unwrap();
    assert!(inbox(&w, false).is_empty());

    // A brief may name a chat, without a link; the address inside a message was never opened.
    w.digest.run(RunWhat::Brief, &quiet).await.unwrap();
    let brief = w.digest.overview().unwrap().brief.unwrap();
    let entry = brief.mail.iter().find(|e| e.title.contains("Ana")).expect("the chat is in the brief");
    assert_eq!(entry.url, None);
    assert!(w.fake.seen("/trap").is_empty());

    // Unlinked: the source and everything collected from it are gone.
    w.whatsapp.clear().unwrap();
    assert!(chat_source(&w).is_none());
    assert!(inbox(&w, false).is_empty());
}
