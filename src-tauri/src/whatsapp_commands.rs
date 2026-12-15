//! Commands for the WhatsApp link. Each maps onto one operation of `envoy_whatsapp::Link` or its
//! store; `src/core/api.ts` mirrors this file by hand, so change both together.

use std::sync::Arc;

use envoy_digest::DigestService;
use envoy_whatsapp::{Error, Link, LinkStatus, Message, Store};
use tauri::State;

type Result<T> = std::result::Result<T, Error>;

/// The event the window listens to: the link's state changed or a message was stored.
pub const EVENT: &str = "envoy://whatsapp";

#[tauri::command]
pub fn whatsapp_status(link: State<'_, Arc<Link>>) -> Result<LinkStatus> {
    link.status()
}

/// Starts linking (or reconnects an existing session). The code to scan arrives in the status.
#[tauri::command]
pub async fn whatsapp_link(link: State<'_, Arc<Link>>) -> Result<LinkStatus> {
    link.connect().await?;
    link.status()
}

/// Removes this device from the account, every stored message, and what was collected from them.
#[tauri::command]
pub async fn whatsapp_unlink(link: State<'_, Arc<Link>>, digest: State<'_, Arc<DigestService>>) -> Result<LinkStatus> {
    link.unlink().await?;
    // Listing the sources is what drops the WhatsApp source and its items once the link is gone.
    let _ = digest.list_sources();
    link.status()
}

#[tauri::command]
pub fn whatsapp_messages(store: State<'_, Arc<Store>>, chat: String) -> Result<Vec<Message>> {
    store.messages(&chat, 80)
}

/// Sends what the owner typed. Nothing else in Envoy sends a message.
#[tauri::command]
pub async fn whatsapp_send(link: State<'_, Arc<Link>>, chat: String, text: String) -> Result<()> {
    link.send_text(&chat, &text).await
}
