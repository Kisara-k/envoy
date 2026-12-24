//! The desktop shell: a window, a tray icon and a clock over `envoy-mail` and `envoy-digest`.
//! No mail or digest logic lives here.

mod assist_commands;
mod commands;
mod digest_commands;
mod lifecycle;
mod theme;
mod whatsapp_commands;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use envoy_assist::{AppLink, Assist, Assistant, LinkParts, OpenTarget};
use envoy_digest::history::History;
use envoy_digest::{Changed, DigestService, Host, RunReport, ai};
use envoy_mail::{Config, Endpoints, KeyringStore, MailService, paths};
use envoy_whatsapp::Link;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;
use tokio::sync::Notify;

/// Debug builds keep their own data folder and credentials, apart from the real ones.
const DEV: bool = cfg!(debug_assertions);
/// The window's label in `tauri.conf.json`, which holds its settings.
const MAIN: &str = "main";
/// Tells the window that there is something to show; it takes it with `take_open`.
const OPEN_EVENT: &str = "envoy://open";

/// What another program last asked the window to show, kept until the window takes it, so that a
/// window that is still loading does not miss it.
#[derive(Default)]
struct Opening(Mutex<Option<OpenTarget>>);

#[tauri::command]
fn take_open(opening: tauri::State<'_, Opening>) -> Option<OpenTarget> {
    opening.0.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// Whether the page holds something typed that is not sent or saved yet.
#[derive(Default)]
struct Unsaved(AtomicBool);

#[tauri::command]
fn set_unsaved(unsaved: tauri::State<'_, Unsaved>, on: bool) {
    unsaved.0.store(on, Ordering::Relaxed);
}

/// Held while the window is created or brought forward, so that two requests make one window.
#[derive(Default)]
struct WindowLock(Mutex<()>);

/// Starts or stops the connection for Franziska to match the owner's switch.
fn sync_link(app: &AppHandle) {
    let Some(link) = app.try_state::<Arc<AppLink>>() else { return };
    let link = link.inner().clone();
    tauri::async_runtime::spawn(async move {
        if let Err(problem) = link.sync().await {
            // Envoy works without the connection; the next change of a setting tries again.
            eprintln!("The connection for Franziska did not start: {problem}");
        }
    });
}

/// What a change means outside the digest library.
struct ShellHost {
    app: AppHandle,
    mail: Arc<MailService>,
    link: Arc<Link>,
}

impl Host for ShellHost {
    // Read-only mode is enforced by the mail service and the WhatsApp link themselves.
    fn set_read_only(&self, on: bool) {
        self.mail.set_read_only(on);
        self.link.set_read_only(on);
    }

    // Starting with Windows is the operating system's setting; keep it in step with ours.
    fn set_autostart(&self, on: bool) {
        let launcher = self.app.autolaunch();
        let _ = if on { launcher.enable() } else { launcher.disable() };
    }

    fn changed(&self, changed: &[Changed]) {
        let _ = self.app.emit(digest_commands::DATA_EVENT, changed);
        // The switch can be changed from the window or the command line.
        if changed.iter().any(|c| matches!(c, Changed::Settings | Changed::Everything)) {
            sync_link(&self.app);
        }
    }
}

/// Takes up what another process (the command line) wrote to the data since the last look.
fn look_outside(app: &AppHandle) {
    if let Some(digest) = app.try_state::<Arc<DigestService>>() {
        let _ = digest.notice_external_changes();
    }
}

/// Keeps the time the owner last looked at Envoy.
fn looked(app: &AppHandle) {
    if let Some(digest) = app.try_state::<Arc<DigestService>>() {
        let _ = digest.seen();
    }
}

fn keeps_in_tray(app: &AppHandle) -> bool {
    app.try_state::<Arc<DigestService>>().is_some_and(|digest| digest.settings().is_ok_and(|s| s.keep_in_tray))
}

fn create_window(app: &AppHandle) -> tauri::Result<()> {
    let windows = &app.config().app.windows;
    let config = windows.iter().find(|w| w.label == MAIN).ok_or(tauri::Error::WindowNotFound)?;
    app.state::<Unsaved>().0.store(false, Ordering::Relaxed);
    // Shown once its colours are set, so that nothing flashes in the wrong mode.
    let builder = WebviewWindowBuilder::from_config(app, config)?.visible(false);
    let window = theme::prepare(app, builder).build()?;
    theme::dress(&window);
    window.show()?;
    window.set_focus()
}

/// Brings the window forward, creating it when there is none. Creating a window in an event handler
/// deadlocks on Windows, so this runs on its own thread.
fn show(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        look_outside(&app);
        let lock = app.state::<WindowLock>();
        let _held = lock.0.lock().unwrap_or_else(PoisonError::into_inner);
        if app.get_webview_window(MAIN).is_none()
            && let Err(problem) = create_window(&app)
        {
            eprintln!("The window could not be opened: {problem}");
        }
        if let Some(window) = app.get_webview_window(MAIN) {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
            looked(&app);
        }
    });
}

