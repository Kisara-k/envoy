use serde::{Deserialize, Serialize};

/// One message as it is recorded: text only. Media arrives here as a short placeholder.
#[derive(Debug, Clone, Default)]
pub struct Incoming {
    /// The chat's address (a person or a group).
    pub chat: String,
    pub is_group: bool,
    /// The group's subject, when the link could learn it.
    pub group_name: Option<String>,
    pub id: String,
    /// The sender's display name as WhatsApp sent it; empty when unknown.
    pub sender_name: String,
    pub ts_ms: i64,
    pub text: String,
    pub from_me: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    pub jid: String,
    pub name: String,
    pub is_group: bool,
    pub last_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub sender_name: String,
    pub ts_ms: i64,
    pub text: String,
    pub from_me: bool,
}

/// A chat in which someone else wrote since a given time, with its latest messages, oldest first.
#[derive(Debug, Clone)]
pub struct ChatNews {
    pub chat: Chat,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkState {
    /// No session, and nothing in progress.
    #[default]
    Off,
    /// Connecting to WhatsApp.
    Starting,
    /// Waiting for the owner to scan the code.
    Pairing,
    Connected,
    /// The link feature is not part of this build.
    Unavailable,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkStatus {
    pub state: LinkState,
    /// A session exists (it may be reconnecting).
    pub linked: bool,
    /// The code to scan, as rows of `1` (dark) and `0`, while pairing.
    pub code: Option<Vec<String>>,
    /// Why the last attempt ended, when it did not end by the owner's choice.
    pub message: Option<String>,
    pub chats: u32,
    pub messages: u32,
}
