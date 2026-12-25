//! What a request is, as it is saved, shown to the window and handed over.

use envoy_digest::Origin;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use agent_kit::connect::protocol::{Progress, State};

/// What the queue is asking the owner for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionKind {
    /// Something missing, in the owner's words.
    Fact,
    /// One of the offered options (other words are accepted too).
    Choice,
    /// Yes or no before something destructive. Only the owner can answer it.
    Approval,
}

/// A question a [`crate::Worker`] wants answered before it can go on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    pub kind: QuestionKind,
    /// Shown to the owner; for an approval it says exactly what is affected.
    pub text: String,
    #[serde(default)]
    pub options: Vec<String>,
    /// The worker's own note, such as the call a yes approves. The queue only keeps it.
    #[serde(default)]
    pub data: Value,
}

/// A question of a request, open or answered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    /// Unique within its request: `q1`, `q2` and so on.
    pub id: String,
    pub kind: QuestionKind,
    pub text: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub data: Value,
    /// `None` while open. An approval holds `yes` or `no`. A question the request was run past
    /// without an answer (a follow-up to a stopped one) holds an empty text and no `answered_by`, so
    /// only `yes` approves.
    #[serde(default)]
    pub answer: Option<String>,
    /// Who answered. Only an answer by the owner counts as the owner's own words.
    #[serde(default)]
    pub answered_by: Option<Origin>,
}

/// Why a request stopped before it finished.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failure {
    /// Stable, for callers to branch on. The queue itself uses `cancelled` and `closed`.
    pub kind: String,
    /// For the owner. Never holds request text.
    pub message: String,
}

impl Failure {
    pub fn new(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self { kind: kind.into(), message: message.into() }
    }
}

/// One tool call of the transcript, saved before it runs so that a call cut off by a closed app is
/// known as such.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: u32,
    pub name: String,
    pub args: Value,
    /// `None` while the call runs, and for good when Envoy closed during it: it may or may not have
    /// taken effect.
    pub result: Option<String>,
    pub is_error: bool,
    /// How many follow-ups had been said when the run that made the call started.
    #[serde(default)]
    pub follow_ups: usize,
}

/// Something said about a request after it was handed over ("drop the third one").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowUp {
    pub text: String,
    /// The owner's own words.
    pub user_words: String,
    pub origin: Origin,
    pub at: String,
}

/// A request as it is saved, transcript included. A worker reads it; the window gets
/// [`RequestView`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub id: i64,
    /// The instruction as the Assistant gets it.
    pub text: String,
    /// The owner's own words; the same as `text` when typed in Envoy.
    pub user_words: String,
    /// Who handed it over.
    pub origin: Origin,
    /// Extra context from the caller.
    #[serde(default)]
    pub background: Option<String>,
    /// A model preset for this request only.
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub follow_ups: Vec<FollowUp>,
    pub state: State,
    /// Short lines saying what was done, oldest first.
    #[serde(default)]
    pub progress: Vec<String>,
    #[serde(default)]
    pub summary: Option<String>,
    /// The reply, when the request was a question.
    #[serde(default)]
    pub answer: Option<String>,
    #[serde(default)]
    pub questions: Vec<Question>,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub error: Option<Failure>,
    /// The request in the record of changes (`history.db`) that groups what this one changed. Set
    /// when the request is first taken up.
    #[serde(default)]
    pub journal: Option<i64>,
    /// RFC 3339, UTC.
    pub created: String,
    pub updated: String,
}

impl Request {
    /// The question waiting for an answer.
    pub fn open_question(&self) -> Option<&Question> {
        matches!(self.state, State::NeedsAnswer | State::NeedsApproval)
            .then(|| self.questions.iter().rev().find(|q| q.answer.is_none()))
            .flatten()
    }
}

/// A request as the window shows it: no transcript.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestView {
    pub id: i64,
    pub text: String,
    pub user_words: String,
    pub origin: Origin,
    pub follow_ups: Vec<FollowUp>,
    pub state: State,
    pub progress: Vec<String>,
    /// Tool calls that finished.
    pub steps_done: usize,
    pub summary: Option<String>,
    pub answer: Option<String>,
    /// The open question or approval.
    pub question: Option<Question>,
    pub error: Option<Failure>,
    /// The id to give `History::undo_request` or `ChangeQuery::request`.
    pub journal: Option<i64>,
    /// Recorded changes made, how many of them were undone, and how many of the others were erased
    /// and so never can be.
    pub changes: usize,
    pub undone: usize,
    pub erased: usize,
    pub created: String,
    pub updated: String,
}

/// What a caller hands over.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NewRequest {
    pub text: String,
    /// `None` means `text` is the owner's own words; a caller that is not the owner gets none
    /// unless it passes them.
    pub user_words: Option<String>,
    pub origin: Origin,
    pub background: Option<String>,
    pub preset: Option<String>,
    /// Start by waiting for this question or approval instead of by waiting in line, for an action
    /// that was asked for directly and needs the owner's yes. Set by the program, never read from a
    /// caller's input.
    #[serde(skip)]
    pub ask: Option<Ask>,
}

impl Default for NewRequest {
    fn default() -> Self {
        Self { text: String::new(), user_words: None, origin: Origin::Owner, background: None, preset: None, ask: None }
    }
}
