//! The seam between the queue and whatever carries a request out.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

use envoy_digest::{ChangeCtx, Origin};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

use super::Inner;
use super::error::Result;
use super::model::{Ask, Failure, Request, Step};

/// How a stretch of work on a request ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Finished.
    Done {
        /// A short line saying what was done.
        summary: String,
        /// The reply, when the request was a question.
        answer: Option<String>,
    },
    /// Cannot go on without the owner. The queue takes the next request and runs this one again,
    /// from a new [`Job`], once it is answered.
    Ask(Ask),
    /// Stopped early: a model failed, a limit was reached. What was changed stays.
    Failed(Failure),
}

/// Carries requests out, one at a time.
///
/// `run` is stateless between calls: after an answer, a follow-up or a resume it is called again,
/// and takes what was said and done before from [`Job::request`], read once at the start (a
/// follow-up that arrives later gets a run of its own). When [`Job::cancel`] fires it
/// finishes the tool call it is in, starts no new one and returns; the queue never drops the
/// future to stop it.
#[async_trait::async_trait]
pub trait Worker: Send + Sync {
    async fn run(&self, job: Job) -> Outcome;
}

/// One run of one request. Clones share the same run, so a tool host can own one.
#[derive(Clone)]
pub struct Job {
    queue: Arc<Inner>,
    id: i64,
    ctx: ChangeCtx,
    cancel: CancellationToken,
    /// The steps saved before this run started, and those already handed out by `replay`.
    earlier: Arc<Vec<Step>>,
    /// The follow-ups said before this run started.
    follow_ups: usize,
    replayed: Arc<Mutex<HashSet<u32>>>,
}

impl Job {
    pub(super) fn new(queue: Arc<Inner>, request: &Request, journal: i64, cancel: CancellationToken) -> Self {
        let origin = match request.origin {
            agent @ Origin::Agent(_) => agent,
            Origin::Owner | Origin::Assistant => Origin::Assistant,
        };
        Self {
            queue,
            id: request.id,
            ctx: ChangeCtx { request: Some(journal), origin, label: request.text.clone() },
            cancel,
            earlier: Arc::new(request.steps.clone()),
            follow_ups: request.follow_ups.len(),
            replayed: Arc::default(),
        }
    }

    pub fn id(&self) -> i64 {
        self.id
    }

    /// The request as it is saved now, with its follow-ups, questions and transcript.
    pub fn request(&self) -> Result<Request> {
        self.queue.store.get(self.id)
    }

    /// The context every change of this request is made with, so that the record of changes keeps
    /// them together. Its origin is the Assistant, or a connected agent for a request it handed over.
    pub fn change_ctx(&self) -> &ChangeCtx {
        &self.ctx
    }

    /// Fires when the owner stops the request. Hand a clone to the model run.
    pub fn cancel(&self) -> &CancellationToken {
        &self.cancel
    }

    /// Adds a short line for the owner saying what was done.
    pub fn note(&self, line: &str) -> Result<()> {
        self.queue.update(self.id, |r| {
            r.progress.push(line.to_string());
            Ok(())
        })
    }

    /// Saves a tool call before it runs. Returns the id to give [`Job::end_step`].
    pub fn begin_step(&self, name: &str, args: &Value) -> Result<u32> {
        self.queue.update(self.id, |r| {
            let id = r.steps.last().map_or(1, |s| s.id + 1);
            r.steps.push(Step {
                id,
                name: name.to_string(),
                args: args.clone(),
                result: None,
                is_error: false,
                follow_ups: self.follow_ups,
            });
            Ok(id)
        })
    }

    /// Saves what a tool call returned.
    pub fn end_step(&self, step: u32, result: &str, is_error: bool) -> Result<()> {
        self.queue.update(self.id, |r| {
            if let Some(s) = r.steps.iter_mut().find(|s| s.id == step) {
                s.result = Some(result.to_string());
                s.is_error = is_error;
            }
            Ok(())
        })
    }

    /// The saved result of the same call made successfully in an earlier run that this one resumes
    /// (after a stop or an answer). A tool that changes something returns it instead of doing the
    /// change again. Each earlier call is handed out once per run. A run that takes up a follow-up
    /// said since that call gets none: repeating the call may be what was asked.
    pub fn replay(&self, name: &str, args: &Value) -> Option<String> {
        let mut replayed = self.replayed.lock().unwrap_or_else(PoisonError::into_inner);
        let step = self.earlier.iter().find(|s| {
            s.follow_ups == self.follow_ups
                && s.name == name
                && s.args == *args
                && !s.is_error
                && s.result.is_some()
                && !replayed.contains(&s.id)
        })?;
        replayed.insert(step.id);
        step.result.clone()
    }
}
