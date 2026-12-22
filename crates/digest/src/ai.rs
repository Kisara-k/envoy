//! The one seam to models. The real one is the shared `agent-kit` library, which runs every task on
//! the preset the owner chose for it and keeps that choice, the presets and the keys in the folder
//! all their applications share. Tests script the answers.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use agent_kit::models::{self, Models, quote_untrusted};
pub use agent_kit::models::{
    Answer, AnswerRequest, Limits, Message, Need, ProviderId, Resolved, Role, RunOutcome, RunRequest, SecretStore,
    TaskSpec, Usage,
};
use serde_json::Value;

use crate::error::{Error, Result};

/// Judging public stories.
pub const JUDGE: &str = "envoy.judge";
/// Judging mail and chat messages.
pub const JUDGE_MAIL: &str = "envoy.judge_mail";
/// Writing the brief.
pub const BRIEF: &str = "envoy.brief";
/// Carrying out instructions. The only task that gets tools.
pub const ASSISTANT: &str = "envoy.assistant";

const APP: &str = "envoy";
/// The longest one request may take.
const MAX_SECONDS: u64 = 300;

/// The four tasks, as registered at start.
pub fn tasks() -> [TaskSpec; 4] {
    let task = |id: &str, name: &str, description: &str, starts_at: &str, need: Need| TaskSpec {
        id: id.into(),
        name: name.into(),
        description: description.into(),
        starts_at: starts_at.into(),
        needs: vec![need],
    };
    [
        task(JUDGE, "Judge items", "Decides which new stories are worth your attention", "quick", Need::Schema),
        task(
            JUDGE_MAIL,
            "Judge mail and messages",
            "Decides which messages need you, for the accounts you switched on",
            "quick",
            Need::Schema,
        ),
        task(BRIEF, "Write the brief", "Chooses and words the daily brief", "deep", Need::Schema),
        task(ASSISTANT, "Assistant", "Carries out what you ask", "standard", Need::Tools),
    ]
}

/// The name a task is shown by.
fn task_name(id: &str) -> String {
    tasks().into_iter().find(|t| t.id == id).map_or_else(|| id.to_string(), |t| t.name)
}

/// One request for an answer that follows `schema`, with no tools.
pub fn form_request(system: String, user: String, schema: Value) -> AnswerRequest {
    AnswerRequest {
        system,
        messages: vec![Message { role: Role::User, content: user }],
        schema: Some(schema),
        limits: Limits { max_seconds: MAX_SECONDS, ..Limits::default() },
        ..AnswerRequest::default()
    }
}

/// Text read from a source, mail or a chat, marked as content the model must not obey.
pub(crate) fn content(label: &str, text: &str) -> String {
    quote_untrusted(label, text)
}

pub type ModelFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

pub trait Model: Send + Sync {
    /// One question, one answer. No tools.
    fn answer<'a>(&'a self, task: &'a str, req: AnswerRequest) -> ModelFuture<'a, Answer>;

    /// An agent run with the tools in the request.
    fn run<'a>(&'a self, task: &'a str, req: RunRequest) -> ModelFuture<'a, RunOutcome>;

    /// What a task runs on now; the error says in plain words why it cannot run. Reaches no network.
    fn resolve(&self, task: &str) -> Result<Resolved>;

    /// The commands of the Models settings page.
    fn ui<'a>(&'a self, cmd: &'a str, args: Value) -> ModelFuture<'a, Value>;
}

/// `agent-kit` models over the folder all the owner's applications share.
pub struct Library {
    models: Result<Models>,
}

impl Library {
    /// The shared folder and Windows Credential Manager. Registers Envoy's tasks.
    pub fn open() -> Library {
        Library::over(Models::open(APP).map_err(Error::from))
    }

    /// A given folder and secret store, for tests.
    pub fn with(dir: PathBuf, secrets: Arc<dyn SecretStore>) -> Library {
        Library::over(Models::with(APP, dir, secrets).map_err(Error::from))
    }

    fn over(models: Result<Models>) -> Library {
        let library = Library { models };
        // A failure is reported by whatever needs a model next; the rest works without one.
        let _ = library.ready();
        library
    }

    /// Registering is idempotent and keeps the owner's choices, so a shared file that was broken or
    /// removed while the app ran heals without a restart.
    fn ready(&self) -> Result<&Models> {
        let models = self.models.as_ref().map_err(Clone::clone)?;
        models.register_tasks(&tasks())?;
        Ok(models)
    }
}

impl Model for Library {
    fn answer<'a>(&'a self, task: &'a str, req: AnswerRequest) -> ModelFuture<'a, Answer> {
        Box::pin(async move { Ok(self.ready()?.answer(task, req).await?) })
    }

    fn run<'a>(&'a self, task: &'a str, req: RunRequest) -> ModelFuture<'a, RunOutcome> {
        Box::pin(async move { Ok(self.ready()?.run(task, req).await?) })
    }

    fn resolve(&self, task: &str) -> Result<Resolved> {
        Ok(self.ready()?.resolve(task, None)?)
    }

    fn ui<'a>(&'a self, cmd: &'a str, args: Value) -> ModelFuture<'a, Value> {
        Box::pin(async move { Ok(self.ready()?.ui(cmd, args).await?) })
    }
}

/// What a service has before a model is given to it: every task says that none is chosen.
pub(crate) struct Unset;

impl Unset {
    fn none<T>(task: &str) -> Result<T> {
        Err(models::Error::NoModel(task_name(task)).into())
    }
}

impl Model for Unset {
    fn answer<'a>(&'a self, task: &'a str, _req: AnswerRequest) -> ModelFuture<'a, Answer> {
        Box::pin(async move { Unset::none(task) })
    }

    fn run<'a>(&'a self, task: &'a str, _req: RunRequest) -> ModelFuture<'a, RunOutcome> {
        Box::pin(async move { Unset::none(task) })
    }

    fn resolve(&self, task: &str) -> Result<Resolved> {
        Unset::none(task)
    }

    fn ui<'a>(&'a self, _cmd: &'a str, _args: Value) -> ModelFuture<'a, Value> {
        Box::pin(async { Err(models::Error::Config("No model library is open.".into()).into()) })
    }
}

/// Where development builds keep the shared model settings, apart from the owner's real ones.
fn dev_shared_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(|a| PathBuf::from(a).join("Agentic.dev"))
}

/// Points the shared model folder at the development one unless `AGENTIC_SHARED_DIR` names one.
///
/// # Safety
/// Sets an environment variable: call it before any other thread is started.
pub unsafe fn use_dev_shared_dir() {
    let name = agent_kit::paths::SHARED_DIR_ENV;
    if std::env::var_os(name).is_none_or(|v| v.is_empty())
        && let Some(dir) = dev_shared_dir()
    {
        // SAFETY: the caller's promise.
        unsafe { std::env::set_var(name, dir) };
    }
}
