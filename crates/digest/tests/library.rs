//! AC20: finding stories again, and exporting a brief.

mod support;

use envoy_digest::{ItemFilter, KeyName, Lane, Mark, RunWhat, SourceKind};
use support::{owner, quiet, rss, source, world};

#[tokio::test]
async fn search_and_filters_combine_and_a_brief_exports_as_markdown() {
    let w = world();
    w.digest.set_key(KeyName::Anthropic, "k").unwrap();
    w.fake.set(
        "/a.xml",
        rss(&[
            ("Zig compiler reaches a self-hosting milestone", "https://a.example/zig", "The 100%_done release notes."),
            ("Notes on growing tomatoes indoors in winter", "https://a.example/tomato", "Soil and light."),
        ]),
    );
    w.fake.set(
        "/b.xml",
        rss(&[("A compiler for spreadsheets was announced", "https://b.example/sheet", "Formulas compile.")]),
    );
    let a = w.digest.save_source(&source(SourceKind::Feed, "A", &w.fake.url("/a.xml")), &owner()).unwrap();
    w.digest.save_source(&source(SourceKind::Feed, "B", &w.fake.url("/b.xml")), &owner()).unwrap();
    w.digest.run(RunWhat::Brief, &quiet).await.unwrap();

    let find = |f: ItemFilter| w.digest.list_items(&f).unwrap();
    assert_eq!(find(ItemFilter { query: Some("compiler".into()), ..Default::default() }).len(), 2);
    assert_eq!(find(ItemFilter { query: Some("compiler zig".into()), ..Default::default() }).len(), 1);
    assert_eq!(
        find(ItemFilter { query: Some("summary of".into()), ..Default::default() }).len(),
        3,
        "summaries are searched"
    );
    assert_eq!(
        find(ItemFilter { query: Some("100%_done".into()), ..Default::default() }).len(),
        1,
        "wildcards are literal"
    );
    assert_eq!(
        find(ItemFilter { query: Some("compiler".into()), source_id: Some(a.id), ..Default::default() }).len(),
        1
    );
    assert_eq!(find(ItemFilter { lane: Some(Lane::Opportunity), ..Default::default() }).len(), 0);
    assert_eq!(find(ItemFilter { lane: Some(Lane::Knowledge), relevant_only: true, ..Default::default() }).len(), 3);

    let tomato = find(ItemFilter { query: Some("tomatoes".into()), ..Default::default() })[0].id;
    w.digest.mark_item(tomato, Mark::Saved, &owner()).unwrap();
    assert_eq!(find(ItemFilter { mark: Some(Mark::Saved), ..Default::default() }).len(), 1);
    assert_eq!(
        find(ItemFilter {
            mark: Some(Mark::Saved),
            source_id: Some(a.id),
            query: Some("zig".into()),
            ..Default::default()
        })
        .len(),
        0
    );
    w.digest.mark_item(tomato, Mark::Dismissed, &owner()).unwrap();
    assert_eq!(find(ItemFilter::default()).len(), 2, "dismissed stories leave the list");
    assert_eq!(find(ItemFilter { limit: Some(1), offset: Some(1), ..Default::default() }).len(), 1);

    let brief = w.digest.overview().unwrap().brief.unwrap();
    let markdown = w.digest.brief_markdown(brief.id).unwrap();
    for entry in &brief.knowledge {
        assert!(markdown.contains(&format!("### {}", entry.title)), "{markdown}");
        assert!(markdown.contains(&format!("]({})", entry.url.as_ref().unwrap())), "{markdown}");
    }
    assert!(markdown.starts_with(&format!("# Envoy brief, {}", brief.day)));
    assert_eq!(w.digest.list_briefs().unwrap()[0].entries, 3);
}
