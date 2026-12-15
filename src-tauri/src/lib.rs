//! The desktop shell: a window, a tray icon and a clock over `envoy-mail` and `envoy-digest`.
//! No mail or digest logic lives here.

mod commands;
mod digest_commands;

use std::sync::Arc;
use std::time::Duration;

use envoy_digest::DigestService;
use envoy_mail::{Config, Endpoints, KeyringStore, MailService, paths};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_notification::NotificationExt;

/// Debug builds keep their own data folder and credentials, apart from the real ones.
const DEV: bool = cfg!(debug_assertions);
/// Given by the autostart entry, so that starting with Windows does not put a window on screen.
const HIDDEN: &str = "--hidden";

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Once a minute, runs whatever the schedule says is due, and says so when a brief is ready.
fn keep_time(app: AppHandle, digest: Arc<DigestService>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(15)).await;
        loop {
            let report = digest.run_if_due(&digest_commands::announce(&app)).await;
            if let Ok(Some(report)) = report
                && report.brief_made
                && digest.settings().is_ok_and(|s| s.notify)
                && let Ok(overview) = digest.overview()
                && let Some(brief) = overview.brief
            {
                let _ = app.notification().builder().title("Your brief is ready").body(brief.headline).show();
            }
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![HIDDEN])))
        .setup(|app| {
            let (app_name, secret_service) = envoy_digest::names(DEV);
            let data_dir = paths::data_dir(app_name);
            let secrets = Arc::new(KeyringStore::new(secret_service));
            let mail = Arc::new(MailService::open(Config {
                data_dir: data_dir.clone(),
                endpoints: Endpoints::default(),
                secrets: secrets.clone(),
            })?);
            let digest = Arc::new(DigestService::open(envoy_digest::Config {
                data_dir,
                endpoints: envoy_digest::Endpoints::default(),
                secrets,
                mail: mail.clone(),
            })?);
            app.manage(mail);
            app.manage(digest.clone());

            let open = MenuItem::with_id(app, "open", "Open Envoy", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let mut tray = TrayIconBuilder::new()
                .tooltip("Envoy")
                .menu(&Menu::with_items(app, &[&open, &quit])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left, button_state: MouseButtonState::Up, ..
                    } = event
                    {
                        show(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            if std::env::args().any(|a| a == HIDDEN)
                && let Some(window) = app.get_webview_window("main")
            {
                let _ = window.hide();
            }
            keep_time(app.handle().clone(), digest);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window leaves Envoy in the tray, so the brief is still written on time.
            if let WindowEvent::CloseRequested { api, .. } = event {
                let digest = window.state::<Arc<DigestService>>();
                if digest.settings().is_ok_and(|s| s.keep_in_tray) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::client_ready,
            commands::set_client,
            commands::sign_in,
            commands::cancel_sign_in,
            commands::list_accounts,
            commands::remove_account,
            commands::mailbox,
            commands::list_threads,
            commands::get_thread,
            commands::modify_thread,
            commands::open_link,
            digest_commands::overview,
            digest_commands::list_briefs,
            digest_commands::get_brief,
            digest_commands::brief_markdown,
            digest_commands::run_now,
            digest_commands::run_status,
            digest_commands::list_items,
            digest_commands::mark_item,
            digest_commands::set_opportunity_status,
            digest_commands::list_sources,
            digest_commands::starter_sources,
            digest_commands::save_source,
            digest_commands::delete_source,
            digest_commands::try_source,
            digest_commands::get_settings,
            digest_commands::save_settings,
            digest_commands::key_status,
            digest_commands::set_key,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Envoy");
}
