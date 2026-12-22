//! Commands for requests to the Assistant and for the record of changes. Each maps onto one
//! operation of `envoy_assist::Assist` or `History`; `src/core/api.ts` mirrors this file by hand,
//! so change both together. Request texts are never logged.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use envoy_assist::{
    Assist, AssistConfig, Failure, Job, NewRequest, Outcome, RequestView, State as RequestState, Worker,
};
use envoy_digest::history::{ChangeEntry, ChangeQuery, Conflict, History, Keep, ProfileVersion, Undone};
use envoy_digest::{DigestService, Error, Origin};
use tauri::{AppHandle, Emitter, State};

type Queue<'a> = State<'a, Assist>;
type Service<'a> = State<'a, Arc<DigestService>>;
type Record<'a> = State<'a, Arc<History>>;
type Result<T> = std::result::Result<T, envoy_assist::Error>;
type RecordResult<T> = std::result::Result<T, Error>;

/// The event that says a request changed; its payload is the request's id.
pub const REQUESTS_EVENT: &str = "envoy://requests";

/// What carries requests out. THE ONE PLACE TO CHANGE when the Assistant is merged: replace this
/// body with the real worker over `digest`, and delete `NotBuilt`.
fn assistant_worker(_digest: Arc<DigestService>) -> Arc<dyn Worker> {
    Arc::new(NotBuilt)
}

/// Stands in until the Assistant exists: every request ends stopped, saying so.
struct NotBuilt;

impl Worker for NotBuilt {
    // The signature `async_trait` gives the trait, written out so that the shell needs no macro.
    fn run<'a, 'b>(&'a self, _job: Job) -> Pin<Box<dyn Future<Output = Outcome> + Send + 'b>>
    where
        'a: 'b,
        Self: 'b,
    {
        Box::pin(async { Outcome::Failed(Failure::new("not_built", "The Assistant is not built in yet.")) })
    }
}

/// Opens the saved requests and starts working through them. Every change to one is told to the
/// window.
pub fn start(app: &AppHandle, data_dir: PathBuf, digest: Arc<DigestService>, history: Arc<History>) -> Result<Assist> {
    let app = app.clone();
    let assist = Assist::open(AssistConfig {
        data_dir,
        worker: assistant_worker(digest),
        history,
        changed: Arc::new(move |id| {
            let _ = app.emit(REQUESTS_EVENT, id);
        }),
    })?;
    let runner = assist.clone();
    tauri::async_runtime::spawn(async move { runner.run().await });
    Ok(assist)
}

#[tauri::command]
pub fn assist_requests(assist: Queue<'_>, limit: usize) -> Result<Vec<RequestView>> {
    assist.list(limit)
}

#[tauri::command]
pub fn assist_submit(assist: Queue<'_>, text: String) -> Result<RequestView> {
    assist.submit(NewRequest { text, ..NewRequest::default() })
}

#[tauri::command]
pub fn assist_follow_up(assist: Queue<'_>, id: i64, text: String) -> Result<RequestView> {
    assist.follow_up(id, &text, None, Origin::Owner)
}

#[tauri::command]
pub fn assist_answer(assist: Queue<'_>, id: i64, question_id: String, text: String) -> Result<RequestView> {
    assist.answer(id, &question_id, &text, Origin::Owner)
}

#[tauri::command]
pub fn assist_cancel(assist: Queue<'_>, id: i64) -> Result<RequestView> {
    assist.cancel(id)
}

#[tauri::command]
pub fn assist_resume(assist: Queue<'_>, id: i64) -> Result<RequestView> {
    assist.resume(id)
}

#[tauri::command]
pub fn history_changes(
    history: Record<'_>,
    service: Service<'_>,
    query: ChangeQuery,
) -> RecordResult<Vec<ChangeEntry>> {
    history.changes(&service, &query)
}

#[tauri::command]
pub fn history_profile_versions(history: Record<'_>) -> RecordResult<Vec<ProfileVersion>> {
    history.profile_versions()
}

#[tauri::command]
pub fn history_undo_change(history: Record<'_>, service: Service<'_>, id: i64) -> RecordResult<Undone> {
    history.undo_change(&service, Origin::Owner, id)
}

#[tauri::command]
pub fn history_undo_some(history: Record<'_>, service: Service<'_>, ids: Vec<i64>) -> RecordResult<Undone> {
    history.undo_some(&service, Origin::Owner, &ids)
}

#[tauri::command]
pub fn history_undo_request(
    assist: Queue<'_>,
    history: Record<'_>,
    service: Service<'_>,
    request: i64,
) -> RecordResult<Undone> {
    let requests = assist.list(usize::MAX).map_err(|e| Error::Other(e.to_string()))?;
    // More changes may still come, so "everything it did" is not known yet.
    if requests.iter().any(|r| r.journal == Some(request) && r.state == RequestState::Working) {
        return Err(Error::Other(
            "This request is still being worked on. Stop it, or undo it once it has finished.".into(),
        ));
    }
    history.undo_request(&service, Origin::Owner, request)
}

/// Settles one conflict an undo returned: `keep` is `current` or `wanted`.
#[tauri::command]
pub fn history_resolve(
    history: Record<'_>,
    service: Service<'_>,
    conflict: Conflict,
    keep: String,
) -> RecordResult<Vec<String>> {
    let keep = match keep.as_str() {
        "current" => Keep::Current,
        "wanted" => Keep::Wanted,
        _ => return Err(Error::Other("Choose which of the two to keep.".into())),
    };
    history.resolve(&service, Origin::Owner, &conflict, keep)
}

#[tauri::command]
pub fn history_restore_profile(history: Record<'_>, service: Service<'_>, change: i64) -> RecordResult<Undone> {
    history.restore_profile(&service, Origin::Owner, change)
}

#[tauri::command]
pub fn history_erase(history: Record<'_>, change: i64, confirmed: bool) -> RecordResult<()> {
    history.erase(change, confirmed)
}
