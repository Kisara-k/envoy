//! The one place a change is recorded. Every write through `DigestService` hands what it changes to
//! a `ChangeLog` before the write takes effect, and takes the record back when the write then
//! fails. `history::History` keeps the records; `NoLog` keeps none. Keys never come through here.

use std::sync::atomic::{AtomicI64, Ordering};

use agent_kit::AgentName;
use serde::{Deserialize, Serialize};

use crate::error::Result;

/// Who asked for a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", from = "String")]
pub enum Origin {
    /// The owner, by hand: the window or the command line.
    Owner,
    /// Envoy's own AI.
    Assistant,
    /// A connected agent, by the name it gave.
    Agent(AgentName),
}

/// `owner`, `assistant`, `agent:<name>` or `agent`, as the window and the saved requests have it.
impl From<Origin> for String {
    fn from(origin: Origin) -> Self {
        match origin {
            Origin::Owner => "owner".into(),
            Origin::Assistant => "assistant".into(),
            Origin::Agent(name) => name.into(),
        }
    }
}

impl From<String> for Origin {
    fn from(text: String) -> Self {
        match AgentName::from_origin(&text) {
            Some(name) => Origin::Agent(name),
            None if text == "assistant" => Origin::Assistant,
            None => Origin::Owner,
        }
    }
}

/// Who is changing something, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeCtx {
    /// The request this change belongs to, as the log numbers them; `None` for a change of its own.
    pub request: Option<i64>,
    pub origin: Origin,
    /// What was asked for, in words for the owner.
    pub label: String,
}

impl ChangeCtx {
    /// A change the owner made by hand.
    pub fn owner(label: impl Into<String>) -> Self {
        Self { request: None, origin: Origin::Owner, label: label.into() }
    }
}

/// One thing that can be changed and put back.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// Fields of a source: `kind`, `name`, `config`, `laneHint`, `enabled`, `everyMin`. Absent when
    /// the source was removed.
    Source(i64),
    /// The settings as a JSON object, without the profile.
    Settings,
    /// The profile, as plain text.
    Profile,
    /// Fields of a story: `mark`, `important`, `oppStatus`.
    Item(i64),
    /// A view's filter, a JSON object.
    View(String),
}

impl Target {
    pub fn kind(&self) -> &'static str {
        match self {
            Target::Source(_) => "source",
            Target::Settings => "settings",
            Target::Profile => "profile",
            Target::Item(_) => "item",
            Target::View(_) => "view",
        }
    }

    /// Which one of its kind; empty for the settings and the profile.
    pub fn id(&self) -> String {
        match self {
            Target::Source(id) | Target::Item(id) => id.to_string(),
            Target::View(name) => name.clone(),
            Target::Settings | Target::Profile => String::new(),
        }
    }

    /// The reverse of `kind` and `id`.
    pub fn parse(kind: &str, id: &str) -> Option<Self> {
        Some(match kind {
            "source" => Target::Source(id.parse().ok()?),
            "settings" => Target::Settings,
            "profile" => Target::Profile,
            "item" => Target::Item(id.parse().ok()?),
            "view" if !id.is_empty() => Target::View(id.to_string()),
            _ => return None,
        })
    }
}

/// A target before and after a write. `None` means it did not exist, or is removed. The text is the
/// same that `DigestService::read_target` returns: JSON for everything but the profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub target: Target,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// Where changes are recorded. It is called while the service holds its write lock, so it must not
/// call back into the service.
pub trait ChangeLog: Send + Sync {
    /// Records a change that is about to take effect. Returns the record's id.
    fn record(&self, ctx: &ChangeCtx, change: &Change) -> Result<i64>;
    /// Drops the record of a write that did not happen.
    fn retract(&self, id: i64);
    /// The context for an operation that changes several targets, so that they belong to one
    /// request. A context that already has a request is returned as it is.
    fn group(&self, ctx: &ChangeCtx) -> Result<ChangeCtx> {
        Ok(ctx.clone())
    }
}

/// Keeps nothing; ids still increase.
#[derive(Debug, Default)]
pub struct NoLog(AtomicI64);

impl ChangeLog for NoLog {
    fn record(&self, _ctx: &ChangeCtx, _change: &Change) -> Result<i64> {
        Ok(self.0.fetch_add(1, Ordering::Relaxed) + 1)
    }

    fn retract(&self, _id: i64) {}
}
