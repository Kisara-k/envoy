//! The saved queue. One request is worked on at a time; one that waits for an answer or an approval
//! does not hold up the next; a request working when Envoy closed is stopped and can be resumed.
//!
//! | From | To | By |
//! |---|---|---|
//! | (new) | `waiting`, or `needs_answer`, `needs_approval` | [`Assist::submit`] |
//! | `waiting` | `working` | [`Assist::run`], longest waiting first |
//! | `working` | `done`, `needs_answer`, `needs_approval`, `stopped` | what the [`Worker`] returns |
//! | `working` | `waiting` | finished, with a follow-up that arrived meanwhile |
//! | `working` | `stopped` | [`Assist::cancel`], or Envoy closed (seen at the next [`Assist::open`]) |
//! | `needs_answer`, `needs_approval` | `waiting` | [`Assist::answer`] |
//! | `waiting`, `needs_answer`, `needs_approval` | `stopped` | [`Assist::cancel`] |
//! | `stopped` | `waiting` | [`Assist::resume`] |
//! | `done`, `stopped` | `waiting` | [`Assist::follow_up`] |

mod error;
mod model;
mod store;
mod worker;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use envoy_digest::Origin;
use envoy_digest::history::{History, RequestEntry};
use tokio::sync::{Notify, watch};
use tokio_util::sync::CancellationToken;

pub use error::{Error, Result};
pub use model::*;
pub use worker::{Job, Outcome, Worker};

use store::{Store, now};

/// The longest [`Assist::progress`] waits.
const MAX_WAIT: Duration = Duration::from_secs(25);
/// How long the runner rests after the saved requests could not be read.
const RETRY: Duration = Duration::from_secs(5);

/// What the queue needs.
pub struct AssistConfig {
    /// The data folder; `requests.db` is kept there.
    pub data_dir: PathBuf,
    pub worker: Arc<dyn Worker>,
    /// The record of changes the service writes into.
    pub history: Arc<History>,
    /// Told the id of every request that changed, from any thread and with no lock held.
    pub changed: Arc<dyn Fn(i64) + Send + Sync>,
}

struct Inner {
    store: Store,
    worker: Arc<dyn Worker>,
    history: Arc<History>,
    changed: Arc<dyn Fn(i64) + Send + Sync>,
    /// Counts changes, for long polls.
    version: watch::Sender<u64>,
    wake: Notify,
    /// The request being worked on and the switch that stops it.
    current: Mutex<Option<(i64, CancellationToken)>>,
    /// Held by `run`, so that there is one runner.
    runner: tokio::sync::Mutex<()>,
}

impl Inner {
    fn tell(&self, id: i64) {
        self.version.send_modify(|v| *v += 1);
        (self.changed)(id);
    }

    fn update<T>(&self, id: i64, change: impl FnOnce(&mut Request) -> Result<T>) -> Result<T> {
        let out = self.store.update(id, change)?;
        self.tell(id);
        Ok(out)
    }

    fn current(&self) -> MutexGuard<'_, Option<(i64, CancellationToken)>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Closes the request's entry in the record of changes to say how it ended.
    fn end_journal(&self, request: &Request) {
        let Some(journal) = request.journal else { return };
        let stopped = match request.state {
            State::Done => None,
            State::Stopped => Some(request.error.as_ref().map_or("Stopped", |e| e.message.as_str())),
            _ => return,
        };
        // The changes themselves are recorded already; only their heading would be out of date.
        let _ = self.history.end_request(journal, stopped);
    }

    fn stop(&self, id: i64, why: Failure) -> Result<()> {
        let request = self.update(id, |r| {
            r.state = State::Stopped;
            r.error = Some(why);
            Ok(r.clone())
        })?;
        self.end_journal(&request);
        Ok(())
    }
}

/// The queue of requests to the Assistant. Clones share it.
#[derive(Clone)]
pub struct Assist {
    inner: Arc<Inner>,
}

impl Assist {
    /// Opens the saved requests. One that was working when Envoy closed becomes `stopped`; waiting
    /// ones and open questions are as they were. Nothing runs until [`Assist::run`].
    pub fn open(config: AssistConfig) -> Result<Self> {
        let inner = Inner {
            store: Store::open(&config.data_dir.join("requests.db"))?,
            worker: config.worker,
            history: config.history,
            changed: config.changed,
            version: watch::Sender::new(0),
            wake: Notify::new(),
            current: Mutex::new(None),
            runner: tokio::sync::Mutex::new(()),
        };
        for request in inner.store.working()? {
            inner.stop(request.id, Failure::new("closed", "Envoy closed while this was being worked on."))?;
        }
        Ok(Self { inner: Arc::new(inner) })
    }

