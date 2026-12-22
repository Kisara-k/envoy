//! Commands for everything that is not mail. Each maps onto one `DigestService` operation;
//! `src/core/api.ts` mirrors this file by hand, so change both together.

use std::sync::Arc;

use envoy_digest::{
    Brief, BriefRef, ChangeCtx, DigestService, Error, Item, ItemFilter, KeyName, KeyStatus, ListName, Mark, OppStatus,
    Overview, RunReport, RunStatus, RunWhat, Settings, SettingsPatch, Source, SourceNoise, Trial, ViewFilter, ViewList,
};
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};

type Service<'a> = State<'a, Arc<DigestService>>;
type Result<T> = std::result::Result<T, Error>;

/// The event the window listens to for the progress of a run.
pub const RUN_EVENT: &str = "envoy://run";
/// The event that says what is no longer as it was; its payload is a list of `Changed`.
pub const DATA_EVENT: &str = "envoy://data-changed";

pub fn announce(app: &AppHandle) -> impl Fn(&RunStatus) + Send + Sync + use<> {
    let app = app.clone();
    move |status| {
        let _ = app.emit(RUN_EVENT, status);
    }
}

#[tauri::command]
pub fn overview(service: Service<'_>) -> Result<Overview> {
    service.overview()
}

#[tauri::command]
pub fn list_briefs(service: Service<'_>) -> Result<Vec<BriefRef>> {
    service.list_briefs()
}

#[tauri::command]
pub fn get_brief(service: Service<'_>, id: i64) -> Result<Brief> {
    service.get_brief(id)
}

#[tauri::command]
pub fn brief_markdown(service: Service<'_>, id: i64) -> Result<String> {
    service.brief_markdown(id)
}

#[tauri::command]
pub async fn run_now(app: AppHandle, service: Service<'_>, what: RunWhat) -> Result<RunReport> {
    service.run(what, &announce(&app)).await
}

#[tauri::command]
pub fn run_status(service: Service<'_>) -> RunStatus {
    service.status()
}

#[tauri::command]
pub fn list_items(service: Service<'_>, filter: ItemFilter) -> Result<Vec<Item>> {
    service.list_items(&filter)
}

#[tauri::command]
pub fn view_filter(service: Service<'_>, name: ListName) -> Result<Option<ViewFilter>> {
    service.view_filter(name)
}

#[tauri::command]
pub fn set_view(service: Service<'_>, name: ListName, filter: Option<ViewFilter>) -> Result<Option<ViewFilter>> {
    let label = if filter.is_some() { "Filtered a view" } else { "Cleared a view's filter" };
    service.set_view(name, filter.as_ref(), &ChangeCtx::owner(label))
}

/// A view's list under its saved filter. Async: a condition in free words asks a model.
#[tauri::command]
pub async fn view(service: Service<'_>, name: ListName, list: ItemFilter) -> Result<ViewList> {
    service.view(name, &list).await
}

#[tauri::command]
pub fn source_noise(service: Service<'_>) -> Result<Vec<SourceNoise>> {
    service.source_noise()
}

#[tauri::command]
pub fn mark_item(service: Service<'_>, id: i64, mark: Mark) -> Result<()> {
    service.mark_item(id, mark, &ChangeCtx::owner("Marked a story"))
}

#[tauri::command]
pub fn set_important(service: Service<'_>, id: i64, important: Option<bool>) -> Result<()> {
    service.set_important(id, important, &ChangeCtx::owner("Marked a message's importance"))
}

#[tauri::command]
pub fn set_opportunity_status(service: Service<'_>, id: i64, status: Option<OppStatus>) -> Result<()> {
    service.set_opportunity_status(id, status, &ChangeCtx::owner("Set an opportunity's status"))
}

#[tauri::command]
pub fn list_sources(service: Service<'_>) -> Result<Vec<Source>> {
    service.list_sources()
}

#[tauri::command]
pub fn starter_sources(service: Service<'_>) -> Result<Vec<Source>> {
    service.starter_sources()
}

#[tauri::command]
pub fn save_source(service: Service<'_>, source: Source) -> Result<Source> {
    let label = if source.id == 0 { "Added a source" } else { "Changed a source" };
    service.save_source(&source, &ChangeCtx::owner(label))
}

#[tauri::command]
pub fn delete_source(service: Service<'_>, id: i64) -> Result<()> {
    service.delete_source(id, &ChangeCtx::owner("Removed a source"))
}

#[tauri::command]
pub async fn try_source(service: Service<'_>, source: Source) -> Result<Trial> {
    service.try_source(&source).await
}

#[tauri::command]
pub fn get_settings(service: Service<'_>) -> Result<Settings> {
    service.settings()
}

/// Saves the fields given, never the whole object, so that a change made elsewhere stays.
#[tauri::command]
pub fn save_settings(service: Service<'_>, patch: SettingsPatch) -> Result<Settings> {
    service.set_settings(&patch, &ChangeCtx::owner("Changed settings"))
}

#[tauri::command]
pub fn key_status(service: Service<'_>) -> Result<KeyStatus> {
    service.key_status()
}

#[tauri::command]
pub fn set_key(service: Service<'_>, name: KeyName, value: String) -> Result<()> {
    service.set_key(name, &value)
}

/// The Models page: providers, presets and which preset each of Envoy's tasks uses.
#[tauri::command]
pub async fn models_ui(service: Service<'_>, cmd: String, args: Value) -> Result<Value> {
    service.models_ui(&cmd, args).await
}
