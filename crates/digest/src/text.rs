//! Text helpers shared by the collectors: HTML to plain text, link canonicalizing, title likeness
//! and fetching a page within limits.

use std::collections::HashSet;
use std::net::IpAddr;
use std::time::Duration;

use sha2::{Digest, Sha256};
use url::Url;

use crate::error::{Error, Result};

/// The most page bytes read by one fetch.
const MAX_PAGE_BYTES: usize = 2_000_000;
const FETCH_TIMEOUT: Duration = Duration::from_secs(20);
pub const USER_AGENT: &str = "envoy-digest/0.1 (personal feed reader)";

/// Plain text of an HTML fragment or page: no tags, scripts or styles, entities decoded, block
/// elements on their own lines, runs of blank space collapsed.
pub fn html_to_text(html: &str) -> String {
    if !html.contains('<') && !html.contains('&') {
        return tidy(html);
    }
    // Block ends become line breaks before the tags are dropped.
    let mut marked = String::with_capacity(html.len() + 64);
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        marked.push_str(&rest[..at]);
        let tail = &rest[at..];
        let lower: String = tail.chars().take(12).collect::<String>().to_ascii_lowercase();
        let is_break = ["<br", "</p", "</div", "</li", "</tr", "</h1", "</h2", "</h3", "</h4", "</h5", "</h6", "<li"]
            .iter()
            .any(|t| lower.starts_with(t))
            || ["</section", "</article", "</blockquote", "</pre", "</table", "</ul", "</ol"]
                .iter()
                .any(|t| lower.starts_with(t));
        if is_break {
            marked.push('\n');
        }
        marked.push('<');
        rest = &tail[1..];
    }
    marked.push_str(rest);

    let mut builder = ammonia::Builder::default();
    builder.tags(HashSet::new()).clean_content_tags(HashSet::from([
        "script", "style", "noscript", "template", "svg", "title", "nav", "footer",
    ]));
    let stripped = builder.clean(&marked).to_string();
    tidy(&unescape(&stripped))
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let end = tail.char_indices().take(12).find(|(_, c)| *c == ';').map(|(i, _)| i);
        let decoded = end.and_then(|end| {
            let name = &tail[1..end];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" => Some('\''),
                "nbsp" => Some(' '),
                _ => name
                    .strip_prefix("#x")
                    .or_else(|| name.strip_prefix("#X"))
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
                    .and_then(char::from_u32),
            };
            ch.map(|c| (c, end))
        });
        match decoded {
            Some((c, end)) => {
                out.push(c);
                rest = &tail[end + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Trims every line, drops empty runs and joins the rest with single line breaks.
fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&line);
    }
    out
}

/// At most `max` characters, cut at a character boundary, with an ellipsis when cut.
pub fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// The link reduced to what identifies the page: lower-case host without `www.`, no fragment, no
/// tracking parameters, no trailing slash. `None` for anything that is not a web link.
pub fn canonical_url(link: &str) -> Option<String> {
    let url = Url::parse(link.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let mut pairs: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(k, _)| {
            let k = k.to_ascii_lowercase();
            !(k.starts_with("utm_")
                || ["ref", "ref_src", "fbclid", "gclid", "mc_cid", "mc_eid", "source"].contains(&k.as_str()))
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    pairs.sort();
    let path = url.path().trim_end_matches('/');
    let mut out = format!("{host}{path}");
    if !pairs.is_empty() {
        let query: Vec<String> = pairs.iter().map(|(k, v)| format!("{k}={v}")).collect();
        out.push('?');
        out.push_str(&query.join("&"));
    }
    Some(out)
}

/// True for links the owner may be sent to.
pub fn is_web_link(link: &str) -> bool {
    Url::parse(link).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some())
}

/// The words of a title that carry meaning, lower case.
pub fn title_words(title: &str) -> HashSet<String> {
    const SKIP: [&str; 24] = [
        "the", "a", "an", "of", "to", "in", "on", "for", "and", "or", "with", "is", "are", "at", "by", "from", "its",
        "it", "as", "show", "hn", "ask", "new", "how",
    ];
    title
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| w.len() > 1 && !SKIP.contains(&w.as_str()))
        .collect()
}

/// How alike two titles are: shared words over all distinct words (Jaccard), 0 to 1. Titles with
/// fewer than four meaningful words never count as alike, since short titles collide by chance.
pub fn title_likeness(a: &HashSet<String>, b: &HashSet<String>) -> f32 {
    if a.len() < 4 || b.len() < 4 {
        return 0.0;
    }
    let shared = a.intersection(b).count() as f32;
    shared / ((a.len() + b.len()) as f32 - shared).max(1.0)
}

/// Titles at least this alike are the same story.
pub const SAME_STORY: f32 = 0.7;

/// A client for reading pages named by sources: few redirects, and none to a private address.
pub fn page_client(allow_local: bool) -> reqwest::Client {
    let policy = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() > 3 {
            attempt.error("too many redirects")
        } else if !allow_local && check_public(attempt.url()).is_err() {
            attempt.error("redirect to a private address")
        } else {
            attempt.follow()
        }
    });
    reqwest::Client::builder().redirect(policy).build().expect("page client")
}