    /// Works through the queue. It never returns: spawn it once on the program's Tokio runtime.
    pub async fn run(&self) {
        let _one = self.inner.runner.lock().await;
        loop {
            match self.claim() {
                Ok(Some((job, seen))) => self.carry_out(job, seen).await,
                Ok(None) => self.inner.wake.notified().await,
                Err(_) => tokio::time::sleep(RETRY).await,
            }
        }
    }

    /// Takes up the request that has waited longest. Returns it with its number of follow-ups.
    fn claim(&self) -> Result<Option<(Job, usize)>> {
        let inner = &self.inner;
        // Held so that `cancel` sees the request either waiting or current.
        let mut current = inner.current();
        let Some(next) = inner.store.next_waiting()? else { return Ok(None) };
        let journal = match next.journal {
            Some(journal) => journal,
            None => {
                let origin = match next.origin {
                    Origin::Franziska => Origin::Franziska,
                    Origin::Owner | Origin::Assistant => Origin::Assistant,
                };
                match inner.history.begin_request(origin, &next.text) {
                    Ok(journal) => journal,
                    Err(e) => {
                        // Nothing is changed that could not be recorded.
                        drop(current);
                        inner.stop(next.id, Failure::new(e.kind(), e.to_string()))?;
                        return Err(e.into());
                    }
                }
            }
        };
        let request = inner.store.update(next.id, |r| {
            r.state = State::Working;
            r.error = None;
            r.journal = Some(journal);
            // A question the request moved past is closed, so that `resume` does not bring it back.
            for question in r.questions.iter_mut().filter(|q| q.answer.is_none()) {
                question.answer = Some(String::new());
            }
            Ok(r.clone())
        })?;
        let cancel = CancellationToken::new();
        *current = Some((request.id, cancel.clone()));
        drop(current);
        inner.tell(request.id);
        let job = Job::new(inner.clone(), &request, journal, cancel);
        Ok(Some((job, request.follow_ups.len())))
    }

    async fn carry_out(&self, job: Job, follow_ups_seen: usize) {
        let inner = &self.inner;
        let (id, cancel) = (job.id(), job.cancel().clone());
        let outcome = inner.worker.run(job).await;
        let settled = {
            let mut current = inner.current();
            *current = None;
            let stopped = cancel.is_cancelled();
            inner.store.update(id, |r| {
                settle(r, outcome, stopped, follow_ups_seen);
                Ok(r.clone())
            })
        };
        // A failed save leaves the request `working`; the next start shows it as stopped.
        if let Ok(request) = settled {
            inner.end_journal(&request);
            inner.tell(id);
        }
    }

    /// Saves a request and puts it in line, or at its question.
    pub fn submit(&self, new: NewRequest) -> Result<RequestView> {
        let text = new.text.trim().to_string();
        if text.is_empty() {
            return Err(Error::Invalid("Type what you want done."));
        }
        let user_words = new.user_words.unwrap_or_else(|| match new.origin {
            Origin::Owner => text.clone(),
            _ => String::new(),
        });
        let at = now();
        let mut request = Request {
            id: 0,
            text,
            user_words,
            origin: new.origin,
            background: new.background,
            preset: new.preset,
            follow_ups: Vec::new(),
            state: State::Waiting,
            progress: Vec::new(),
            summary: None,
            answer: None,
            questions: Vec::new(),
            steps: Vec::new(),
            error: None,
            journal: None,
            created: at.clone(),
            updated: at,
        };
        if let Some(ask) = new.ask {
            add_question(&mut request, ask);
        }
        let request = self.inner.store.insert(request)?;
        self.inner.tell(request.id);
        self.inner.wake.notify_one();
        self.view(request)
    }

