//! Mail as a source: the recent inbox conversations of one connected account, read through
//! `MailService` so the mail cache and quota rules apply. Only runs for accounts the owner
//! switched on, because what it collects is given to the language model.

use serde_json::{Value, json};

use envoy_mail::View;

use super::{Collected, Ctx};
use crate::error::{Error, Result};
use crate::model::{Found, Source};
use crate::text;

pub(crate) const DEFAULT_QUERY: &str = "in:inbox newer_than:3d -category:promotions -category:social";
/// Characters of mail text kept per conversation.
const MAIL_TEXT: usize = 3_000;

pub(super) async fn collect(ctx: &Ctx<'_>, source: &Source, state: &Value) -> Result<Collected> {
    let account = source.config.target.clone();
    let query = source.config.query.clone().filter(|q| !q.trim().is_empty()).unwrap_or_else(|| DEFAULT_QUERY.into());
    let view = View { account: Some(account.clone()), label: None, query: Some(query) };
    let page = ctx.mail.list_threads(&view, None).await?;
    if let Some(error) = page.errors.first() {
        return Err(Error::Other(error.message.clone()));
    }
    // Conversations already read at this history id are not opened again.
    let mut seen = state.get("seen").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let mut found = Vec::new();
    for summary in page.threads.iter().take(source.config.limit.unwrap_or(25) as usize) {
        if seen.get(&summary.id).and_then(Value::as_str) == Some(summary.history_id.as_str()) {
            continue;
        }
        let thread = ctx.mail.get_thread(&account, &summary.id, false).await?;
        seen[&summary.id] = json!(summary.history_id);
        let Some(last) = thread.messages.last() else { continue };
        let mut body = String::new();
        // The newest message first: it is what needs attention; one earlier message gives context.
        for message in thread.messages.iter().rev().take(2) {
            let words = match (&message.body_text, &message.body_html) {
                (Some(plain), _) if !plain.trim().is_empty() => text::html_to_text(plain),
                (_, Some(html)) => text::html_to_text(html),
                _ => message.snippet.clone(),
            };
            body.push_str(&format!(
                "From {} <{}>:\n{}\n\n",
                message.from.name,
                message.from.email,
                text::clip(&words, MAIL_TEXT / 2)
            ));
        }
        found.push(Found {
            external_id: format!("{}:{}", thread.id, last.id),
            // Never a link taken from the message: the conversation itself, in Gmail.
            url: Some(format!("https://mail.google.com/mail/?authuser={account}#all/{}", thread.id)),
            title: thread.subject.clone(),
            author: if last.from.name.is_empty() {
                last.from.email.clone()
            } else {
                format!("{} <{}>", last.from.name, last.from.email)
            },
            text: text::clip(body.trim(), MAIL_TEXT),
            published_ms: Some(last.date_ms),
            extra: json!({ "accountId": account, "threadId": thread.id, "thread": thread.id }),
        });
    }
    // Keep the memory of read conversations bounded to what the query still returns.
    let current: serde_json::Map<String, Value> =
        page.threads.iter().filter_map(|t| seen.get(&t.id).map(|h| (t.id.clone(), h.clone()))).collect();
    Ok(Collected { found, state: Some(json!({ "seen": current })), x_posts: 0 })
}