/// Removes web and mail addresses from words the model wrote, so text taken from a source can never
/// reach the owner as something to click or write to.
pub fn without_addresses(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let lower = word.to_ascii_lowercase();
            let is_link = lower.contains("://") || lower.starts_with("www.");
            let is_mail = word.contains('@') && word.rsplit('@').next().is_some_and(|d| d.contains('.'));
            if is_link || is_mail { "[address removed]" } else { word }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn hash(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().take(12).map(|b| format!("{b:02x}")).collect()
}

/// Refuses addresses on this machine or a private network, so a feed cannot make Envoy read them.
fn check_public(url: &Url) -> Result<()> {
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let private = match host.trim_matches(['[', ']']).parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified(),
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || ip.is_unspecified() || (ip.segments()[0] & 0xfe00) == 0xfc00,
        Err(_) => {
            host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local") || !host.contains('.')
        }
    };
    if private { Err(Error::Other("That address is on this machine or a private network".into())) } else { Ok(()) }
}

/// The bytes at a web address, within size and time limits. `who` names the source in errors.
pub async fn fetch(http: &reqwest::Client, link: &str, who: &str, allow_local: bool) -> Result<Vec<u8>> {
    let url = Url::parse(link.trim()).map_err(|_| Error::Other(format!("{who}: not a valid address")))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(Error::Other(format!("{who}: only web addresses can be read")));
    }
    if !allow_local {
        check_public(&url)?;
    }
    let reply = http
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/atom+xml, application/rss+xml, application/xml, text/html;q=0.9, */*;q=0.5")
        .timeout(FETCH_TIMEOUT)
        .send()
        .await
        .map_err(|e| Error::http(who, e))?;
    if !reply.status().is_success() {
        return Err(Error::status(who, reply.status()));
    }
    let mut body = Vec::new();
    let mut reply = reply;
    while let Some(chunk) = reply.chunk().await.map_err(|e| Error::http(who, e))? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_PAGE_BYTES {
            body.truncate(MAX_PAGE_BYTES);
            break;
        }
    }
    Ok(body)
}

/// The readable text of a web page.
pub async fn fetch_text(http: &reqwest::Client, link: &str, who: &str, allow_local: bool) -> Result<String> {
    let body = fetch(http, link, who, allow_local).await?;
    Ok(html_to_text(&String::from_utf8_lossy(&body)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_becomes_readable_text() {
        let html = r#"<html><head><title>x</title><style>p{color:red}</style></head><body>
            <h1>Launch&nbsp;day</h1><p>Models &amp; tools<br>are <b>here</b>.</p>
            <script>alert(1)</script><ul><li>One</li><li>Two &#8211; three</li></ul></body></html>"#;
        assert_eq!(html_to_text(html), "Launch day\nModels & tools\nare here.\nOne\nTwo – three");
        assert_eq!(html_to_text("plain  text\n\n\nnext"), "plain text\nnext");
        assert_eq!(html_to_text("AT&T and R&D; 5 < 6"), "AT&T and R&D; 5 < 6");
    }

    #[test]
    fn links_lose_what_does_not_identify_the_page() {
        let a = canonical_url("https://www.Example.org/post/7/?utm_source=x&b=2&a=1#top").unwrap();
        assert_eq!(a, "example.org/post/7?a=1&b=2");
        assert_eq!(canonical_url("http://example.org/post/7?a=1&b=2&fbclid=9"), Some(a));
        assert_eq!(canonical_url("mailto:ada@example.org"), None);
        assert_eq!(canonical_url("javascript:alert(1)"), None);
    }

    #[test]
    fn alike_titles_are_found_and_short_ones_are_not() {
        let a = title_words("OpenAI releases GPT-6 with a larger context window");
        let b = title_words("OpenAI releases GPT-6 with larger context window | Hacker News");
        let c = title_words("Anthropic releases Claude with larger context window");
        assert!(title_likeness(&a, &b) >= SAME_STORY, "{}", title_likeness(&a, &b));
        assert!(title_likeness(&a, &c) < SAME_STORY, "{}", title_likeness(&a, &c));
        let said = "Reply to prize@claims.example or visit https://x.example/win now, at 5 @ noon.";
        assert_eq!(without_addresses(said), "Reply to [address removed] or visit [address removed] now, at 5 @ noon.");
        assert_eq!(title_likeness(&title_words("Release notes"), &title_words("Release notes")), 0.0);
    }

    #[test]
    fn private_addresses_are_refused() {
        for bad in
            ["http://localhost/x", "http://127.0.0.1:8080/", "http://192.168.1.4/", "http://[::1]/", "http://nas/"]
        {
            assert!(check_public(&Url::parse(bad).unwrap()).is_err(), "{bad}");
        }
        assert!(check_public(&Url::parse("https://example.org/").unwrap()).is_ok());
    }

    #[test]
    fn clip_cuts_on_characters() {
        assert_eq!(clip("héllo wörld", 6), "héllo…");
        assert_eq!(clip("short", 10), "short");
    }
}
