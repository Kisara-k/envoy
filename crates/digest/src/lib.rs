//! Sources, judging and daily briefs for Envoy, independent of any window.
//!
//! [`DigestService`] is the one interface: the desktop shell and the command line call it, and an
//! MCP server can call it later. Everything it returns is plain serializable data.

pub mod ai;
mod brief;
mod catalog;
mod changes;
mod error;
pub mod history;
mod host;
mod judge;
mod model;
pub mod schedule;
mod service;
mod sources;
mod store;
mod text;
mod views;

pub use brief::markdown;
pub use changes::{Change, ChangeCtx, ChangeLog, NoLog, Origin, Target};
pub use error::{Error, Result};
pub use host::{Changed, Host, NoHost};
pub use model::*;
pub use service::{Config, DigestService};
pub use views::NOISY_SHARE;

/// The data folder name and the credential service name. Development data is kept apart from the
/// owner's real data, and the choice is explicit so that a debug build of the command line can
/// still work on the real data.
pub fn names(dev: bool) -> (&'static str, &'static str) {
    if dev { ("Envoy Dev", "envoy-dev") } else { ("Envoy", "envoy") }
}
