use serde::Serialize;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, thiserror::Error)]
pub enum Error {
    #[error("WhatsApp is not linked")]
    NotLinked,
    #[error("WhatsApp is not connected right now. Try again in a moment")]
    NotConnected,
    #[error("That chat is not known")]
    UnknownChat,
    #[error("Read-only mode is on, so Envoy does not send messages. Turn it off in Settings")]
    ReadOnly,
    #[error("{0}")]
    Other(String),
}

impl Error {
    pub fn other(e: impl std::fmt::Display) -> Self {
        Self::Other(e.to_string())
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::other(e)
    }
}

impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
