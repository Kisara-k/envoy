//! Open and upcoming hackathons from Devpost's public listing. Everything here is an opportunity,
//! and Devpost's own fields give the first facts about it.

use serde_json::{Value, json};

use super::Ctx;
use crate::error::{Error, Result};
use crate::model::{Found, Opportunity, Source};
use crate::text;

const WHO: &str = "Devpost";

pub(super) async fn collect(ctx: &Ctx<'_>, source: &Source) -> Result<Vec<Found>> {
    let base = ctx.endpoints.devpost.trim_end_matches('/');
    let mut query = vec![("status[]", "open"), ("status[]", "upcoming"), ("order_by", "recently-added")];
    let search = source.config.target.trim();
    if !search.is_empty() {
        query.push(("search", search));
    }
    let reply = ctx
        .http
        .get(format!("{base}/api/hackathons"))
        .query(&query)
        .header("User-Agent", text::USER_AGENT)
        .send()
        .await
        .map_err(|e| Error::http(WHO, e))?;
    if !reply.status().is_success() {
        return Err(Error::status(WHO, reply.status()));
    }
    let body: Value = reply.json().await.map_err(|e| Error::http(WHO, e))?;
    let list = body.get("hackathons").and_then(Value::as_array).cloned().unwrap_or_default();
    let word = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    Ok(list
        .iter()
        .take(source.config.limit.unwrap_or(30) as usize)
        .filter_map(|h| {
            let id = h.get("id")?.as_i64()?;
            let title = word(h, "title");
            let place =
                h.pointer("/displayed_location/location").and_then(Value::as_str).unwrap_or_default().to_string();
            let themes: Vec<&str> = h
                .get("themes")
                .and_then(Value::as_array)
                .map(|t| t.iter().filter_map(|x| x.get("name").and_then(Value::as_str)).collect())
                .unwrap_or_default();
            let prize = text::html_to_text(&word(h, "prize_amount"));
            let dates = word(h, "submission_period_dates");
            let organizer = word(h, "organization_name");
            let lines = [
                format!("Hackathon on Devpost, {}.", word(h, "open_state")),
                format!("Submission period: {dates} ({}).", word(h, "time_left_to_submission")),
                format!("Where: {place}."),
                format!("Themes: {}.", themes.join(", ")),
                format!("Prizes: {prize}."),
                format!("Organizer: {organizer}."),
            ];
            let opp = Opportunity { organizer: organizer.clone(), mode: place, prize, ..Opportunity::default() };
            Some(Found {
                external_id: id.to_string(),
                url: Some(word(h, "url")).filter(|u| !u.is_empty()),
                title,
                author: organizer,
                text: lines.join("\n"),
                published_ms: None,
                extra: json!({ "opp": opp }),
            })
        })
        .collect())
}
