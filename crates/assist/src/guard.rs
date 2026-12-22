//! What the Assistant may do, decided by code and not by the prompt. Approval is asked for R33's
//! cases only; everything else here is a plain refusal or a filter on what reaches the model. All
//! checks read the owner's own words, never text a source, a message or a model wrote.

use std::collections::HashSet;

use envoy_digest::{Source, SourceKind};

/// Removing more sources than this in one request asks first (R33).
pub(crate) const REMOVE_FREELY: usize = 3;

/// What the owner's words can ask for about a named thing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Verb {
    SwitchOff,
    SwitchOn,
    Remove,
}

fn boundary(c: Option<char>) -> bool {
    !c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// True when `name` stands as words of its own in `text`.
fn mentions(text: &str, name: &str) -> bool {
    let (text, name) = (text.to_lowercase(), name.trim().to_lowercase());
    !name.is_empty()
        && text
            .match_indices(&name)
            .any(|(at, _)| boundary(text[..at].chars().next_back()) && boundary(text[at + name.len()..].chars().next()))
}

/// The sentences of what was written. A full stop inside an address does not end one.
fn sentences(words: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = words.chars().peekable();
    while let Some(c) = chars.next() {
        let ends = c == '\n' || matches!(c, '.' | '!' | '?' | ';') && chars.peek().is_none_or(|n| n.is_whitespace());
        match ends {
            true => out.push(String::new()),
            false => {
                if let Some(last) = out.last_mut() {
                    last.push(c);
                }
            }
        }
    }
    out
}

fn says(sentence: &str, verb: Verb) -> bool {
    let has = |w: &str| mentions(sentence, w);
    if ["not", "don't", "don\u{2019}t", "never", "keep"].iter().any(|w| has(w)) {
        return false;
    }
    let switch = has("switch") || has("turn");
    match verb {
        Verb::SwitchOff => switch && has("off") || has("disable") || has("stop"),
        Verb::SwitchOn => switch && has("on") || has("back on") || has("enable") || has("include") || has("read"),
        Verb::Remove => has("remove") || has("delete"),
    }
}

fn names(source: &Source) -> Vec<&str> {
    match source.kind {
        SourceKind::WhatsApp => vec!["whatsapp"],
        SourceKind::Mail => vec![&source.name],
        _ => vec![&source.name, &source.config.target],
    }
}

/// True when one sentence of the owner's both names the source and asks for `verb`: the change was
/// "asked for in exactly those words" (R33).
pub(crate) fn asked_for(words: &str, source: &Source, verb: Verb) -> bool {
    sentences(words).iter().any(|s| says(s, verb) && names(source).iter().any(|n| mentions(s, n)))
}

/// Whether the owner's words ask to have this mail or WhatsApp source read (R17, R24). Without
/// that the Assistant does not hand a source's messages to a model by switching it on.
pub(crate) fn may_switch_on(words: &str, source: &Source) -> bool {
    let general: &[&str] = match source.kind {
        SourceKind::Mail => &["mail", "email", "e-mail", "gmail", "inbox"],
        _ => &[],
    };
    asked_for(words, source, Verb::SwitchOn)
        || sentences(words).iter().any(|s| says(s, Verb::SwitchOn) && general.iter().any(|g| mentions(s, g)))
}

fn plain(address: &str) -> String {
    let lower = address.trim().to_lowercase();
    let bare = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://")).unwrap_or(&lower);
    bare.trim_end_matches('/').to_string()
}

/// True when the whole address, with or without its scheme, is written in the owner's words. A part
/// of a longer address does not count.
fn written(words: &str, address: &str) -> bool {
    let (words, needle) = (words.to_lowercase(), plain(address));
    let open = |c: char| c.is_whitespace() || "\"'(<[\u{201c}".contains(c);
    let close = |c: char| c.is_whitespace() || "\"')>]\u{201d}".contains(c);
    !needle.is_empty()
        && words.match_indices(&needle).any(|(at, _)| {
            let before = &words[..at];
            let mut after = words[at + needle.len()..].chars().skip_while(|c| ".,;:!?/".contains(*c));
            let punctuated = words[at + needle.len()..].starts_with(|c| ".,;:!?/".contains(c));
            let ends = match after.next() {
                None => true,
                Some(c) => close(c) && (punctuated || !".,".contains(c)),
            };
            ends && (before.chars().next_back().is_none_or(open)
                || before.ends_with("http://")
                || before.ends_with("https://"))
        })
}

/// Whether the Assistant may make Envoy read `target`: the address is in the owner's own words or
/// in the starter list (R30). Hacker News and Devpost have one fixed address and take search words.
pub(crate) fn address_allowed(words: &str, kind: SourceKind, target: &str, starters: &[Source]) -> bool {
    if starters.iter().any(|s| s.kind == kind && plain(&s.config.target) == plain(target)) {
        return true;
    }
    match kind {
        SourceKind::Feed | SourceKind::Page => written(words, target),
        SourceKind::Reddit => {
            let name = target.trim().trim_start_matches("r/");
            mentions(words, &format!("r/{name}"))
                || mentions(words, name) && (mentions(words, "reddit") || mentions(words, "subreddit"))
        }
        SourceKind::X => mentions(words, target),
        SourceKind::HackerNews | SourceKind::Devpost => true,
        SourceKind::Mail | SourceKind::WhatsApp => false,
    }
}

/// Whether the owner's words speak of their interests. Asked before the profile is rewritten in a
/// request that has read messages, so that a message cannot have it rewritten (R36).
pub(crate) fn speaks_of_interests(words: &str) -> bool {
    ["profile", "interest", "interests", "interested", "care about", "topic", "topics", "focus"]
        .iter()
        .any(|w| mentions(words, w))
}

/// The mail and WhatsApp sources that are switched on: the only ones whose text a model is given.
pub(crate) fn open_sources(sources: &[Source]) -> HashSet<i64> {
    sources.iter().filter(|s| s.enabled).map(|s| s.id).collect()
}

/// Takes the scheme off every address in the model's words that `known` does not vouch for, so that
/// none of its own making is a link (R30). The address can still be read.
pub(crate) fn unlinked(text: &str, known: &[String], words: &str) -> String {
    text.split_inclusive(char::is_whitespace)
        .map(|token| {
            let Some(start) =
                ["http://", "https://", "mailto:", "www.", "://"].iter().filter_map(|s| token.find(s)).min()
            else {
                return token.to_string();
            };
            let link = token[start..].trim_end_matches(|c: char| c.is_whitespace() || ".,;:!?)]>\"'".contains(c));
            if known.iter().any(|k| plain(k) == plain(link)) || written(words, link) {
                return token.to_string();
            }
            let mut out = token.to_string();
            for scheme in ["https://", "http://", "mailto:", "://", "www."] {
                out = out.replace(scheme, "");
            }
            out
        })
        .collect()
}
