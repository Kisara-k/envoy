//! AC13 and AC14: collectors against stand-in servers, storing once, merging and failing apart.

mod support;

use envoy_digest::{ItemFilter, KeyName, RunWhat, SourceKind};
use serde_json::json;
use support::{owner, quiet, rss, save, source, world};

fn all() -> ItemFilter {
    ItemFilter { limit: Some(200), ..ItemFilter::default() }
}

#[tokio::test]
async fn every_kind_of_source_is_collected_once() {
    let w = world();
    w.fake.set(
        "/feed.xml",
        rss(&[(
            "Compilers got faster",
            "https://blog.example/compilers?utm_source=rss",
            "<p>A <b>long</b> look at build times.</p>",
        )]),
    );
    w.fake.set(
        "/atom.xml",
        format!(
            r#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom"><title>A</title><id>urn:a</id><updated>{now}</updated>
               <entry><id>urn:a:1</id><title>Release 2.0 of the toolkit</title><link rel="alternate" href="https://tool.example/r/2"/>
               <updated>{now}</updated><author><name>Ada</name></author><content type="html">&lt;p&gt;Notes for 2.0&lt;/p&gt;</content></entry></feed>"#,
            now = chrono::Utc::now().to_rfc3339()
        ),
    );
    w.fake.set(
        "/api/v1/search",
        json!({ "hits": [
            { "objectID": "101", "title": "A database written in a weekend", "url": "https://db.example/post", "points": 420,
              "num_comments": 96, "author": "pg", "created_at_i": chrono::Utc::now().timestamp() },
            { "objectID": "102", "title": "Barely noticed", "url": "https://x.example/", "points": 12, "num_comments": 1,
              "author": "a", "created_at_i": chrono::Utc::now().timestamp() },
            { "objectID": "103", "title": "Ask HN: how do you take notes", "url": null, "points": 300, "num_comments": 50,
              "author": "b", "story_text": "I am <i>curious</i>.", "created_at_i": chrono::Utc::now().timestamp() } ] })
        .to_string(),
    );
    w.fake.set(
        "/api/hackathons",
        json!({ "hackathons": [{ "id": 7, "title": "NeuroAI Hackathon", "url": "https://neuro.devpost.example/",
            "displayed_location": { "location": "Online" }, "open_state": "open", "time_left_to_submission": "13 days left",
            "submission_period_dates": "Dec 13 - 27, 2026", "themes": [{ "name": "Machine Learning/AI" }],
            "prize_amount": "$<span data-currency-value>50,000</span>", "organization_name": "Neuro Lab" }] })
        .to_string(),
    );
    w.fake.set("/api/v1/access_token", json!({ "access_token": "reddit-token" }).to_string());
    w.fake.set(
        "/r/rust/top",
        json!({ "data": { "children": [
            { "data": { "id": "abc", "title": "Borrow checker explained with drawings", "permalink": "/r/rust/comments/abc/x/",
                        "url": "https://draw.example/borrow", "selftext": "", "score": 900, "num_comments": 80, "author": "ferris",
                        "created_utc": 1_800_000_000.0, "is_self": false, "stickied": false } },
            { "data": { "id": "low", "title": "Low", "permalink": "/r/rust/comments/low/x/", "url": "", "selftext": "hi",
                        "score": 3, "num_comments": 0, "author": "n", "created_utc": 1_800_000_000.0, "is_self": true, "stickied": false } } ] } })
        .to_string(),
    );
    w.fake.set(
        "/2/lists/55/tweets",
        json!({ "data": [{ "id": "9001", "text": "We shipped the new tokenizer today.\nDetails soon.", "author_id": "u1",
                          "created_at": "2026-12-15T06:00:00.000Z", "public_metrics": { "like_count": 12 } }],
                "includes": { "users": [{ "id": "u1", "username": "labs", "name": "Labs" }] }, "meta": { "result_count": 1 } })
        .to_string(),
    );
    w.fake.set("/page", "<html><body><h1>Events</h1><p>Spring contest registration is closed.</p></body></html>");
    w.digest.set_key(KeyName::Reddit, "rid:rsecret").unwrap();
    w.digest.set_key(KeyName::X, "x-bearer-token").unwrap();

    for s in [
        source(SourceKind::Feed, "Blog", &w.fake.url("/feed.xml")),
        source(SourceKind::Feed, "Toolkit", &w.fake.url("/atom.xml")),
        source(SourceKind::HackerNews, "HN", ""),
        source(SourceKind::Devpost, "Devpost", ""),
        source(SourceKind::Reddit, "", "r/rust"),
        source(SourceKind::X, "Labs list", "list:55"),
        source(SourceKind::Page, "Events page", &w.fake.url("/page")),
    ] {
        w.digest.save_source(&s, &owner()).unwrap();
    }

    let report = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(
        report.new_items, 7,
        "one per feed, two from HN, one each from Devpost, Reddit and X; the page is a baseline"
    );
    assert_eq!(report.usage.x_posts, 1);

    let items = w.digest.list_items(&all()).unwrap();
    let by = |title: &str| items.iter().find(|i| i.title.contains(title)).unwrap_or_else(|| panic!("no item {title}"));
    let blog = by("Compilers");
    assert_eq!(blog.url.as_deref(), Some("https://blog.example/compilers?utm_source=rss"));
    assert_eq!(blog.excerpt, "A long look at build times.");
    assert!(blog.published_ms.is_some());
    assert_eq!(by("Release 2.0").author, "Ada");
    assert_eq!(by("Release 2.0").excerpt, "Notes for 2.0");
    let hn = by("database written");
    assert_eq!(hn.signals, "420 points, 96 comments");
    assert_eq!(hn.discussion.as_deref(), Some("https://news.ycombinator.com/item?id=101"));
    assert_eq!(by("Ask HN").url.as_deref(), Some("https://news.ycombinator.com/item?id=103"));
    assert!(!items.iter().any(|i| i.title == "Barely noticed" || i.title == "Low"));
    let hack = by("NeuroAI");
    assert!(hack.excerpt.contains("Dec 13 - 27, 2026") && hack.excerpt.contains("$50,000"), "{}", hack.excerpt);
    assert_eq!(hack.opportunity.as_ref().unwrap().organizer, "Neuro Lab");
    let reddit = by("Borrow checker");
    assert_eq!(reddit.source_name, "r/rust");
    assert_eq!(reddit.url.as_deref(), Some("https://draw.example/borrow"));
    assert_eq!(reddit.discussion.as_deref(), Some("https://www.reddit.com/r/rust/comments/abc/x/"));
    let post = by("We shipped");
    assert_eq!(post.url.as_deref(), Some("https://x.com/labs/status/9001"));
    assert_eq!(post.author, "@labs");

    // The keys went out as credentials, in the right places.
    assert_eq!(w.fake.seen("/r/rust/top")[0].auth, "Bearer reddit-token");
    assert_eq!(w.fake.seen("/2/lists/55/tweets")[0].auth, "Bearer x-bearer-token");

    // Collecting again adds nothing.
    let again = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert_eq!(again.new_items, 0);
    assert_eq!(w.digest.list_items(&all()).unwrap().len(), 7);

    // A changed page yields one item holding the added text.
    w.fake.set(
        "/page",
        "<html><body><h1>Events</h1><p>Spring contest registration is closed.</p>
         <p>Autumn hackathon: registration opens 3 January, teams of up to four.</p></body></html>",
    );
    let changed = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert_eq!(changed.new_items, 1);
    let items = w.digest.list_items(&all()).unwrap();
    let page = items.iter().find(|i| i.source_name == "Events page").unwrap();
    assert_eq!(page.excerpt, "Autumn hackathon: registration opens 3 January, teams of up to four.");
    assert_eq!(w.digest.run(RunWhat::Collect, &quiet).await.unwrap().new_items, 0);
}

