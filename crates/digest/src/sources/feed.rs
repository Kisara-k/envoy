//! RSS and Atom feeds. Also covers anything published as a feed: blogs, arXiv, GitHub releases,
//! YouTube channels, Google News searches, RSSHub routes.

use super::{Ctx, FRESH_MS};
use crate::error::{Error, Result};
use crate::model::{Found, Source};
use crate::text;

pub(super) async fn collect(ctx: &Ctx<'_>, source: &Source) -> Result<Vec<Found>> {
    let body = text::fetch(ctx.pages, &source.config.target, &source.name, ctx.endpoints.allow_local).await?;
    parse(&body, ctx.now_ms, source.config.limit.unwrap_or(30) as usize)
        .map_err(|e| Error::Other(format!("{}: {e}", source.name)))
}

fn parse(body: &[u8], now_ms: i64, limit: usize) -> std::result::Result<Vec<Found>, String> {
    let feed = feed_rs::parser::parse(body).map_err(|_| "this address does not hold a feed".to_string())?;
    let mut found = Vec::new();
    for entry in feed.entries {
        let published_ms = entry.published.or(entry.updated).map(|d| d.timestamp().as_millisecond());
        if published_ms.is_some_and(|ms| ms < now_ms - FRESH_MS) {
            continue;
        }
        let url = entry
            .links
            .iter()
            .find(|l| l.rel.as_deref().is_none_or(|r| r == "alternate"))
            .or(entry.links.first())
            .map(|l| l.href.clone());
        let title = entry.title.map(|t| text::html_to_text(&t.content)).unwrap_or_default();
        if title.is_empty() && url.is_none() {
            continue;
        }
        let summary = entry.summary.map(|s| s.content).unwrap_or_default();
        let content = entry.content.and_then(|c| c.body).unwrap_or_default();
        let body = if content.len() > summary.len() { content } else { summary };
        found.push(Found {
            external_id: if entry.id.is_empty() { url.clone().unwrap_or_else(|| title.clone()) } else { entry.id },
            url,
            title,
            author: entry.authors.into_iter().filter_map(|a| a.name).collect::<Vec<_>>().join(", "),
            text: text::html_to_text(&body),
            published_ms,
            extra: serde_json::Value::Null,
        });
        if found.len() >= limit {
            break;
        }
    }
    Ok(found)
}
