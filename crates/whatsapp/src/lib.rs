//! The owner's own WhatsApp account, joined as a linked device.
//!
//! `Store` keeps the text of messages that arrived since linking; it is all that the digest
//! library reads. `Link` (feature `link`) is the connection: pairing by code, receiving, and
//! sending a reply the owner typed. It uses an unofficial client, which WhatsApp's terms do not
//! allow; see `docs/security.md`.

mod error;
#[cfg(feature = "link")]
mod link;
mod model;
mod store;

pub use error::{Error, Result};
#[cfg(feature = "link")]
pub use link::Link;
pub use model::{Chat, ChatNews, Incoming, LinkState, LinkStatus, Message};
pub use store::Store;
