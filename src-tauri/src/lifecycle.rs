//! When Envoy shows its window and when it ends.
//!
//! The window and its WebView exist only while they are wanted: a hidden start makes none, and
//! closing destroys them while Envoy goes on in the notification area. With unsaved text the window
//! is only hidden.

/// Given by the autostart entry, so that starting with Windows does not put a window on screen.
pub const HIDDEN: &str = "--hidden";
/// Given by a program that starts Envoy to use it; the same as `--hidden`.
const BACKGROUND: &str = "--background";
/// Ends the running Envoy as Quit in the tray menu does; without one running, does nothing.
const QUIT: &str = "--quit";

pub fn wants_no_window(args: impl IntoIterator<Item = impl AsRef<str>>) -> bool {
    args.into_iter().any(|a| a.as_ref() == HIDDEN || a.as_ref() == BACKGROUND)
}

pub fn wants_quit(args: impl IntoIterator<Item = impl AsRef<str>>) -> bool {
    args.into_iter().any(|a| a.as_ref() == QUIT)
}

/// Whether closing the window hides it instead of destroying it.
pub fn hides_on_close(keep_in_tray: bool, unsaved: bool) -> bool {
    keep_in_tray && unsaved
}

/// Whether Envoy goes on when asked to end. `code` is set when the program itself asks (Quit);
/// without one, the last window has closed.
pub fn stays_running(code: Option<i32>, keep_in_tray: bool) -> bool {
    code.is_none() && keep_in_tray
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_choose_the_window_and_quitting() {
        assert!(!wants_no_window(["envoy.exe"]));
        assert!(wants_no_window(["envoy.exe", "--hidden"]));
        assert!(wants_no_window(["envoy.exe", "--background"]));
        assert!(wants_quit(["envoy.exe", "--quit"]));
        assert!(!wants_quit(["envoy.exe", "--background"]));
    }

    #[test]
    fn closing_hides_only_unsaved_text_that_stays_in_the_tray() {
        assert!(hides_on_close(true, true));
        assert!(!hides_on_close(true, false));
        assert!(!hides_on_close(false, true));
    }

    #[test]
    fn only_the_last_window_closing_is_survived_and_only_in_the_tray() {
        assert!(stays_running(None, true));
        assert!(!stays_running(None, false));
        assert!(!stays_running(Some(0), true));
    }
}
