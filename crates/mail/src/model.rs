use serde::{Deserialize, Serialize};

/// The permission asked of Google: read and change mail, no permanent delete, no settings.
pub const GMAIL_SCOPE: &str = "https://www.googleapis.com/auth/gmail.modify";

/// Where Google lives. Tests point these at a stand-in server.
#[derive(Debug, Clone)]
pub struct Endpoints {
    pub auth_url: String,
    pub token_url: String,
    pub revoke_url: String,
    pub api_base: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            revoke_url: "https://oauth2.googleapis.com/revoke".into(),
            api_base: "https://gmail.googleapis.com".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OAuthClient {
    pub client_id: String,
    #[serde(default)]
    pub client_secret: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// The address in lower case; stable for the life of the account.
    pub id: String,
    pub email: String,
    pub needs_sign_in: bool,
}

/// What a list shows. No account means every connected account. A label and a query can be combined;
/// neither means all mail.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct View {
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub query: Option<String>,
}

impl View {
    pub fn inbox() -> Self {
        Self { label: Some("INBOX".into()), ..Self::default() }
    }

    pub(crate) fn key(&self) -> String {
        format!(
            "{}|{}|{}",
            self.account.as_deref().unwrap_or("*"),
            self.label.as_deref().unwrap_or(""),
            self.query.as_deref().unwrap_or("")
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ThreadSummary {
    pub account_id: String,
    pub id: String,
    pub history_id: String,
    pub subject: String,
    /// Display names of the people who wrote in the conversation, oldest first, without repeats.
    pub senders: Vec<String>,
    pub snippet: String,
    /// Milliseconds since 1970 of the newest message that belongs to the view.
    pub date_ms: i64,
    pub message_count: u32,
    pub unread: bool,
    pub starred: bool,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccountError {
    pub account_id: String,
    pub kind: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ThreadPage {
    pub threads: Vec<ThreadSummary>,
    /// Pass back to get older conversations; absent when there are none.
    pub cursor: Option<String>,
    /// True when this is the last known list rather than a fresh one.
    pub stale: bool,
    pub errors: Vec<AccountError>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Address {
    pub name: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub filename: String,
    pub mime_type: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub from: Address,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub date_ms: i64,
    pub snippet: String,
    /// Safe to show: scripts removed, remote content held back unless it was asked for.
    pub body_html: Option<String>,
    pub body_text: Option<String>,
    /// True when remote content was held back from `body_html`.
    pub remote_blocked: bool,
    pub attachments: Vec<Attachment>,
    pub unread: bool,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ThreadDetail {
    pub account_id: String,
    pub id: String,
    pub history_id: String,
    pub subject: String,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Label {
    pub id: String,
    pub name: String,
    /// False for the owner's own labels.
    pub system: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Mailbox {
    pub account_id: String,
    pub inbox_unread: u32,
    pub labels: Vec<Label>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    MarkRead,
    MarkUnread,
    Star,
    Unstar,
    Archive,
    MoveToInbox,
    Trash,
    /// Out of the bin and into the inbox.
    Restore,
    /// Out of the bin and back to where `Trash` took it from, for as long as the service runs.
    UndoTrash,
}
