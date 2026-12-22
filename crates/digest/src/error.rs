use serde::Serialize;
use serde::ser::SerializeStruct;

pub type Result<T> = std::result::Result<T, Error>;

/// Every failure the digest library reports. `kind()` is stable and is what callers branch on.
#[derive(Debug, Clone, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    NeedsSetup(String),
    #[error("Could not reach {0}")]
    Offline(String),
    #[error("{0} is limiting requests. Try again later")]
    RateLimited(String),
    #[error("A run is already in progress")]
    Busy,
    /// A model task could not run; `kind` is the model library's own (`no_model`,
    /// `not_connected`, `provider` and so on).
    #[error("{message}")]
    Model { kind: &'static str, message: String },
    /// The model answered, but not with something usable, or declined.
    #[error("{0}")]
    BadAnswer(String),
    #[error("That item no longer exists")]
    NotFound,
    #[error("{0}")]
    Other(String),
}

impl Error {
    pub fn kind(&self) -> &'static str {
        match self {
            Error::NeedsSetup(_) => "needs_setup",
            Error::Offline(_) => "offline",
            Error::RateLimited(_) => "rate_limited",
            Error::Busy => "busy",
            Error::NotFound => "not_found",
            Error::Model { kind, .. } => kind,
            Error::BadAnswer(_) => "other",
            Error::Other(_) => "other",
        }
    }

    /// True when the failure is the model's: it could not be reached or did not answer usably.
    pub(crate) fn is_model(&self) -> bool {
        matches!(self, Error::Model { .. } | Error::BadAnswer(_))
    }

    pub(crate) fn other(e: impl std::fmt::Display) -> Self {
        Error::Other(e.to_string())
    }

    /// A network failure talking to `who`. Never carries the URL: it can hold query text.
    pub(crate) fn http(who: &str, e: reqwest::Error) -> Self {
        let e = e.without_url();
        if e.is_connect() || e.is_timeout() || e.is_request() {
            Error::Offline(who.to_string())
        } else {
            Error::Other(format!("Unexpected reply from {who}: {e}"))
        }
    }

    /// A reply with a failing status from `who`.
    pub(crate) fn status(who: &str, status: reqwest::StatusCode) -> Self {
        match status.as_u16() {
            429 => Error::RateLimited(who.to_string()),
            401 | 403 => Error::Other(format!("{who} refused access ({status}). Check its key or address")),
            404 => Error::Other(format!("{who} has nothing at that address (404)")),
            _ => Error::Other(format!("{who} answered {status}")),
        }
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

/// What the model library says when an answer does not have the fixed form, which is also how a
/// declined or cut off answer arrives. It has no kind of its own, so the words are matched.
const NOT_IN_FORM: &str = "The model did not answer in the required form.";

impl From<agent_kit::models::Error> for Error {
    fn from(e: agent_kit::models::Error) -> Self {
        match e {
            agent_kit::models::Error::Provider(m) if m == NOT_IN_FORM => Error::BadAnswer(m),
            other => Error::Model { kind: other.kind(), message: other.to_string() },
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Other(format!("Local store error: {e}"))
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Other(format!("Unexpected data: {e}"))
    }
}

impl From<envoy_whatsapp::Error> for Error {
    fn from(e: envoy_whatsapp::Error) -> Self {
        Error::Other(e.to_string())
    }
}

impl From<envoy_mail::Error> for Error {
    fn from(e: envoy_mail::Error) -> Self {
        match e {
            envoy_mail::Error::Offline(_) => Error::Offline("Google".into()),
            envoy_mail::Error::RateLimited => Error::RateLimited("Google".into()),
            other => Error::Other(other.to_string()),
        }
    }
}
