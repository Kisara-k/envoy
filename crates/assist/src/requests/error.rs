//! What the queue can refuse or fail at.

use serde::Serialize;
use serde::ser::SerializeStruct;

/// The queue's result.
pub type Result<T> = std::result::Result<T, Error>;

/// `kind()` is stable and is what callers branch on. No message holds request text.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(&'static str),
    #[error("{0}")]
    NotAllowed(&'static str),
    #[error("That request no longer exists.")]
    NotFound,
    #[error("The saved requests failed: {0}")]
    Store(String),
}

impl Error {
    pub fn kind(&self) -> &'static str {
        match self {
            Error::Invalid(_) => "invalid",
            Error::NotAllowed(_) => "not_allowed",
            Error::NotFound => "not_found",
            Error::Store(_) => "store",
        }
    }

    pub(super) fn store(e: impl std::fmt::Display) -> Self {
        Error::Store(e.to_string())
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::store(e)
    }
}

impl From<envoy_digest::Error> for Error {
    fn from(e: envoy_digest::Error) -> Self {
        Error::store(e)
    }
}

impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("Error", 2)?;
        st.serialize_field("kind", self.kind())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}
