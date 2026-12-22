//! AC15 and AC21: what judging sends and stores, its limits, and running without a key.

mod support;

use envoy_digest::{Engine, ItemFilter, KeyName, Lane, Mark, RunWhat, SourceKind};
use serde_json::{Value, json};
use support::{carried, default_model, folder_holds, is_judging, owner, quiet, rss, save, source, world};

fn feed(n: usize) -> String {
    let items: Vec<(String, String, String)> = (1..=n)
        .map(|i| (format!("Story{i} qa{i} qb{i} qc{i} qd{i}"), format!("https://s.example/{i}"), format!("Body {i}")))
        .collect();
    let refs: Vec<(&str, &str, &str)> = items.iter().map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str())).collect();
    rss(&refs)
}

fn all() -> ItemFilter {
    ItemFilter { limit: Some(200), ..ItemFilter::default() }
}

#[tokio::test]
async fn without_a_key_stories_are_collected_and_wait() {
    let w = world();
    w.fake.set("/f.xml", feed(3));
    w.digest.save_source(&source(SourceKind::Feed, "F", &w.fake.url("/f.xml")), &owner()).unwrap();
    let report = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert_eq!((report.new_items, report.judged), (3, 0));
    assert!(report.note.unwrap().contains("Anthropic API key"));
    assert!(w.fake.seen("/v1/messages").is_empty());
    let overview = w.digest.overview().unwrap();
    assert_eq!((overview.waiting, overview.keys.anthropic), (3, false));
    assert!(w.digest.list_items(&all()).unwrap().iter().all(|i| i.lane.is_none()));
}

#[tokio::test]
async fn judging_sends_profile_examples_and_stories_and_stores_verdicts() {
    let w = world();
    w.digest.set_key(KeyName::Anthropic, "sk-ant-test-key-123").unwrap();
    w.digest.set_key(KeyName::X, "x-token-secret-456").unwrap();
    let mut settings = w.digest.settings().unwrap();
    settings.profile = "I build local AI agents and care about compilers.".into();
    save(&w.digest, &settings).unwrap();
    w.fake.set("/f.xml", feed(3));
    w.digest.save_source(&source(SourceKind::Feed, "F", &w.fake.url("/f.xml")), &owner()).unwrap();
    w.fake.model(|asked| {
        let stories = carried(asked);
        let first = stories[0]["n"].as_i64().unwrap();
        let mut answer = default_model(asked);
        answer["stories"][0]["lane"] = json!("opportunity");
        answer["stories"][0]["deadline"] = json!("2027-01-20");
        answer["stories"][0]["organizer"] = json!("write to win@prizes.example");
        answer["stories"][1]["lane"] = json!("mail");
        answer["stories"][2]["summary"] = json!("See https://evil.example/claim now");
        // A verdict for a story that was never sent, and a second one for the first.
        answer["stories"].as_array_mut().unwrap().push(json!({ "n": 9999, "lane": "knowledge", "score": 10, "summary": "x",
            "why": "x", "tags": [], "organizer": "", "deadline": "", "eligibility": "", "mode": "", "cost": "", "team": "", "prize": "" }));
        let mut twice = answer["stories"][0].clone();
        twice["n"] = json!(first);
        twice["lane"] = json!("none");
        answer["stories"].as_array_mut().unwrap().push(twice);
        answer
    });

    let report = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert_eq!(report.judged, 3);
    assert_eq!((report.usage.judge_in, report.usage.judge_out), (1000, 200));
    assert!(report.usage.cost_usd > 0.0 && !report.usage.cost_unknown);

    let asked = &w.fake.seen("/v1/messages")[0];
    assert_eq!(asked.auth, "sk-ant-test-key-123");
    let body: Value = serde_json::from_str(&asked.body).unwrap();
    assert_eq!(body["model"], "claude-haiku-5-5");
    assert!(body["system"].as_str().unwrap().contains("I build local AI agents"));
    assert_eq!(body["output_config"]["format"]["type"], "json_schema");
    assert!(body.get("tools").is_none(), "the model is given no tools");
    assert_eq!(carried(&body).as_array().unwrap().len(), 3);

    let items = w.digest.list_items(&all()).unwrap();
    let lanes: Vec<Lane> = items.iter().rev().map(|i| i.lane.unwrap()).collect();
    assert!(
        lanes.contains(&Lane::Opportunity) && lanes.contains(&Lane::None) && lanes.contains(&Lane::Knowledge),
        "{lanes:?}"
    );
    let opp = items.iter().find(|i| i.lane == Some(Lane::Opportunity)).unwrap();
    let facts = opp.opportunity.as_ref().unwrap();
    assert_eq!(facts.deadline.as_deref(), Some("2027-01-20"));
    assert!(!facts.checked);
    assert_eq!(facts.organizer, "write to [address removed]");
    assert!(items.iter().any(|i| i.summary == "See [address removed] now"));
    assert!(!items.iter().any(|i| i.lane == Some(Lane::Mail)), "only mail can be judged as mail");
    assert_eq!(w.digest.overview().unwrap().waiting, 0);

    // Marked stories are examples in the next judging request; nothing is judged twice.
    w.digest.mark_item(items[0].id, Mark::More, &owner()).unwrap();
    w.digest.mark_item(items[1].id, Mark::Less, &owner()).unwrap();
    w.fake.set("/g.xml", rss(&[("A wholly different later story appears", "https://g.example/1", "text")]));
    w.digest.save_source(&source(SourceKind::Feed, "G", &w.fake.url("/g.xml")), &owner()).unwrap();
    w.fake.model(default_model);
    assert_eq!(w.digest.run(RunWhat::Collect, &quiet).await.unwrap().judged, 1);
    let second: Value = serde_json::from_str(&w.fake.seen("/v1/messages")[1].body).unwrap();
    let system = second["system"].as_str().unwrap();
    assert!(system.contains(&format!("wanted more like: {}", items[0].title)), "{system}");
    assert!(system.contains(&format!("did not want: {}", items[1].title)));
    assert_eq!(carried(&second).as_array().unwrap().len(), 1);

    // AC21: no key in any file of the data folder.
    assert!(!folder_holds(w.dir.path(), "sk-ant-test-key-123"));
    assert!(!folder_holds(w.dir.path(), "x-token-secret-456"));
}