/// Tells the owner what a background run found: a new brief, and messages that need them. Names
/// who wrote, never what they wrote.
fn tell(app: &AppHandle, digest: &DigestService, report: &RunReport) {
    if !digest.settings().is_ok_and(|s| s.notify) {
        return;
    }
    if report.brief_made
        && let Ok(overview) = digest.overview()
        && let Some(brief) = overview.brief
    {
        let _ = app.notification().builder().title("Your brief is ready").body(brief.headline).show();
    }
    if !report.important.is_empty() {
        let mut from: Vec<&str> = report.important.iter().map(|n| n.from.as_str()).filter(|f| !f.is_empty()).collect();
        from.dedup();
        let count = report.important.len();
        let title = if count == 1 { "1 message needs you".to_string() } else { format!("{count} messages need you") };
        let more = from.len().saturating_sub(3);
        let mut body = format!("From {}", from.iter().take(3).copied().collect::<Vec<_>>().join(", "));
        if more > 0 {
            body.push_str(&format!(" and {more} more"));
        }
        let _ = app.notification().builder().title(title).body(body).show();
    }
}

/// Looks once a minute for changes made by another process, also while a run is going on.
fn watch_outside(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            look_outside(&app);
        }
    });
}

/// Once a minute, runs whatever the schedule says is due. A WhatsApp message that arrives wakes
/// it sooner: half a minute later (so a burst is read together) the chats are looked at.
fn keep_time(app: AppHandle, digest: Arc<DigestService>, arrived: Arc<Notify>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(15)).await;
        loop {
            let on = digest_commands::announce(&app);
            if let Ok(Some(report)) = digest.run_if_due(&on).await {
                tell(&app, &digest, &report);
            }
            tokio::select! {
                () = tokio::time::sleep(Duration::from_secs(60)) => {}
                () = arrived.notified() => {
                    tokio::time::sleep(Duration::from_secs(30)).await;
                    if let Ok(Some(report)) = digest.run_messages(&on).await {
                        tell(&app, &digest, &report);
                    }
                }
            }
        }
    });
}