#[tokio::test]
async fn the_same_story_from_two_sources_is_one_story() {
    let w = world();
    w.fake.set(
        "/a.xml",
        rss(&[
            (
                "Lab releases model seven with a larger context window",
                "https://lab.example/seven?utm_campaign=x",
                "text",
            ),
            ("Unrelated note about gardening tools this spring", "https://a.example/garden", "text"),
        ]),
    );
    w.fake.set(
        "/b.xml",
        rss(&[
            ("Model seven is out", "https://www.lab.example/seven/", "same link, other words"),
            (
                "Lab releases model seven with larger context window today",
                "https://news.example/seven",
                "other link, same title",
            ),
        ]),
    );
    w.digest.save_source(&source(SourceKind::Feed, "A", &w.fake.url("/a.xml")), &owner()).unwrap();
    w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    w.digest.save_source(&source(SourceKind::Feed, "B", &w.fake.url("/b.xml")), &owner()).unwrap();
    let report = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert_eq!(report.new_items, 2);

    let items = w.digest.list_items(&all()).unwrap();
    assert_eq!(items.len(), 2, "{:?}", items.iter().map(|i| &i.title).collect::<Vec<_>>());
    let story = items.iter().find(|i| i.title.starts_with("Lab releases")).unwrap();
    assert_eq!(story.source_name, "A");
    assert_eq!(story.coverage, 2);
    assert_eq!(items.iter().find(|i| i.title.starts_with("Unrelated")).unwrap().coverage, 0);
}

