//! A subreddit's top posts of the day through Reddit's official API with the owner's own client
//! credentials. Reddit refuses anonymous feed and JSON access (observed 2026-12-15).

use serde_json::{Value, json};

use super::Ctx;
use crate::error::{Error, Result};
use crate::model::{Found, KeyName, Source};
use crate::text;

const WHO: &str = "Reddit";

pub(super) async fn collect(ctx: &Ctx<'_>, source: &Source) -> Result<Vec<Found>> {
    let client = ctx
        .secrets
        .get(KeyName::Reddit.entry())?
        .ok_or_else(|| Error::NeedsSetup("Add your Reddit API client in Settings to read Reddit".into()))?;
    let (id, secret) = client.split_once(':').unwrap_or((client.as_str(), ""));
    let token: Value = ctx
        .http
        .post(format!("{}/api/v1/access_token", ctx.endpoints.reddit_auth.trim_end_matches('/')))
        .basic_auth(id, Some(secret))
        .header("User-Agent", text::USER_AGENT)
        .form(&[("grant_type", "client_credentials")])
        .send()
        .await
        .map_err(|e| Error::http(WHO, e))?
        .error_for_status()
        .map_err(|e| e.status().map_or_else(|| Error::http(WHO, e), |s| Error::status(WHO, s)))?
        .json()
        .await
        .map_err(|e| Error::http(WHO, e))?;
    let token = token
        .get("access_token")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Other("Reddit did not accept the API client".into()))?;

    let name = source.config.target.trim().trim_start_matches("/r/").trim_start_matches("r/").trim_matches('/');
    let limit = source.config.limit.unwrap_or(25).min(100).to_string();
    let reply = ctx
        .http
        .get(format!("{}/r/{name}/top", ctx.endpoints.reddit_api.trim_end_matches('/')))
        .query(&[("t", "day"), ("limit", limit.as_str()), ("raw_json", "1")])
        .bearer_auth(token)
        .header("User-Agent", text::USER_AGENT)
        .send()
        .await
        .map_err(|e| Error::http(WHO, e))?;
    if !reply.status().is_success() {
        return Err(Error::status(WHO, reply.status()));
    }
    let body: Value = reply.json().await.map_err(|e| Error::http(WHO, e))?;
    let posts = body.pointer("/data/children").and_then(Value::as_array).cloned().unwrap_or_default();
    let min_points = i64::from(source.config.min_points.unwrap_or(20));
    Ok(posts
        .iter()
        .filter_map(|child| {
            let post = child.get("data")?;
            let word = |key: &str| post.get(key).and_then(Value::as_str).unwrap_or_default();
            let points = post.get("score").and_then(Value::as_i64).unwrap_or(0);
            if points < min_points || post.get("stickied").and_then(Value::as_bool).unwrap_or(false) {
                return None;
            }
            let discussion = format!("https://www.reddit.com{}", word("permalink"));
            let is_self = post.get("is_self").and_then(Value::as_bool).unwrap_or(false);
            let link = if is_self || word("url").is_empty() { discussion.clone() } else { word("url").to_string() };
            Some(Found {
                external_id: post.get("id")?.as_str()?.to_string(),
                url: Some(link),
                title: word("title").to_string(),
                author: format!("u/{}", word("author")),
                text: text::html_to_text(word("selftext")),
                published_ms: post.get("created_utc").and_then(Value::as_f64).map(|s| (s * 1000.0) as i64),
                extra: json!({
                    "points": points,
                    "comments": post.get("num_comments").and_then(Value::as_i64).unwrap_or(0),
                    "discussion": discussion,
                }),
            })
        })
        .collect())
}
