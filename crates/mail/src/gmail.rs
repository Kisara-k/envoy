//! Typed Gmail REST calls. The only module that knows Gmail's JSON.
//! https://developers.google.com/workspace/gmail/api/reference/rest

use std::time::Duration;

use reqwest::{Method, StatusCode};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::error::{Error, Result};

pub(crate) const PAGE_SIZE: u32 = 25;

#[derive(Clone)]
pub(crate) struct Gmail {
    http: reqwest::Client,
    base: String,
}

#[derive(Deserialize)]
pub(crate) struct Profile {
    #[serde(rename = "emailAddress")]
    pub email_address: String,
}

#[derive(Deserialize)]
pub(crate) struct RawLabel {
    pub id: String,
    pub name: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(rename = "threadsUnread", default)]
    pub threads_unread: u32,
}

#[derive(Deserialize)]
struct LabelList {
    #[serde(default)]
    labels: Vec<RawLabel>,
}

#[derive(Deserialize)]
pub(crate) struct ThreadRef {
    pub id: String,
    #[serde(rename = "historyId", default)]
    pub history_id: String,
}

#[derive(Deserialize)]
pub(crate) struct ThreadList {
    #[serde(default)]
    pub threads: Vec<ThreadRef>,
    #[serde(rename = "nextPageToken")]
    pub next_page_token: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct RawThread {
    pub id: String,
    #[serde(rename = "historyId", default)]
    pub history_id: String,
    #[serde(default)]
    pub messages: Vec<RawMessage>,
}

#[derive(Deserialize)]
pub(crate) struct RawMessage {
    pub id: String,
    #[serde(rename = "labelIds", default)]
    pub label_ids: Vec<String>,
    #[serde(default)]
    pub snippet: String,
    #[serde(rename = "internalDate", default)]
    pub internal_date: String,
    pub payload: Option<Part>,
}

#[derive(Deserialize, Default)]
pub(crate) struct Part {
    #[serde(rename = "mimeType", default)]
    pub mime_type: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub headers: Vec<Header>,
    #[serde(default)]
    pub body: Body,
    #[serde(default)]
    pub parts: Vec<Part>,
}

#[derive(Deserialize)]
pub(crate) struct Header {
    pub name: String,
    pub value: String,
}

#[derive(Deserialize, Default)]
pub(crate) struct Body {
    #[serde(default)]
    pub size: u64,
    pub data: Option<String>,
}

impl Gmail {
    pub fn new(http: reqwest::Client, base: &str) -> Self {
        Self { http, base: format!("{}/gmail/v1/users/me", base.trim_end_matches('/')) }
    }

    pub async fn profile(&self, token: &str) -> Result<Profile> {
        self.call(Method::GET, "/profile", &[], None, token).await
    }

    pub async fn labels(&self, token: &str) -> Result<Vec<RawLabel>> {
        Ok(self.call::<LabelList>(Method::GET, "/labels", &[], None, token).await?.labels)
    }

    pub async fn label(&self, token: &str, id: &str) -> Result<RawLabel> {
        self.call(Method::GET, &format!("/labels/{id}"), &[], None, token).await
    }

    pub async fn list_threads(
        &self,
        token: &str,
        label: Option<&str>,
        query: Option<&str>,
        page_token: Option<&str>,
    ) -> Result<ThreadList> {
        let mut q = vec![("maxResults", PAGE_SIZE.to_string())];
        if let Some(l) = label {
            q.push(("labelIds", l.to_string()));
        }
        if let Some(text) = query {
            q.push(("q", text.to_string()));
        }
        if let Some(p) = page_token {
            q.push(("pageToken", p.to_string()));
        }
        self.call(Method::GET, "/threads", &q, None, token).await
    }

    /// Headers and labels only: enough for a list row at a third of the cost of a full fetch.
    pub async fn thread_metadata(&self, token: &str, id: &str) -> Result<RawThread> {
        let mut q = vec![("format", "metadata".to_string())];
        for h in ["From", "Subject"] {
            q.push(("metadataHeaders", h.to_string()));
        }
        self.call(Method::GET, &format!("/threads/{id}"), &q, None, token).await
    }

    pub async fn thread_full(&self, token: &str, id: &str) -> Result<RawThread> {
        let q = [("format", "full".to_string())];
        self.call(Method::GET, &format!("/threads/{id}"), &q, None, token).await
    }

    pub async fn modify_thread(&self, token: &str, id: &str, add: &[&str], remove: &[&str]) -> Result<()> {
        let body = json!({ "addLabelIds": add, "removeLabelIds": remove });
        self.call::<Value>(Method::POST, &format!("/threads/{id}/modify"), &[], Some(body), token).await?;
        Ok(())
    }

    pub async fn trash_thread(&self, token: &str, id: &str) -> Result<()> {
        self.call::<Value>(Method::POST, &format!("/threads/{id}/trash"), &[], None, token).await?;
        Ok(())
    }

    /// Takes every message of the conversation out of the bin. Google does not say which labels come back.
    pub async fn untrash_thread(&self, token: &str, id: &str) -> Result<()> {
        self.call::<Value>(Method::POST, &format!("/threads/{id}/untrash"), &[], None, token).await?;
        Ok(())
    }

    /// Adds labels to single messages, where `modify_thread` would label the whole conversation.
    pub async fn label_messages(&self, token: &str, ids: &[String], add: &[String]) -> Result<()> {
        let body = json!({ "ids": ids, "addLabelIds": add });
        self.call::<Value>(Method::POST, "/messages/batchModify", &[], Some(body), token).await?;
        Ok(())
    }

    /// One request with up to three retries when Google asks us to slow down or has a hiccup.
    async fn call<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<Value>,
        token: &str,
    ) -> Result<T> {
        let mut delay = Duration::from_millis(400);
        for attempt in 0.. {
            let mut req =
                self.http.request(method.clone(), format!("{}{path}", self.base)).query(query).bearer_auth(token);
            if let Some(b) = &body {
                req = req.json(b);
            } else if method == Method::POST {
                req = req.header(reqwest::header::CONTENT_LENGTH, 0);
            }
            let resp = req.send().await?;
            let status = resp.status();
            if status.is_success() {
                // Some calls answer with nothing at all.
                let text = resp.text().await?;
                return serde_json::from_str(if text.is_empty() { "null" } else { &text })
                    .map_err(|_| Error::Other("Unexpected reply from Gmail".into()));
            }
            let text = resp.text().await.unwrap_or_default();
            let limited = status == StatusCode::TOO_MANY_REQUESTS
                || (status == StatusCode::FORBIDDEN && text.contains("ateLimitExceeded"));
            if (limited || status.is_server_error()) && attempt < 3 {
                tokio::time::sleep(delay).await;
                delay *= 2;
                continue;
            }
            return Err(match status {
                _ if limited => Error::RateLimited,
                StatusCode::UNAUTHORIZED => Error::Unauthorized,
                StatusCode::NOT_FOUND => Error::NotFound,
                s if s.is_server_error() => Error::Offline(format!("Gmail error {}", s.as_u16())),
                s => Error::Other(format!("Gmail refused the request ({}): {}", s.as_u16(), reason(&text))),
            });
        }
        unreachable!()
    }
}

/// Google's own short explanation from an error body, without echoing anything else.
fn reason(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
        .unwrap_or_else(|| "no reason given".into())
}
