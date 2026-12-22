//! What the digest library cannot do by itself: the side effects of a change that live in the
//! program around it, and telling that program what changed.

use serde::Serialize;

/// Something that is no longer as it was. The window loads it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Changed {
    /// A source was added, changed or removed.
    Source(i64),
    /// Settings other than the profile.
    Settings,
    Profile,
    /// A story's mark, importance or opportunity status.
    Item(i64),
    /// A view's filter.
    View(String),
    /// Which keys are stored. Never a key itself.
    Keys,
    /// Another process wrote, so anything may be different.
    Everything,
}

/// Implemented by the window and by the command line. Calls come from any thread, never while the
/// service holds a lock.
pub trait Host: Send + Sync {
    /// Lets the mail service and the WhatsApp link change things, or stops them.
    fn set_read_only(&self, on: bool);
    /// Starting with Windows.
    fn set_autostart(&self, on: bool);
    fn changed(&self, changed: &[Changed]);
}

/// Does nothing, for tests and programs with nothing to tell.
#[derive(Debug, Default)]
pub struct NoHost;

impl Host for NoHost {
    fn set_read_only(&self, _on: bool) {}
    fn set_autostart(&self, _on: bool) {}
    fn changed(&self, _changed: &[Changed]) {}
}
