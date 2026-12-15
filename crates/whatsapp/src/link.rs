//! The connection to WhatsApp as a linked device, through the unofficial `whatsapp-rust` client.
//! The only module that knows that library.
//!
//! What it deliberately does not do: announce the account as online, send read receipts, download
//! history or media, or send anything but a text the owner typed.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use whatsapp_rust::features::PresencePolicy;
use whatsapp_rust::prelude::*;
use whatsapp_rust::wacore::proto_helpers::MessageExt;

use crate::error::{Error, Result};
use crate::model::{Incoming, LinkState, LinkStatus};
use crate::store::Store;

const SESSION: &str = "whatsapp-session.db";

type Changed = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Shared {
    state: LinkState,
    code: Option<Vec<String>>,
    message: Option<String>,
}

pub struct Link {
    dir: PathBuf,
    store: Arc<Store>,
    shared: Arc<Mutex<Shared>>,
    bot: tokio::sync::Mutex<Option<BotHandle>>,
    changed: Changed,
    /// While set, `send_text` refuses. Starts set, so a fault in reading the owner's setting sends
    /// nothing.
    read_only: AtomicBool,
}

fn set(
    shared: &Mutex<Shared>,
    changed: &Changed,
    state: LinkState,
    code: Option<Vec<String>>,
    message: Option<String>,
) {
    {
        let mut shared = shared.lock().unwrap_or_else(|e| e.into_inner());
        shared.state = state;
        shared.code = code;
        shared.message = message;
    }
    changed();
}

/// The pairing code as rows of `1` and `0`, for the window to draw.
fn rows_of(code: &str) -> Option<Vec<String>> {
    let qr = qrcode::QrCode::new(code.as_bytes()).ok()?;
    let width = qr.width();
    let cells = qr.to_colors();
    Some(
        cells
            .chunks(width)
            .map(|row| row.iter().map(|c| if *c == qrcode::Color::Dark { '1' } else { '0' }).collect())
            .collect(),
    )
}

/// The words of a message, or a short placeholder for what Envoy does not store.
fn text_of(message: &wa::Message) -> Option<String> {
    if let Some(text) = message.text_content() {
        return Some(text.to_string());
    }
    let base = message.get_base_message();
    let kind = if base.image_message.as_option().is_some() {
        "[image]"
    } else if base.video_message.as_option().is_some() {
        "[video]"
    } else if base.audio_message.as_option().is_some() {
        "[voice message]"
    } else if base.document_message.as_option().is_some() {
        "[document]"
    } else if base.sticker_message.as_option().is_some() {
        "[sticker]"
    } else if base.location_message.as_option().is_some() {
        "[location]"
    } else if base.contact_message.as_option().is_some() {
        "[contact]"
    } else {
        return None;
    };
    Some(match message.get_caption() {
        Some(caption) if !caption.trim().is_empty() => format!("{kind} {caption}"),
        _ => kind.to_string(),
    })
}

