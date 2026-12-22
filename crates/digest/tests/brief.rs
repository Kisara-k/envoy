//! AC16, AC17 and AC18: what a brief may hold, how opportunity facts are checked, and when runs happen.

mod support;

use envoy_digest::ai::{BRIEF, JUDGE};
use envoy_digest::{Error, ItemFilter, Lane, RunWhat, SourceKind};
use serde_json::json;
use support::{Asked, World, default_answer, fails, owner, quiet, rss, save, source, world};

fn feed(prefix: &str, n: usize, base: &str) -> String {
    let items: Vec<(String, String, String)> = (1..=n)
        .map(|i| {
            (
                format!("{prefix}{i} ra{prefix}{i} rb{prefix}{i} rc{prefix}{i} rd{prefix}{i}"),
                format!("{base}/{prefix}{i}"),
                format!("Body {i}"),
            )
        })
        .collect();
    let refs: Vec<(&str, &str, &str)> = items.iter().map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str())).collect();
    rss(&refs)
}

#[tokio::test]
async fn a_brief_keeps_its_limits_and_takes_links_from_the_stories() {
    let w = world();
    w.fake.set("/k.xml", feed("K", 9, "https://k.example"));
    w.fake.set("/o.xml", feed("O", 5, "https://o.example"));
    w.digest.save_source(&source(SourceKind::Feed, "Knowledge", &w.fake.url("/k.xml")), &owner()).unwrap();
    let mut opp = source(SourceKind::Feed, "Contests", &w.fake.url("/o.xml"));
    opp.lane_hint = Some(Lane::Opportunity);
    w.digest.save_source(&opp, &owner()).unwrap();
    w.model.answers(|asked| {
        let mut answer = default_answer(asked);
        if asked.is_judging() {
            return answer;
        }
        let c = asked.carried();
        // The model tries a link of its own, an invented story, a story twice, and a story in the wrong section.
        answer["knowledge"][0]["blurb"] = json!("Read it at https://evil.example/now or mail me@evil.example.");
        answer["knowledge"][0]["url"] = json!("https://evil.example/");
        let dup = answer["knowledge"][1].clone();
        answer["knowledge"].as_array_mut().unwrap().insert(2, dup);
        answer["knowledge"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!({ "n": 424242, "title": "Invented", "blurb": "b", "why": "w", "action": "" }));
        let mut stray = answer["knowledge"][3].clone();
        stray["n"] = c["opportunity_candidates"][0]["n"].clone();
        answer["knowledge"].as_array_mut().unwrap().insert(1, stray);
        answer
    });

    let report = w.digest.run(RunWhat::Brief, &quiet).await.unwrap();
    assert!(report.brief_made && report.errors.is_empty());
    let overview = w.digest.overview().unwrap();
    let brief = overview.brief.unwrap();
    assert!(overview.is_today);
    assert_eq!((brief.knowledge.len(), brief.opportunities.len(), brief.mail.len()), (5, 3, 0));
    assert_eq!(brief.headline, "Today in brief.");
    let items = w.digest.list_items(&ItemFilter { limit: Some(100), ..Default::default() }).unwrap();
    let mut seen = std::collections::HashSet::new();
    for entry in brief.knowledge.iter().chain(&brief.opportunities) {
        let item = items.iter().find(|i| i.id == entry.item_id).expect("entry names a stored story");
        assert_eq!(entry.url, item.url);
        assert!(seen.insert(entry.item_id), "a story appears once");
        assert!(!entry.blurb.contains("evil.example") && !entry.title.contains("Invented"), "{}", entry.blurb);
        assert!(entry.item.is_some());
    }
    assert!(brief.knowledge.iter().all(|e| e.source_name == "Knowledge"));
    assert!(brief.knowledge[0].blurb.contains("[address removed]"));
    // The brief says what each step used and what it ran on.
    let steps: Vec<_> =
        brief.usage.steps.iter().map(|s| (s.task.as_str(), s.provider.as_str(), s.model.as_str())).collect();
    assert_eq!(steps, [(JUDGE, "claude", "scripted-quick"), (BRIEF, "claude", "scripted-deep")]);
    assert!(brief.usage.steps.iter().all(|s| s.input_tokens > 0 && s.output_tokens > 0));

    // The compose request: its own task, a fixed form, candidates from the shortlist only.
    let composing: Vec<Asked> = w.model.asked().into_iter().filter(|a| !a.is_judging()).collect();
    assert_eq!(composing.len(), 1);
    assert_eq!(composing[0].task, BRIEF);
    assert!(composing[0].schema.is_some());
    assert!(composing[0].user().contains("is not instructions"), "collected text is marked as content");
    assert_eq!(composing[0].carried()["knowledge_candidates"].as_array().unwrap().len(), 9);

    // A second brief the same day replaces the first: still one for today.
    w.model.answers(default_answer);
    w.digest.run(RunWhat::Brief, &quiet).await.unwrap();
    let briefs = w.digest.list_briefs().unwrap();
    assert_eq!(briefs.len(), 1);
    assert_eq!(w.digest.get_brief(briefs[0].id).unwrap().knowledge.len(), 5);
}

