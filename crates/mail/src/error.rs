use serde::Serialize;
use serde::ser::SerializeStruct;

pub type Result<T> = std::result::Result<T, Error>;

/// Every failure the core reports. `kind()` is stable and is what callers branch on.
#[derive(Debug, Clone, thiserror::Error)]
pub enum Error {
    #[error("Add your Google OAuth client before connecting an account")]
    NeedsClient,
    #[error("{0} needs to sign in again")]
    NeedsSignIn(String),
    #[error("Could not reach Google ({0})")]
    Offline(String),
    #[error("Google is limiting requests. Try again in a moment")]
    RateLimited,
    #[error("That conversation or account no longer exists")]
    NotFound,
    #[error("Sign-in was cancelled")]
    Cancelled,
    #[error("Read-only mode is on, so Envoy does not change your mail. Turn it off in Settings")]
    ReadOnly,
    /// The access token was rejected; the service refreshes it and retries once.
    #[error("Google rejected the access token")]
    Unauthorized,
    #[error("{0}")]
    Other(String),
}

impl Error {
    pub fn kind(&self) -> &'static str {
        match self {
            Error::NeedsClient => "needs_client",
            Error::NeedsSignIn(_) => "needs_sign_in",
            Error::Offline(_) => "offline",
            Error::RateLimited => "rate_limited",
            Error::NotFound => "not_found",
            Error::Cancelled => "cancelled",
            Error::ReadOnly => "read_only",
            Error::Unauthorized | Error::Other(_) => "other",
        }
    }

    pub(crate) fn other(e: impl std::fmt::Display) -> Self {
        Error::Other(e.to_string())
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

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Other(format!("Local cache error: {e}"))
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Other(format!("Unexpected data: {e}"))
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        // Never include the URL: it can carry query text.
        let e = e.without_url();
        if e.is_connect() || e.is_timeout() || e.is_request() {
            Error::Offline(if e.is_timeout() { "timed out".into() } else { "no connection".into() })
        } else {
            Error::Other(format!("Unexpected reply from Google: {e}"))
        }
    }
}
