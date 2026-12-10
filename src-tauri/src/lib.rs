//! The desktop shell: a window over `mailroom-core`. No mail logic lives here.

mod commands;

use std::sync::Arc;

use mailroom_core::{Config, Endpoints, KeyringStore, MailService, paths};
use tauri::Manager;

/// Debug builds keep their own data folder and credentials, apart from the real ones.
const APP_NAME: &str = if cfg!(debug_assertions) { "Mailroom Dev" } else { "Mailroom" };
const SECRET_SERVICE: &str = if cfg!(debug_assertions) { "mailroom-dev" } else { "mailroom" };

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let service = MailService::open(Config {
                data_dir: paths::data_dir(APP_NAME),
                endpoints: Endpoints::default(),
                secrets: Arc::new(KeyringStore::new(SECRET_SERVICE)),
            })?;
            app.manage(Arc::new(service));
            Ok(())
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mailroom");
}
