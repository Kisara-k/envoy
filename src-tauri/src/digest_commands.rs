//! Commands for everything that is not mail. Each maps onto one `DigestService` operation;
//! `src/core/api.ts` mirrors this file by hand, so change both together.

use std::sync::Arc;

use envoy_digest::{
    Brief, BriefRef, DigestService, Error, Item, ItemFilter, KeyName, KeyStatus, Mark, OppStatus, Overview, RunReport,
    RunStatus, RunWhat, Settings, Source, Trial,
};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_autostart::ManagerExt;

type Service<'a> = State<'a, Arc<DigestService>>;
type Result<T> = std::result::Result<T, Error>;

/// The event the window listens to for the progress of a run.
pub const RUN_EVENT: &str = "envoy://run";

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
pub fn mark_item(service: Service<'_>, id: i64, mark: Mark) -> Result<()> {
    service.mark_item(id, mark)
}

#[tauri::command]
pub fn set_important(service: Service<'_>, id: i64, important: Option<bool>) -> Result<()> {
    service.set_important(id, important)
}

#[tauri::command]
pub fn set_opportunity_status(service: Service<'_>, id: i64, status: Option<OppStatus>) -> Result<()> {
    service.set_opportunity_status(id, status)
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
    service.save_source(&source)
}

#[tauri::command]
pub fn delete_source(service: Service<'_>, id: i64) -> Result<()> {
    service.delete_source(id)
}

#[tauri::command]
pub async fn try_source(service: Service<'_>, source: Source) -> Result<Trial> {
    service.try_source(&source).await
}

#[tauri::command]
pub fn get_settings(service: Service<'_>) -> Result<Settings> {
    service.settings()
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    service: Service<'_>,
    mail: State<'_, Arc<envoy_mail::MailService>>,
    link: State<'_, Arc<envoy_whatsapp::Link>>,
    settings: Settings,
) -> Result<Settings> {
    service.save_settings(&settings)?;
    let saved = service.settings()?;
    // Read-only mode is enforced by the mail service and the WhatsApp link themselves.
    mail.set_read_only(saved.read_only);
    link.set_read_only(saved.read_only);
    // Starting with Windows is the operating system's setting; keep it in step with ours.
    let launcher = app.autolaunch();
    let _ = if saved.autostart { launcher.enable() } else { launcher.disable() };
    Ok(saved)
}

#[tauri::command]
pub fn key_status(service: Service<'_>) -> Result<KeyStatus> {
    service.key_status()
}

#[tauri::command]
pub fn set_key(service: Service<'_>, name: KeyName, value: String) -> Result<()> {
    service.set_key(name, &value)
}
