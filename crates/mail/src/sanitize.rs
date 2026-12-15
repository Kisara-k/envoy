//! Makes message HTML safe to show. Scripts, handlers, forms and embedded documents are removed.
//! Remote content (images and CSS backgrounds) is held back unless the owner asked for it, since
//! loading it tells the sender the message was opened.
//!
//! This is one of two layers: the window also shows the result in a frame that cannot run scripts
//! and carries its own content security policy (see docs/security.md).

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ammonia::{Builder, UrlRelative};

pub(crate) struct Clean {
    pub html: String,
    /// True when remote content was held back.
    pub blocked: bool,
}

pub(crate) fn clean(html: &str, show_remote: bool) -> Clean {
    let blocked = Arc::new(AtomicBool::new(false));
    let flag = blocked.clone();
    let filter = as_filter(move |element, attribute, value| match (element, attribute) {
        ("img", "src") if !show_remote => {
            flag.store(true, Ordering::Relaxed);
            None
        }
        (_, "style") => {
            let (css, held) = clean_css(value, show_remote);
            if held {
                flag.store(true, Ordering::Relaxed);
            }
            (!css.is_empty()).then_some(Cow::Owned(css))
        }
        _ => Some(Cow::Borrowed(value)),
    });
    let mut builder = Builder::default();
    builder
        .add_tags(["font", "center"])
        .add_generic_attributes([
            "style",
            "align",
            "valign",
            "bgcolor",
            "width",
            "height",
            "border",
            "cellpadding",
            "cellspacing",
            "color",
            "face",
            "size",
            "dir",
        ])
        .url_schemes(HashSet::from(["http", "https", "mailto"]))
        .url_relative(UrlRelative::Deny)
        .link_rel(Some("noopener noreferrer"))
        .attribute_filter(filter);
    let html = builder.clean(html).to_string();
    Clean { html, blocked: blocked.load(Ordering::Relaxed) }
}

/// Pins the closure to the signature ammonia expects (the value's lifetime flows to the result).
fn as_filter<F>(f: F) -> F
where
    F: for<'u> Fn(&str, &str, &'u str) -> Option<Cow<'u, str>> + Send + Sync + 'static,
{
    f
}

/// Keeps the declarations of a `style` attribute that cannot load anything or escape the message.
/// Returns the kept CSS and whether a remote reference was held back.
fn clean_css(style: &str, show_remote: bool) -> (String, bool) {
    let mut held = false;
    let kept: Vec<&str> = style
        .split(';')
        .map(str::trim)
        .filter(|decl| !decl.is_empty())
        .filter(|decl| {
            let lower = decl.to_ascii_lowercase();
            // Escapes and comments can hide a keyword from this check, so such declarations go.
            if lower.contains('\\') || lower.contains("/*") {
                return false;
            }
            if ["expression(", "@import", "behavior", "-moz-binding", "position"].iter().any(|k| lower.contains(k)) {
                return false;
            }
            if lower.contains("url(") && !show_remote {
                held = true;
                return false;
            }
            true
        })
        .collect();
    (kept.join("; "), held)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOSTILE: &str = r#"
        <p onclick="steal()" style="color: red; background: url(https://t.example/bg.png)">Hello</p>
        <script>alert(1)</script>
        <a href="javascript:alert(1)">bad</a> <a href="https://example.org/x">good</a>
        <img src="https://t.example/pixel.gif" alt="logo" width="1">
        <div style="background-image:u\rl(https://t.example/x)">escaped</div>
        <iframe src="https://t.example"></iframe><form action="https://t.example"><input name="a"></form>
        <style>p { background: url(https://t.example/s.png) }</style>
    "#;

    #[test]
    fn sanitize_removes_scripts_and_holds_back_remote_content() {
        let out = clean(HOSTILE, false);
        let html = out.html.to_lowercase();
        for banned in ["<script", "onclick", "javascript:", "<iframe", "<form", "<input", "<style", "alert(1)"] {
            assert!(!html.contains(banned), "{banned} survived: {html}");
        }
        // Nothing that loads by itself: the only remote URL left is the link the owner may click.
        assert_eq!(html.matches("t.example").count(), 0, "{html}");
        assert!(html.contains(r#"href="https://example.org/x""#));
        assert!(html.contains("color: red"));
        assert!(html.contains("hello") && html.contains("alt=\"logo\""));
        assert!(out.blocked);
    }

    #[test]
    fn sanitize_shows_remote_content_when_asked_but_never_scripts() {
        let out = clean(HOSTILE, true);
        let html = out.html.to_lowercase();
        assert!(html.contains(r#"src="https://t.example/pixel.gif""#));
        assert!(html.contains("url(https://t.example/bg.png)"));
        assert!(!html.contains("<script") && !html.contains("onclick") && !html.contains("javascript:"));
        assert!(!html.contains("u\\rl"));
        assert!(!out.blocked);
    }

    #[test]
    fn sanitize_reports_nothing_blocked_for_plain_markup() {
        let out = clean("<p style=\"margin: 0\">Hi <b>there</b></p>", false);
        assert!(!out.blocked);
        assert!(out.html.contains("margin: 0"));
    }
}