    /// Says something more about a request. A finished or stopped one is taken up again; a working
    /// one is run again when it finishes.
    pub fn follow_up(&self, id: i64, text: &str, user_words: Option<&str>, origin: Origin) -> Result<RequestView> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Invalid("Type what you want done."));
        }
        let user_words = user_words.unwrap_or(if origin == Origin::Owner { text } else { "" });
        let follow_up = FollowUp { text: text.to_string(), user_words: user_words.to_string(), origin, at: now() };
        let request = self.inner.update(id, |r| {
            r.follow_ups.push(follow_up);
            if matches!(r.state, State::Done | State::Stopped) {
                r.state = State::Waiting;
                r.error = None;
            }
            Ok(r.clone())
        })?;
        self.inner.wake.notify_one();
        self.view(request)
    }

    /// Answers the open question and puts the request back in line. An approval takes `yes` or `no`
    /// and only from the owner.
    pub fn answer(&self, id: i64, question_id: &str, text: &str, by: Origin) -> Result<RequestView> {
        let text = text.trim();
        let request = self.inner.update(id, |r| {
            let open = r.open_question().filter(|q| q.id == question_id);
            let kind = open.ok_or(Error::Invalid("That question is no longer open."))?.kind;
            let answer = if kind == QuestionKind::Approval {
                if by != Origin::Owner {
                    return Err(Error::NotAllowed("Only you can approve this, in Envoy."));
                }
                match text.to_ascii_lowercase().as_str() {
                    yes_or_no @ ("yes" | "no") => yes_or_no.to_string(),
                    _ => return Err(Error::Invalid("Answer yes or no.")),
                }
            } else if text.is_empty() {
                return Err(Error::Invalid("Type an answer."));
            } else {
                text.to_string()
            };
            if let Some(q) = r.questions.iter_mut().find(|q| q.id == question_id) {
                q.answer = Some(answer);
                q.answered_by = Some(by);
            }
            r.state = State::Waiting;
            Ok(r.clone())
        })?;
        self.inner.wake.notify_one();
        self.view(request)
    }

    /// Stops a request. A working one stops after its current tool call, so it can still read as
    /// `working` when this returns. A finished or stopped one is left as it is. What it changed stays.
    pub fn cancel(&self, id: i64) -> Result<RequestView> {
        // Held so that the runner cannot take the request up meanwhile.
        let current = self.inner.current();
        if let Some((_, cancel)) = current.as_ref().filter(|(working, _)| *working == id) {
            cancel.cancel();
        } else {
            let state = self.inner.store.get(id)?.state;
            if matches!(state, State::Waiting | State::NeedsAnswer | State::NeedsApproval) {
                let request = self.inner.store.update(id, |r| {
                    r.state = State::Stopped;
                    r.error = Some(cancelled());
                    Ok(r.clone())
                })?;
                drop(current);
                self.inner.end_journal(&request);
                self.inner.tell(id);
                return self.view(request);
            }
        }
        drop(current);
        self.get(id)
    }

    /// Continues a stopped request. Its transcript tells the worker what was already done.
    pub fn resume(&self, id: i64) -> Result<RequestView> {
        let request = self.inner.update(id, |r| {
            if r.state != State::Stopped {
                return Err(Error::Invalid("Only a stopped request can be continued."));
            }
            // A request stopped at its question goes back to it.
            r.state = match r.questions.iter().rev().find(|q| q.answer.is_none()) {
                Some(q) => waiting_for(q.kind),
                None => State::Waiting,
            };
            r.error = None;
            Ok(r.clone())
        })?;
        self.inner.wake.notify_one();
        self.view(request)
    }

    pub fn get(&self, id: i64) -> Result<RequestView> {
        let request = self.inner.store.get(id)?;
        self.view(request)
    }

    /// Newest first.
    pub fn list(&self, limit: usize) -> Result<Vec<RequestView>> {
        self.views(self.inner.store.list(limit)?)
    }

    /// The `progress` shape of `agent-kit` INTERFACES 4.4. With `wait`, a waiting or working request
    /// is answered when its state changes, or after `wait` (at most 25 seconds). An approval is not
    /// included: it is answered in Envoy only.
    pub async fn progress(&self, id: i64, wait: Option<Duration>) -> Result<Progress> {
        let mut changes = self.inner.version.subscribe();
        let mut request = self.inner.store.get(id)?;
        let first = request.state;
        if let Some(wait) = wait
            && matches!(first, State::Waiting | State::Working)
        {
            let moved = async {
                while changes.changed().await.is_ok() {
                    request = self.inner.store.get(id)?;
                    if request.state != first {
                        break;
                    }
                }
                Ok::<_, Error>(())
            };
            if let Ok(result) = tokio::time::timeout(wait.min(MAX_WAIT), moved).await {
                result?;
            } else {
                request = self.inner.store.get(id)?;
            }
        }
        let changes = match request.journal {
            Some(journal) => self.entries()?.iter().find(|e| e.id == journal).map_or(0, |e| e.changes),
            None => 0,
        };
        Ok(progress_of(request, changes))
    }

    fn entries(&self) -> Result<Vec<RequestEntry>> {
        Ok(self.inner.history.requests(usize::MAX)?)
    }

    fn view(&self, request: Request) -> Result<RequestView> {
        let mut views = self.views(vec![request])?;
        views.pop().ok_or(Error::NotFound)
    }

    fn views(&self, requests: Vec<Request>) -> Result<Vec<RequestView>> {
        let entries = self.entries()?;
        Ok(requests
            .into_iter()
            .map(|r| {
                let entry = entries.iter().find(|e| Some(e.id) == r.journal);
                RequestView {
                    question: r.open_question().cloned(),
                    steps_done: r.steps.iter().filter(|s| s.result.is_some()).count(),
                    changes: entry.map_or(0, |e| e.changes),
                    undone: entry.map_or(0, |e| e.undone),
                    erased: entry.map_or(0, |e| e.erased),
                    id: r.id,
                    text: r.text,
                    user_words: r.user_words,
                    origin: r.origin,
                    follow_ups: r.follow_ups,
                    state: r.state,
                    progress: r.progress,
                    summary: r.summary,
                    answer: r.answer,
                    error: r.error,
                    journal: r.journal,
                    created: r.created,
                    updated: r.updated,
                }
            })
            .collect())
    }
}