#[tokio::test]
async fn a_failing_source_is_recorded_and_the_others_still_collect() {
    let w = world();
    w.fake.set("/good.xml", rss(&[("A story that arrives fine today", "https://ok.example/1", "text")]));
    w.fake.fail("/bad.xml", 500);
    w.fake.set("/nofeed", "<html><body>Not a feed</body></html>");
    w.digest.save_source(&source(SourceKind::Feed, "Good", &w.fake.url("/good.xml")), &owner()).unwrap();
    w.digest.save_source(&source(SourceKind::Feed, "Bad", &w.fake.url("/bad.xml")), &owner()).unwrap();
    w.digest.save_source(&source(SourceKind::Feed, "Not a feed", &w.fake.url("/nofeed")), &owner()).unwrap();
    w.digest.save_source(&source(SourceKind::Reddit, "", "rust"), &owner()).unwrap();

    let report = w.digest.run(RunWhat::Collect, &quiet).await.unwrap();
    assert_eq!(report.new_items, 1);
    assert_eq!(report.errors.len(), 3, "{:?}", report.errors);
    let sources = w.digest.list_sources().unwrap();
    let of = |name: &str| sources.iter().find(|s| s.name == name).unwrap();
    assert!(of("Good").last_error.is_none() && of("Good").last_ok_ms.is_some());
    assert!(of("Bad").last_error.as_deref().unwrap().contains("500"));
    assert!(of("Not a feed").last_error.as_deref().unwrap().contains("does not hold a feed"));
    assert!(of("r/rust").last_error.as_deref().unwrap().contains("Reddit API client"));
    assert!(of("Bad").last_ok_ms.is_none());

    // Trying a source shows what it would bring without storing anything.
    let trial = w.digest.try_source(&source(SourceKind::Feed, "x", &w.fake.url("/good.xml"))).await.unwrap();
    assert_eq!((trial.count, trial.titles[0].as_str()), (1, "A story that arrives fine today"));
    assert!(w.digest.try_source(&source(SourceKind::Feed, "x", "ftp://nope")).await.is_err());
    assert_eq!(w.digest.list_items(&all()).unwrap().len(), 1);
}

#[tokio::test]
async fn x_reads_stay_within_the_daily_allowance() {
    let w = world();
    w.digest.set_key(KeyName::X, "t").unwrap();
    w.model.unchoose(envoy_digest::ai::JUDGE);
    let mut settings = w.digest.settings().unwrap();
    settings.x_daily_reads = 7;
    save(&w.digest, &settings).unwrap();
    w.fake.set("/2/users/by/username/ada", json!({ "data": { "id": "42", "username": "ada" } }).to_string());
    let posts: Vec<_> = (1..=6)
        .map(|n| json!({ "id": format!("90{n}"), "text": format!("Post number {n}"), "author_id": "42" }))
        .collect();
    w.fake.set(
        "/2/users/42/tweets",
        json!({ "data": posts, "includes": { "users": [{ "id": "42", "username": "ada" }] } }).to_string(),
    );
    w.digest.save_source(&source(SourceKind::X, "Ada", "@ada"), &owner()).unwrap();

    let first = w.digest.run(RunWhat::Brief, &quiet).await;
    assert_eq!(first.unwrap_err().kind(), "no_model");
    let asked = w.fake.seen("/2/users/42/tweets");
    assert!(asked[0].url.contains("max_results=7") && asked[0].url.contains("exclude=retweets"), "{}", asked[0].url);
    assert_eq!(w.digest.list_items(&all()).unwrap().len(), 6);

    // One read is left today: too few for the account endpoint, so nothing is asked.
    let sources = w.digest.list_sources().unwrap();
    let mut ada = sources.into_iter().find(|s| s.name == "Ada").unwrap();
    ada.every_min = 15;
    w.digest.save_source(&ada, &owner()).unwrap();
    assert_eq!(w.fake.seen("/2/users/42/tweets").len(), 1);
    assert!(w.digest.try_source(&source(SourceKind::X, "x", "@ada")).await.is_err());
    assert_eq!(w.fake.seen("/2/users/42/tweets").len(), 1);
    assert!(w.digest.save_source(&source(SourceKind::X, "x", "ada"), &owner()).is_err(), "needs @name or list:<id>");
}
