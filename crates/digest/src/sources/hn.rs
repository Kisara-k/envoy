//! Hacker News through the public Algolia search API: the front page, or a search.

use serde_json::{Value, json};

use super::{Ctx, FRESH_MS};
use crate::error::{Error, Result};
use crate::model::{Found, Source};
use crate::text;

const WHO: &str = "Hacker News";

pub(super) async fn collect(ctx: &Ctx<'_>, source: &Source) -> Result<Vec<Found>> {
    let min_points = source.config.min_points.unwrap_or(100);
    let limit = source.config.limit.unwrap_or(40).min(100).to_string();
    let search = source.config.target.trim();
    let base = ctx.endpoints.hacker_news.trim_end_matches('/');
    let request = if search.is_empty() {
        ctx.http.get(format!("{base}/api/v1/search")).query(&[("tags", "front_page"), ("hitsPerPage", limit.as_str())])
    } else {
        let since = (ctx.now_ms - FRESH_MS) / 1000;
        ctx.http.get(format!("{base}/api/v1/search_by_date")).query(&[
            ("query", search),
            ("tags", "story"),
            ("hitsPerPage", limit.as_str()),
            ("numericFilters", &format!("points>={min_points},created_at_i>{since}")),
        ])
    };
    let reply = request.header("User-Agent", text::USER_AGENT).send().await.map_err(|e| Error::http(WHO, e))?;
    if !reply.status().is_success() {
        return Err(Error::status(WHO, reply.status()));
    }
    let body: Value = reply.json().await.map_err(|e| Error::http(WHO, e))?;
    let hits = body.get("hits").and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(hits
        .iter()
        .filter_map(|hit| {
            let id = hit.get("objectID")?.as_str()?;
            let points = hit.get("points").and_then(Value::as_i64).unwrap_or(0);
            if points < i64::from(min_points) {
                return None;
            }
            let discussion = format!("https://news.ycombinator.com/item?id={id}");
            let link = hit.get("url").and_then(Value::as_str).filter(|u| !u.is_empty());
            Some(Found {
                external_id: id.to_string(),
                url: Some(link.map_or_else(|| discussion.clone(), str::to_string)),
                title: hit.get("title")?.as_str()?.to_string(),
                author: hit.get("author").and_then(Value::as_str).unwrap_or_default().to_string(),
                text: text::html_to_text(hit.get("story_text").and_then(Value::as_str).unwrap_or_default()),
                published_ms: hit.get("created_at_i").and_then(Value::as_i64).map(|s| s * 1000),
                extra: json!({
                    "points": points,
                    "comments": hit.get("num_comments").and_then(Value::as_i64).unwrap_or(0),
                    "discussion": discussion,
                }),
            })
        })
        .collect())
}