fn cancelled() -> Failure {
    Failure::new("cancelled", "You stopped it.")
}

fn waiting_for(kind: QuestionKind) -> State {
    if kind == QuestionKind::Approval { State::NeedsApproval } else { State::NeedsAnswer }
}

fn add_question(request: &mut Request, ask: Ask) {
    request.state = waiting_for(ask.kind);
    request.questions.push(Question {
        id: format!("q{}", request.questions.len() + 1),
        kind: ask.kind,
        text: ask.text,
        options: ask.options,
        data: ask.data,
        answer: None,
        answered_by: None,
    });
}

/// Puts what the worker returned on the request.
fn settle(request: &mut Request, outcome: Outcome, stopped: bool, follow_ups_seen: usize) {
    let followed_up = request.follow_ups.len() > follow_ups_seen;
    match outcome {
        Outcome::Done { summary, answer } => {
            request.summary = Some(summary);
            request.answer = answer;
            request.state = if followed_up { State::Waiting } else { State::Done };
        }
        Outcome::Ask(ask) if !stopped => add_question(request, ask),
        Outcome::Failed(failure) if !stopped => {
            request.state = State::Stopped;
            request.error = Some(failure);
        }
        Outcome::Ask(_) | Outcome::Failed(_) => {}
    }
    // The owner's stop wins over whatever came back.
    if stopped {
        request.state = State::Stopped;
        request.error = Some(cancelled());
    }
}

fn progress_of(request: Request, changes: usize) -> Progress {
    use agent_kit::connect::protocol;

    let question = request.open_question().and_then(|q| {
        let kind = match q.kind {
            QuestionKind::Fact => protocol::QuestionKind::Fact,
            QuestionKind::Choice => protocol::QuestionKind::Choice,
            QuestionKind::Approval => return None,
        };
        Some(protocol::Question { id: q.id.clone(), text: q.text.clone(), kind, options: q.options.clone() })
    });
    let latest = request.progress.last().cloned();
    let summary = match request.state {
        State::Waiting => "Waiting in line.".to_string(),
        State::Working => latest.unwrap_or_else(|| "Working.".to_string()),
        State::NeedsAnswer => "Waiting for an answer.".to_string(),
        State::NeedsApproval => "Waiting for approval in Envoy.".to_string(),
        State::ReviewReady | State::Done => request.summary.unwrap_or_default(),
        State::Stopped => request.error.as_ref().map(|e| e.message.clone()).unwrap_or_default(),
    };
    Progress {
        request_id: request.id.to_string(),
        state: request.state,
        summary,
        result: request.answer.filter(|_| request.state == State::Done),
        files: Vec::new(),
        question,
        review_id: None,
        changes,
        error: request.error.map(|e| protocol::ErrorBody { kind: e.kind, message: e.message }),
    }
}