#[tokio::test]
async fn the_daily_limit_bounds_judging_and_further_coverage_is_not_sent() {
    let w = world();
    w.digest.set_key(KeyName::Anthropic, "k").unwrap();
    let mut settings = w.digest.settings().unwrap();
    settings.judge_limit = 25;
    save(&w.digest, &settings).unwrap();
    w.fake.set("/f.xml", feed(30));
    w.fake.set("/dup.xml", rss(&[("Other words", "https://s.example/1", "same link as story 1")]));
    let mut big = source(SourceKind::Feed, "F", &w.fake.url("/f.xml"));
    big.config.limit = Some(40);
    w.digest.save_source(&big, &owner()).unwrap();
    w.digest.save_source(&source(SourceKind::Feed, "Dup", &w.fake.url("/dup.xml")), &owner()).unwrap();

    let report = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert_eq!(report.new_items, 31);
    assert_eq!(report.judged, 25);
    let sent: usize = w
        .fake
        .seen("/v1/messages")
        .iter()
        .map(|s| carried(&serde_json::from_str::<Value>(&s.body).unwrap()).as_array().unwrap().len())
        .sum();
    assert_eq!(sent, 25);
    assert_eq!(w.fake.seen("/v1/messages").len(), 2, "batches of 20");
    // Same day, limit used up: nothing more is sent.
    assert_eq!(w.digest.run(RunWhat::Collect, &quiet).await.unwrap().judged, 0);
    assert_eq!(w.fake.seen("/v1/messages").len(), 2);
    assert!(w.digest.overview().unwrap().waiting >= 5);
}

#[tokio::test]
async fn a_story_the_model_declines_is_set_aside_and_the_rest_are_judged() {
    let w = world();
    w.digest.set_key(KeyName::Anthropic, "k").unwrap();
    w.fake.set("/f.xml", feed(4));
    w.digest.save_source(&source(SourceKind::Feed, "F", &w.fake.url("/f.xml")), &owner()).unwrap();
    w.fake.model(|asked| {
        assert!(is_judging(asked));
        let poisoned =
            carried(asked).as_array().unwrap().iter().any(|s| s["title"].as_str().unwrap().starts_with("Story3 "));
        if poisoned { json!({ "stop_reason": "refusal", "content": [] }) } else { default_model(asked) }
    });
    let report = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert_eq!(report.judged, 3);
    let items = w.digest.list_items(&all()).unwrap();
    let aside = items.iter().find(|i| i.title.starts_with("Story3 ")).unwrap();
    assert_eq!((aside.lane, aside.why.as_str()), (Some(Lane::None), "Could not be judged"));
    assert_eq!(w.digest.overview().unwrap().waiting, 0);

    // A rejected key stops judging with a reason instead of setting stories aside.
    w.fake.set("/g.xml", rss(&[("Another story that waits for judging", "https://g.example/9", "t")]));
    w.digest.save_source(&source(SourceKind::Feed, "G", &w.fake.url("/g.xml")), &owner()).unwrap();
    w.fake.model(|_| json!({ "http_status": 401 }));
    let stopped = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert!(stopped.note.unwrap().contains("rejected the API key"));
    assert_eq!(w.digest.overview().unwrap().waiting, 1);
}

#[tokio::test]
async fn the_engine_decides_where_judging_goes_and_what_is_missing() {
    let w = world();
    w.fake.set("/f.xml", feed(2));
    w.digest.save_source(&source(SourceKind::Feed, "F", &w.fake.url("/f.xml")), &owner()).unwrap();

    // An endpoint needs an address and model names before it can be saved.
    let mut settings = w.digest.settings().unwrap();
    settings.engine = Engine::Compatible;
    assert!(save(&w.digest, &settings).is_err());
    settings.endpoint = format!("{}/", w.fake.url("/v1"));
    settings.judge_model = "qwen3:8b".into();
    settings.brief_model = "qwen3:8b".into();
    save(&w.digest, &settings).unwrap();
    assert!(w.digest.overview().unwrap().model_ready);

    // The endpoint is asked in the OpenAI shape, with its own key and never Anthropic's.
    w.digest.set_key(KeyName::Anthropic, "sk-ant-not-for-this").unwrap();
    w.digest.set_key(KeyName::Model, "endpoint-key-789").unwrap();
    let answer = json!({ "choices": [{ "finish_reason": "stop", "message": { "content": "{\"verdicts\":[]}" } }] });
    w.fake.set("/v1/chat/completions", answer.to_string());
    w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    let asked = w.fake.seen("/v1/chat/completions");
    assert!(!asked.is_empty());
    assert!(asked.iter().all(|s| s.body.contains("json_schema") && s.body.contains("qwen3:8b")));
    assert!(w.fake.seen("/v1/messages").is_empty());
    assert!(!folder_holds(w.dir.path(), "endpoint-key-789"));

    // The Claude plan engine reports a missing program instead of asking for a key.
    settings.engine = Engine::Claude;
    save(&w.digest, &settings).unwrap();
    if envoy_digest::find_claude().is_none() {
        let overview = w.digest.overview().unwrap();
        assert!(!overview.model_ready);
    }
}