impl Link {
    /// `changed` is called whenever the state changes or a message was stored.
    pub fn new(data_dir: &Path, store: Arc<Store>, changed: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            dir: data_dir.to_path_buf(),
            store,
            shared: Arc::new(Mutex::new(Shared::default())),
            bot: tokio::sync::Mutex::new(None),
            changed: Arc::new(changed),
            read_only: AtomicBool::new(true),
        }
    }

    /// Read-only mode: while on, nothing is sent to WhatsApp.
    pub fn set_read_only(&self, on: bool) {
        self.read_only.store(on, Ordering::SeqCst);
    }

    pub fn read_only(&self) -> bool {
        self.read_only.load(Ordering::SeqCst)
    }

    pub fn status(&self) -> Result<LinkStatus> {
        let (chats, messages) = self.store.counts()?;
        let shared = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        Ok(LinkStatus {
            state: shared.state,
            linked: self.store.linked()?,
            code: shared.code.clone(),
            message: shared.message.clone(),
            chats,
            messages,
        })
    }

    /// Connects: with a session it resumes, without one it asks WhatsApp for a code to scan.
    /// Returns at once; progress shows in `status`.
    pub async fn connect(&self) -> Result<()> {
        let mut bot = self.bot.lock().await;
        if bot.is_some() {
            return Ok(());
        }
        set(&self.shared, &self.changed, LinkState::Starting, None, None);
        let built = self.build().await;
        match built {
            Ok(handle) => {
                *bot = Some(handle);
                Ok(())
            }
            Err(e) => {
                set(&self.shared, &self.changed, LinkState::Off, None, Some(e.to_string()));
                Err(e)
            }
        }
    }

    async fn build(&self) -> Result<BotHandle> {
        let session = self.dir.join(SESSION);
        let backend = SqliteStore::open(&session.to_string_lossy()).await.map_err(Error::other)?;
        let (shared, changed) = (self.shared.clone(), self.changed.clone());
        let on_code = move |code: String, _valid: std::time::Duration| {
            let (shared, changed) = (shared.clone(), changed.clone());
            async move { set(&shared, &changed, LinkState::Pairing, rows_of(&code), None) }
        };
        let (shared, changed, store) = (self.shared.clone(), self.changed.clone(), self.store.clone());
        let on_connected = move |_client: Arc<Client>| {
            let (shared, changed, store) = (shared.clone(), changed.clone(), store.clone());
            async move {
                let _ = store.set_linked(true);
                set(&shared, &changed, LinkState::Connected, None, None);
            }
        };
        let (shared, changed, store, dir) =
            (self.shared.clone(), self.changed.clone(), self.store.clone(), self.dir.clone());
        let on_event = move |event: Arc<Event>, _client: Arc<Client>| {
            let (shared, changed, store, dir) = (shared.clone(), changed.clone(), store.clone(), dir.clone());
            async move {
                match &*event {
                    // The phone removed this device, or WhatsApp ended the session.
                    Event::LoggedOut(_) => {
                        let _ = store.clear();
                        forget_session(&dir);
                        set(
                            &shared,
                            &changed,
                            LinkState::Off,
                            None,
                            Some("WhatsApp ended the link. Stored messages were removed".into()),
                        );
                    }
                    Event::PairingQrCodesExhausted(_) => {
                        set(&shared, &changed, LinkState::Off, None, Some("The code was not scanned in time".into()));
                    }
                    Event::Disconnected(_) => {
                        let linked = store.linked().unwrap_or(false);
                        let pairing = shared.lock().unwrap_or_else(|e| e.into_inner()).state == LinkState::Pairing;
                        if linked && !pairing {
                            set(&shared, &changed, LinkState::Starting, None, None);
                        }
                    }
                    _ => {}
                }
            }
        };
        let (store, changed) = (self.store.clone(), self.changed.clone());
        let on_message = move |ctx: MessageContext| {
            let (store, changed) = (store.clone(), changed.clone());
            async move {
                let source = &ctx.info.source;
                // Status updates, channels and broadcast lists are not conversations with the owner.
                let chat = source.chat.to_string();
                if ctx.info.is_status_stanza
                    || !(chat.ends_with("@s.whatsapp.net") || chat.ends_with("@lid") || chat.ends_with("@g.us"))
                {
                    return;
                }
                let Some(text) = text_of(&ctx.message) else { return };
                let mut group_name = None;
                if source.is_group && store.chat(&chat).ok().flatten().is_none_or(|c| c.name == "Group chat") {
                    group_name = ctx.client.groups().fetch_metadata(&source.chat).await.ok().and_then(|m| m.subject);
                }
                let incoming = Incoming {
                    chat,
                    is_group: source.is_group,
                    group_name,
                    id: ctx.info.id.to_string(),
                    sender_name: ctx.info.push_name.to_string(),
                    ts_ms: ctx.info.timestamp.as_millis(),
                    text,
                    from_me: source.is_from_me,
                };
                if store.record(&incoming).unwrap_or(false) {
                    changed();
                }
            }
        };
        let bot = Bot::builder()
            .with_backend(backend)
            .skip_history_sync()
            .with_presence_policy(PresencePolicy::Manual)
            .on_qr_code(on_code)
            .on_connected(on_connected)
            .on_event(on_event)
            .on_message(on_message)
            .build()
            .await
            .map_err(Error::other)?;
        Ok(bot.spawn())
    }

    /// Stops the connection and keeps the session, for leaving the app.
    pub async fn disconnect(&self) {
        if let Some(handle) = self.bot.lock().await.take() {
            let _ = handle.shutdown().await;
        }
        set(&self.shared, &self.changed, LinkState::Off, None, None);
    }

    /// Removes this device from the account, the session and every stored message.
    pub async fn unlink(&self) -> Result<()> {
        if let Some(handle) = self.bot.lock().await.take() {
            let client = handle.client();
            if client.is_logged_in() {
                let _ = client.logout().await;
            }
            let _ = handle.shutdown().await;
        }
        self.store.clear()?;
        forget_session(&self.dir);
        set(&self.shared, &self.changed, LinkState::Off, None, None);
        Ok(())
    }

    /// Sends a text the owner typed to a chat Envoy has messages from, and stores it.
    pub async fn send_text(&self, chat: &str, text: &str) -> Result<()> {
        if self.read_only() {
            return Err(Error::ReadOnly);
        }
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Other("There is nothing to send".into()));
        }
        let known = self.store.chat(chat)?.ok_or(Error::UnknownChat)?;
        let client = {
            let bot = self.bot.lock().await;
            bot.as_ref().map(BotHandle::client).ok_or(Error::NotLinked)?
        };
        if !client.is_logged_in() {
            return Err(Error::NotConnected);
        }
        let to: Jid = chat.parse().map_err(|_| Error::UnknownChat)?;
        let sent = client.send_text(to, text.to_string()).await.map_err(Error::other)?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        self.store.record(&Incoming {
            chat: known.jid,
            is_group: known.is_group,
            group_name: None,
            id: sent.message_id.to_string(),
            sender_name: String::new(),
            ts_ms: now,
            text: text.to_string(),
            from_me: true,
        })?;
        (self.changed)();
        Ok(())
    }
}

fn forget_session(dir: &Path) {
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(dir.join(format!("{SESSION}{suffix}")));
    }
}
