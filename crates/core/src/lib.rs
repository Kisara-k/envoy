//! Mail operations for Mailroom, independent of any window.
//!
//! [`MailService`] is the one interface: the desktop shell calls it today, and an MCP server or
//! command-line tool can call it later. Everything it returns is plain serializable data.

mod auth;
mod error;
mod gmail;
mod mime;
mod model;
pub mod paths;
mod sanitize;
mod service;
mod store;
mod vault;

pub use error::{Error, Result};
pub use model::*;
pub use service::{Config, MailService};
pub use vault::{KeyringStore, MemoryStore, SecretStore};