pub fn run() {
    // A development build keeps its model presets and keys apart from the owner's real ones.
    if DEV {
        // SAFETY: the first thing the program does, before any thread is started.
        unsafe { ai::use_dev_shared_dir() };
    }
    tauri::Builder::default()
        // A second start asking for no window leaves the running one as it is.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if lifecycle::wants_quit(&args) {
                app.exit(0);
            } else if !lifecycle::wants_no_window(&args) {
                show(app);
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![lifecycle::HIDDEN]),
        ))
        .manage(Opening::default())
        .manage(Unsaved::default())
        .manage(WindowLock::default())
        .setup(|app| {
            // A running Envoy has taken the arguments by now and this process has ended, so there
            // is nothing to quit.
            if lifecycle::wants_quit(std::env::args()) {
                app.handle().cleanup_before_exit();
                std::process::exit(0);
            }
            let (app_name, secret_service) = envoy_digest::names(DEV);
            let data_dir = paths::data_dir(app_name);
            theme::start(app.handle())?;
            let secrets = Arc::new(KeyringStore::new(secret_service));
            let mail = Arc::new(MailService::open(Config {
                data_dir: data_dir.clone(),
                endpoints: Endpoints::default(),
                secrets: secrets.clone(),
            })?);
            let chats = Arc::new(envoy_whatsapp::Store::open(&data_dir)?);
            let arrived = Arc::new(Notify::new());
            let link = {
                let (handle, arrived) = (app.handle().clone(), arrived.clone());
                Arc::new(Link::new(&data_dir, chats.clone(), move || {
                    // A link that came or went changes the sources; this is before the window hears.
                    if let Some(digest) = handle.try_state::<Arc<DigestService>>() {
                        let _ = digest.sync_accounts();
                    }
                    let _ = handle.emit(whatsapp_commands::EVENT, ());
                    arrived.notify_one();
                }))
            };
            // A linked account reconnects by itself; an unlinked one waits for the owner.
            if chats.linked().unwrap_or(false) {
                let link = link.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = link.connect().await;
                });
            }
            app.manage(chats.clone());
            app.manage(link.clone());
            let history = Arc::new(History::open(&data_dir.join("history.db"))?);
            app.manage(history.clone());
            let digest = Arc::new(
                DigestService::open(envoy_digest::Config {
                    data_dir: data_dir.clone(),
                    endpoints: envoy_digest::Endpoints::default(),
                    secrets,
                    mail: mail.clone(),
                    whatsapp: chats.clone(),
                    // Mail and the link start read-only; opening the service opens them up only if the
                    // owner's saved setting says so.
                    host: Arc::new(ShellHost { app: app.handle().clone(), mail: mail.clone(), link }),
                    log: history.clone(),
                })?
                .with_model(Arc::new(ai::Library::open())),
            );
            app.manage(mail.clone());
            app.manage(digest.clone());
            let assist: Assist = assist_commands::start(app.handle(), data_dir, digest.clone(), history.clone())?;
            app.manage(assist.clone());
            let show_for_link = {
                let handle = app.handle().clone();
                move |target: OpenTarget| {
                    let opening = handle.state::<Opening>();
                    *opening.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(target);
                    show(&handle);
                    let _ = handle.emit(OPEN_EVENT, ());
                }
            };
            app.manage(Arc::new(AppLink::new(LinkParts {
                service: digest.clone(),
                history,
                mail,
                chats,
                assist,
                assistant: app.state::<Arc<Assistant>>().inner().clone(),
                name: if DEV { "envoy.dev" } else { "envoy" },
                version: env!("CARGO_PKG_VERSION").into(),
                shared: None,
                show: Arc::new(show_for_link),
            })));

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

            if !lifecycle::wants_no_window(std::env::args()) {
                create_window(app.handle())?;
                looked(app.handle());
            }
            // After the window, which a request over the connection could otherwise create as well.
            sync_link(app.handle());
            keep_time(app.handle().clone(), digest, arrived);
            watch_outside(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Gaining the window is looking at Envoy; losing or closing it, the last moment of it.
            if let WindowEvent::Focused(_) = event {
                looked(window.app_handle());
            }
            // Closing destroys the window and its WebView; the run loop below decides whether Envoy
            // goes on. Unsaved text keeps the page, hidden.
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                if window.is_focused().unwrap_or(false) {
                    looked(app);
                }
                let unsaved = app.state::<Unsaved>().0.load(Ordering::Relaxed);
                if lifecycle::hides_on_close(keeps_in_tray(app), unsaved) {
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
            digest_commands::view_filter,
            digest_commands::set_view,
            digest_commands::view,
            digest_commands::source_noise,
            digest_commands::mark_item,
            digest_commands::set_opportunity_status,
            digest_commands::set_important,
            digest_commands::list_sources,
            digest_commands::starter_sources,
            digest_commands::save_source,
            digest_commands::delete_source,
            digest_commands::try_source,
            digest_commands::get_settings,
            digest_commands::save_settings,
            digest_commands::key_status,
            digest_commands::set_key,
            digest_commands::models_ui,
            whatsapp_commands::whatsapp_status,
            whatsapp_commands::whatsapp_link,
            whatsapp_commands::whatsapp_unlink,
            whatsapp_commands::whatsapp_messages,
            whatsapp_commands::whatsapp_send,
            assist_commands::assist_requests,
            assist_commands::assist_submit,
            assist_commands::assist_follow_up,
            assist_commands::assist_answer,
            assist_commands::assist_cancel,
            assist_commands::assist_resume,
            assist_commands::history_changes,
            assist_commands::history_profile_versions,
            assist_commands::history_undo_change,
            assist_commands::history_undo_some,
            assist_commands::history_undo_request,
            assist_commands::history_resolve,
            assist_commands::history_restore_profile,
            assist_commands::history_erase,
            take_open,
            set_unsaved,
            theme::theme,
        ])
        .build(tauri::generate_context!())
        .expect("error while running Envoy")
        .run(|app, event| match event {
            // In the tray Envoy goes on without a window, so the brief is still written on time.
            RunEvent::ExitRequested { code, api, .. } => {
                if lifecycle::stays_running(code, keeps_in_tray(app)) {
                    api.prevent_exit();
                }
            }
            // Leaves the registration saying that Envoy is not running.
            RunEvent::Exit => {
                if let Some(link) = app.try_state::<Arc<AppLink>>() {
                    tauri::async_runtime::block_on(link.close());
                }
            }
            _ => {}
        });
}
