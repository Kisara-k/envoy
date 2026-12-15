//! WhatsApp as a source: chats in which someone else wrote since the last collection, read from
//! the local message store that the link fills. Nothing here talks to WhatsApp. Only runs when the
//! owner switched the source on, because what it collects is given to the language model.

use serde_json::{Value, json};

use super::{Collected, Ctx};
use crate::error::{Error, Result};
use crate::model::{Found, Source};
use crate::text;

/// Messages of a chat shown to the model: the newest, with a little of what came before.
const PER_CHAT: u32 = 12;
const CHAT_TEXT: usize = 3_000;
/// How far back the first collection looks.
const FIRST_MS: i64 = 2 * 86_400_000;

pub(super) fn collect(ctx: &Ctx<'_>, source: &Source, state: &Value) -> Result<Collected> {
    if !ctx.whatsapp.linked()? {
        return Err(Error::NeedsSetup("WhatsApp is not linked. Link it under Inbox".into()));
    }
    let since = state.get("since").and_then(Value::as_i64).unwrap_or(ctx.now_ms - FIRST_MS);
    let mut newest = since;
    let mut found = Vec::new();
    for news in ctx.whatsapp.news(since, source.config.groups, PER_CHAT)? {
        let Some(last) = news.messages.last() else { continue };
        newest = newest.max(last.ts_ms);
        let lines: Vec<String> = news
            .messages
            .iter()
            .map(|m| {
                let who = if m.from_me {
                    "Me"
                } else if m.sender_name.is_empty() {
                    "They"
                } else {
                    m.sender_name.as_str()
                };
                format!("{who}: {}", text::clip(&m.text, 600))
            })
            .collect();
        // The oldest lines go first when the chat is long: the newest are what needs attention.
        let mut body = lines.join("\n");
        while body.chars().count() > CHAT_TEXT {
            match body.split_once('\n') {
                Some((_, rest)) => body = rest.to_string(),
                None => body = text::clip(&body, CHAT_TEXT),
            }
        }
        found.push(Found {
            external_id: format!("{}:{}", news.chat.jid, last.id),
            // A chat has no web address; the window opens it from `extra.chat`.
            url: None,
            title: news.chat.name.clone(),
            author: if last.sender_name.is_empty() { news.chat.name.clone() } else { last.sender_name.clone() },
            text: body,
            published_ms: Some(last.ts_ms),
            extra: json!({ "chat": news.chat.jid, "thread": news.chat.jid, "group": news.chat.is_group }),
        });
    }
    Ok(Collected { found, state: Some(json!({ "since": newest })), x_posts: 0 })
}
