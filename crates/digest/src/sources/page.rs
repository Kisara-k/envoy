//! A watched web page without a feed. The first reading is the baseline; later readings yield one
//! item holding the lines that were not there before.

use std::collections::HashSet;

use serde_json::{Value, json};

use super::{Collected, Ctx};
use crate::error::Result;
use crate::model::{Found, Source};
use crate::text;

/// Line hashes remembered per page.
const MAX_LINES: usize = 4_000;
/// Added text shorter than this is noise (a date, a counter).
const MIN_ADDED: usize = 40;

pub(super) async fn collect(ctx: &Ctx<'_>, source: &Source, state: &Value) -> Result<Collected> {
    let page = text::fetch_text(ctx.pages, &source.config.target, &source.name, ctx.endpoints.allow_local).await?;
    let seen: Option<HashSet<String>> = state
        .get("lines")
        .and_then(Value::as_array)
        .map(|lines| lines.iter().filter_map(|l| l.as_str().map(str::to_string)).collect());
    let lines: Vec<(&str, String)> = page.lines().filter(|l| l.len() > 3).map(|l| (l, text::hash(l))).collect();
    let now: Vec<&String> = lines.iter().map(|(_, h)| h).take(MAX_LINES).collect();
    let mut out = Collected { state: Some(json!({ "lines": now })), ..Collected::default() };
    let Some(seen) = seen else { return Ok(out) };
    let added: Vec<&str> = lines.iter().filter(|(_, h)| !seen.contains(h)).map(|(l, _)| *l).collect();
    let body = added.join("\n");
    if body.len() >= MIN_ADDED {
        out.found.push(Found {
            external_id: text::hash(&body),
            url: Some(source.config.target.clone()),
            title: format!("{}: {}", source.name, text::clip(added[0], 120)),
            author: String::new(),
            text: body,
            published_ms: Some(ctx.now_ms),
            extra: Value::Null,
        });
    }
    Ok(out)
}