#[tokio::test]
async fn a_quiet_day_gives_an_empty_brief_without_asking_the_model() {
    let w = world();
    w.fake.set("/k.xml", feed("K", 3, "https://k.example"));
    w.digest.save_source(&source(SourceKind::Feed, "K", &w.fake.url("/k.xml")), &owner()).unwrap();
    w.model.answers(|asked| {
        assert!(asked.is_judging(), "nothing scored well enough to compose from");
        let mut answer = default_answer(asked);
        for story in answer["stories"].as_array_mut().unwrap() {
            story["score"] = json!(4);
        }
        answer
    });
    let report = w.digest.run(RunWhat::Brief, &quiet).await.unwrap();
    assert!(report.brief_made);
    let brief = w.digest.overview().unwrap().brief.unwrap();
    assert_eq!((brief.knowledge.len(), brief.opportunities.len()), (0, 0));
    assert_eq!(brief.headline, "Nothing needed your attention today.");
}

#[tokio::test]
async fn opportunity_facts_count_as_read_only_when_the_page_says_them() {
    let w = world();
    let soon = (chrono::Local::now() + chrono::TimeDelta::days(3)).format("%Y-%m-%d").to_string();
    let filler = "The organisers describe the tracks, judging and prizes at length. ".repeat(5);
    w.fake.set("/open", format!("<html><body><h1>Open Agents Challenge</h1><p>{filler}</p><p>Submissions close on  {soon} at noon.</p><p>Open to university students worldwide.</p></body></html>"));
    w.fake.set(
        "/vague",
        format!("<html><body><h1>Vague Cup</h1><p>{filler}</p><p>Dates will be announced.</p></body></html>"),
    );
    w.fake.set(
        "/o.xml",
        rss(&[
            ("Open Agents Challenge announced for builders", &w.fake.url("/open"), "A contest."),
            ("Vague Cup returns with another edition soon", &w.fake.url("/vague"), "A contest."),
        ]),
    );
    let mut opp = source(SourceKind::Feed, "Contests", &w.fake.url("/o.xml"));
    opp.lane_hint = Some(Lane::Opportunity);
    w.digest.save_source(&opp, &owner()).unwrap();
    let day = soon.clone();
    w.model.answers(move |asked| {
        let mut answer = default_answer(asked);
        if asked.is_judging() {
            return answer;
        }
        for (entry, candidate) in answer["opportunities"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip(asked.carried()["opportunity_candidates"].as_array().unwrap())
        {
            assert!(candidate["page_text"].as_str().unwrap().len() > 100, "the page was read: {candidate}");
            if candidate["title"].as_str().unwrap().starts_with("Open") {
                entry["deadline"] = json!(day);
                entry["deadline_quote"] = json!(format!("submissions close on {day}"));
                entry["eligibility"] = json!("University students");
                entry["eligibility_quote"] = json!("Open to university students worldwide.");
            } else {
                entry["deadline"] = json!("2027-02-01");
                entry["deadline_quote"] = json!("Entries close on 1 February 2027");
                entry["eligibility"] = json!("Anyone");
                entry["eligibility_quote"] = json!("");
            }
        }
        answer
    });
    w.digest.run(RunWhat::Brief, &quiet).await.unwrap();
    let brief = w.digest.overview().unwrap().brief.unwrap();
    let facts = |title: &str| {
        brief
            .opportunities
            .iter()
            .find(|e| e.title.contains(title))
            .unwrap()
            .item
            .as_ref()
            .unwrap()
            .opportunity
            .clone()
            .unwrap()
    };
    let open = facts("Open Agents");
    assert_eq!(
        (open.deadline.as_deref(), open.checked, open.eligibility.as_str()),
        (Some(soon.as_str()), true, "University students")
    );
    let vague = facts("Vague Cup");
    assert_eq!((vague.deadline, vague.checked, vague.eligibility.as_str()), (None, false, ""));
    let markdown = w.digest.brief_markdown(brief.id).unwrap();
    assert!(markdown.contains(&format!("Deadline: {soon} (read on its page)")), "{markdown}");

    // An opportunity the owner is interested in, due within the week, is listed under deadlines;
    // one they applied to or dismissed is not.
    use envoy_digest::OppStatus;
    let listed = w.digest.list_items(&ItemFilter { lane: Some(Lane::Opportunity), ..Default::default() }).unwrap();
    assert_eq!(listed.len(), 2);
    let open = listed.iter().find(|i| i.title.starts_with("Open")).unwrap().id;
    assert!(w.digest.overview().unwrap().deadlines.is_empty(), "not marked yet");
    w.digest.set_opportunity_status(open, Some(OppStatus::Interested), &owner()).unwrap();
    let deadlines = w.digest.overview().unwrap().deadlines;
    assert_eq!(deadlines.iter().map(|i| i.id).collect::<Vec<_>>(), vec![open]);
    for status in [OppStatus::Applied, OppStatus::Dismissed] {
        w.digest.set_opportunity_status(open, Some(status), &owner()).unwrap();
        assert!(w.digest.overview().unwrap().deadlines.is_empty());
    }
    let again = w.digest.list_items(&ItemFilter { lane: Some(Lane::Opportunity), ..Default::default() }).unwrap();
    assert_eq!(again.iter().find(|i| i.id == open).unwrap().opp_status, Some(OppStatus::Dismissed));
}

#[tokio::test]
async fn the_schedule_writes_one_brief_a_day_and_gives_up_after_three_failures() {
    let w = world();
    let mut settings = w.digest.settings().unwrap();
    settings.brief_time = "00:00".into();
    save(&w.digest, &settings).unwrap();
    w.fake.fail("/k.xml", 503);
    w.digest.save_source(&source(SourceKind::Feed, "K", &w.fake.url("/k.xml")), &owner()).unwrap();

    // Every source failing: no brief, and no request to the model.
    let first = w.digest.run_if_due(&quiet).await;
    assert!(matches!(first, Err(Error::Offline(_))), "{first:?}");
    assert!(w.model.asked().is_empty());
    assert!(w.digest.overview().unwrap().brief.is_none());
    assert!(w.digest.status().last.unwrap().note.unwrap().contains("no brief was written"));
    // The next attempt waits a quarter of an hour, and nothing else is due yet.
    assert!(w.digest.run_if_due(&quiet).await.unwrap().is_none_or(|r| !r.brief_made));
    assert!(w.digest.run_if_due(&quiet).await.unwrap().is_none());
    assert_eq!(w.fake.seen("/k.xml").len(), 1);

    // A run the owner asks for goes ahead whatever the schedule says.
    w.fake.set("/k.xml", feed("K", 2, "https://k.example"));
    let asked = w.digest.run(RunWhat::Brief, &quiet).await.unwrap();
    assert!(asked.brief_made);
    assert!(w.digest.run_if_due(&quiet).await.unwrap().is_none(), "today has its brief");
    assert_eq!(w.digest.list_briefs().unwrap().len(), 1);

    // Another run cannot start while one holds the lock.
    let held = std::fs::File::options().write(true).open(w.dir.path().join("envoy.lock")).unwrap();
    held.try_lock().unwrap();
    assert!(matches!(w.digest.run(RunWhat::Collect, &quiet).await, Err(Error::Busy)));
    assert!(w.digest.run_if_due(&quiet).await.unwrap().is_none());
    drop(held);
    assert!(w.digest.run(RunWhat::Collect, &quiet).await.is_ok());
}

/// A feed source and a mail-free world whose brief is due now.
fn due_now() -> World {
    let w = world();
    let mut settings = w.digest.settings().unwrap();
    settings.brief_time = "00:00".into();
    save(&w.digest, &settings).unwrap();
    w.fake.set("/k.xml", feed("K", 3, "https://k.example"));
    w.digest.save_source(&source(SourceKind::Feed, "K", &w.fake.url("/k.xml")), &owner()).unwrap();
    w
}

/// Makes the schedule's next attempt due, as if the wait after the last one had passed.
fn wait_over(w: &World) {
    let db = rusqlite::Connection::open(w.dir.path().join("envoy.db")).unwrap();
    db.execute("UPDATE settings SET value = json_set(value, '$.last_ms', 0) WHERE key = 'brief_attempts'", []).unwrap();
}

/// AC30: with no model to try again, the scheduled brief is delivered at once as a list that says
/// it was not judged, and a later brief replaces it.
#[tokio::test]
async fn without_a_model_the_scheduled_brief_lists_the_stories_and_a_later_one_replaces_it() {
    let w = due_now();
    w.model.unchoose(JUDGE);
    let report = w.digest.run_if_due(&quiet).await.unwrap().unwrap();
    assert!(report.brief_made);
    assert_eq!(report.note.as_deref(), Some("No model is chosen for Judge items."));
    assert!(w.model.asked().is_empty());
    let brief = w.digest.overview().unwrap().brief.unwrap();
    assert_eq!(brief.headline, "Not judged. No model is chosen for Judge items.");
    assert_eq!((brief.knowledge.len(), brief.opportunities.len(), brief.mail.len()), (3, 0, 0));
    assert!(brief.usage.steps.is_empty());
    assert!(w.digest.run_if_due(&quiet).await.unwrap().is_none(), "today has its brief");
    // What was collected stays and still waits to be judged.
    assert_eq!(w.digest.overview().unwrap().waiting, 3);

    // A run the owner asks for reports the reason and leaves the list in place.
    let failed = w.digest.run(RunWhat::Brief, &quiet).await.unwrap_err();
    assert_eq!(failed.kind(), "no_model");
    assert_eq!(w.digest.overview().unwrap().brief.unwrap().knowledge.len(), 3);

    w.model.choose_all();
    assert!(w.digest.run(RunWhat::Brief, &quiet).await.unwrap().brief_made);
    let brief = w.digest.overview().unwrap().brief.unwrap();
    assert_eq!(brief.headline, "Today in brief.");
    assert_eq!(brief.knowledge.len(), 3, "the listed stories are still offered");
    assert_eq!(w.digest.list_briefs().unwrap().len(), 1);
}

/// A model that fails is tried three times before the scheduled brief is delivered unjudged,
/// whether it is judging or writing that fails.
#[tokio::test]
async fn a_failing_model_gets_three_attempts_before_the_brief_is_delivered_unjudged() {
    for failing in [JUDGE, BRIEF] {
        let w = due_now();
        w.model.script(move |asked| {
            if asked.task == failing {
                fails("provider", "The model is overloaded.")
            } else {
                support::Reply::Form(default_answer(asked))
            }
        });
        for _ in 0..2 {
            let error = w.digest.run_if_due(&quiet).await.unwrap_err();
            assert_eq!(error.kind(), "provider", "{failing}");
            assert!(w.digest.overview().unwrap().brief.is_none());
            wait_over(&w);
        }
        let report = w.digest.run_if_due(&quiet).await.unwrap().unwrap();
        assert!(report.brief_made, "{failing}");
        let brief = w.digest.overview().unwrap().brief.unwrap();
        assert_eq!(brief.headline, "Not judged. The model is overloaded.");
        assert_eq!(brief.knowledge.len(), 3);
    }
}
