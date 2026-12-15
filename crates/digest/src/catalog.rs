//! The starter list of sources. Each address answered without a key on 2026-12-15.

use crate::model::{Lane, Source, SourceConfig, SourceKind};

fn source(kind: SourceKind, name: &str, target: &str, every_min: u32) -> Source {
    Source {
        id: 0,
        kind,
        name: name.into(),
        config: SourceConfig { target: target.into(), ..SourceConfig::default() },
        lane_hint: None,
        enabled: true,
        every_min,
        last_run_ms: None,
        last_ok_ms: None,
        last_error: None,
        item_count: 0,
    }
}

pub(crate) fn starters() -> Vec<Source> {
    let feed = |name: &str, url: &str| source(SourceKind::Feed, name, url, 360);
    let mut hn = source(SourceKind::HackerNews, "Hacker News front page", "", 180);
    hn.config.min_points = Some(150);
    let mut devpost = source(SourceKind::Devpost, "Devpost hackathons", "", 720);
    devpost.lane_hint = Some(Lane::Opportunity);
    let mut arxiv = feed("arXiv: Artificial Intelligence", "https://rss.arxiv.org/rss/cs.AI");
    arxiv.config.limit = Some(25);
    arxiv.every_min = 1440;
    vec![
        hn,
        feed("OpenAI news", "https://openai.com/news/rss.xml"),
        feed("Google DeepMind blog", "https://deepmind.google/blog/rss.xml"),
        feed("Hugging Face blog", "https://huggingface.co/blog/feed.xml"),
        feed("Simon Willison", "https://simonwillison.net/atom/everything/"),
        feed("TLDR AI", "https://tldr.tech/api/rss/ai"),
        feed("Claude Code releases", "https://github.com/anthropics/claude-code/releases.atom"),
        arxiv,
        devpost,
    ]
}
