//! Posts from an X list (`list:<id>`) or account (`@name`) through the X API with the owner's
//! bearer token. Every post read is charged by X, so a collection never asks for more than the
//! day's remaining allowance and an account is only read from its newest known post on.

use serde_json::{Value, json};

use super::{Collected, Ctx};
use crate::error::{Error, Result};
use crate::model::{Found, KeyName, Source};
use crate::text;

const WHO: &str = "X";

async fn get(ctx: &Ctx<'_>, token: &str, path: &str, query: &[(&str, String)]) -> Result<Value> {
    let reply = ctx
        .http
        .get(format!("{}{path}", ctx.endpoints.x_api.trim_end_matches('/')))
        .query(query)
        .bearer_auth(token)
        .header("User-Agent", text::USER_AGENT)
        .send()
        .await
        .map_err(|e| Error::http(WHO, e))?;
    if !reply.status().is_success() {
        return Err(Error::status(WHO, reply.status()));
    }
    reply.json().await.map_err(|e| Error::http(WHO, e))
}

pub(super) async fn collect(ctx: &Ctx<'_>, source: &Source, state: &Value) -> Result<Collected> {
    let token = ctx
        .secrets
        .get(KeyName::X.entry())?
        .ok_or_else(|| Error::NeedsSetup("Add your X API bearer token in Settings to read X".into()))?;
    let target = source.config.target.trim();
    let want = source.config.limit.unwrap_or(20).min(100).min(ctx.x_allowance);
    let mut new_state = state.clone();
    if !new_state.is_object() {
        new_state = json!({});
    }
    let fields = [
        ("post.fields", "created_at,public_metrics,author_id".to_string()),
        ("expansions", "author_id".to_string()),
        ("user.fields", "username,name".to_string()),
    ];

    let body = if let Some(list) = target.strip_prefix("list:") {
        if want == 0 {
            return Err(Error::Other("Today's allowance of X posts is used up".into()));
        }
        let mut query = fields.to_vec();
        query.push(("max_results", want.to_string()));
        get(ctx, &token, &format!("/2/lists/{}/tweets", list.trim()), &query).await?
    } else {
        // The account endpoint takes at least 5 results.
        if want < 5 {
            return Err(Error::Other("Today's allowance of X posts is used up".into()));
        }
        let name = target.trim_start_matches('@');
        let user_id = match state.get("userId").and_then(Value::as_str) {
            Some(id) => id.to_string(),
            None => {
                let user = get(ctx, &token, &format!("/2/users/by/username/{name}"), &[]).await?;
                let id = user
                    .pointer("/data/id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| Error::Other(format!("X has no account named {name}")))?
                    .to_string();
                new_state["userId"] = json!(id);
                id
            }
        };
        let mut query = fields.to_vec();
        query.push(("max_results", want.to_string()));
        query.push(("exclude", "retweets,replies".to_string()));
        if let Some(since) = state.get("newest").and_then(Value::as_str) {
            query.push(("since_id", since.to_string()));
        }
        get(ctx, &token, &format!("/2/users/{user_id}/tweets"), &query).await?
    };

    let posts = body.get("data").and_then(Value::as_array).cloned().unwrap_or_default();
    let users = body.pointer("/includes/users").and_then(Value::as_array).cloned().unwrap_or_default();
    let username = |author: &str| {
        users
            .iter()
            .find(|u| u.get("id").and_then(Value::as_str) == Some(author))
            .and_then(|u| u.get("username").and_then(Value::as_str))
            .unwrap_or("i")
            .to_string()
    };
    let mut newest: Option<u64> = state.get("newest").and_then(Value::as_str).and_then(|s| s.parse().ok());
    let found: Vec<Found> = posts
        .iter()
        .filter_map(|post| {
            let id = post.get("id")?.as_str()?;
            let body = post.get("text")?.as_str()?.to_string();
            newest = newest.max(id.parse().ok());
            let user = username(post.get("author_id").and_then(Value::as_str).unwrap_or_default());
            let published_ms = post
                .get("created_at")
                .and_then(Value::as_str)
                .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                .map(|t| t.timestamp_millis());
            Some(Found {
                external_id: id.to_string(),
                url: Some(format!("https://x.com/{user}/status/{id}")),
                title: text::clip(body.lines().next().unwrap_or_default(), 140),
                author: format!("@{user}"),
                text: body,
                published_ms,
                extra: json!({ "likes": post.pointer("/public_metrics/like_count").and_then(Value::as_i64).unwrap_or(0) }),
            })
        })
        .collect();
    if let Some(newest) = newest {
        new_state["newest"] = json!(newest.to_string());
    }
    Ok(Collected { x_posts: posts.len() as u32, found, state: Some(new_state) })
}
