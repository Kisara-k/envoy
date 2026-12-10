//! Turns Gmail's message payload into something readable: decoded headers, addresses, a text body,
//! an HTML body and the list of attachments.

use base64::Engine;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use encoding_rs::{Encoding, UTF_8};

use crate::gmail::Part;
use crate::model::{Address, Attachment};

const LENIENT: GeneralPurposeConfig =
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
const B64_URL: GeneralPurpose = GeneralPurpose::new(&alphabet::URL_SAFE, LENIENT);
const B64_STD: GeneralPurpose = GeneralPurpose::new(&alphabet::STANDARD, LENIENT);

#[derive(Default)]
pub(crate) struct Bodies {
    pub text: Option<String>,
    pub html: Option<String>,
    pub attachments: Vec<Attachment>,
}

pub(crate) fn header<'a>(part: &'a Part, name: &str) -> Option<&'a str> {
    part.headers.iter().find(|h| h.name.eq_ignore_ascii_case(name)).map(|h| h.value.as_str())
}

/// Walks the MIME tree: the first plain and first HTML part are the bodies, named parts are attachments.
pub(crate) fn bodies(payload: &Part) -> Bodies {
    let mut out = Bodies::default();
    walk(payload, &mut out);
    out
}

fn walk(part: &Part, out: &mut Bodies) {
    if !part.filename.is_empty() {
        out.attachments.push(Attachment {
            filename: decode_words(&part.filename),
            mime_type: part.mime_type.clone(),
            size: part.body.size,
        });
    } else if let Some(data) = &part.body.data {
        let slot = match part.mime_type.as_str() {
            "text/plain" => Some(&mut out.text),
            "text/html" => Some(&mut out.html),
            _ => None,
        };
        if let Some(slot) = slot.filter(|s| s.is_none()) {
            *slot = Some(decode_text(data, header(part, "Content-Type")));
        }
    }
    for child in &part.parts {
        walk(child, out);
    }
}

fn decode_text(data: &str, content_type: Option<&str>) -> String {
    let bytes = B64_URL.decode(data.trim()).unwrap_or_default();
    let charset = content_type.and_then(|ct| {
        ct.split(';').skip(1).find_map(|p| {
            let (k, v) = p.split_once('=')?;
            k.trim().eq_ignore_ascii_case("charset").then(|| v.trim().trim_matches('"').to_string())
        })
    });
    let encoding = charset.and_then(|c| Encoding::for_label(c.as_bytes())).unwrap_or(UTF_8);
    encoding.decode(&bytes).0.into_owned()
}

/// Decodes RFC 2047 encoded words (`=?UTF-8?B?...?=`) in a header value. Plain text passes through.
pub(crate) fn decode_words(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    let mut after_word = false;
    while let Some(start) = rest.find("=?") {
        let (before, candidate) = rest.split_at(start);
        match decode_word(candidate) {
            Some((text, len)) => {
                // White space between two encoded words is not part of the text.
                if !(after_word && before.chars().all(char::is_whitespace)) {
                    out.push_str(before);
                }
                out.push_str(&text);
                rest = &candidate[len..];
                after_word = true;
            }
            None => {
                out.push_str(before);
                out.push_str("=?");
                rest = &candidate[2..];
                after_word = false;
            }
        }
    }
    out.push_str(rest);
    out
}

fn decode_word(s: &str) -> Option<(String, usize)> {
    let mut fields = s[2..].splitn(3, '?');
    let (charset, kind, tail) = (fields.next()?, fields.next()?, fields.next()?);
    let end = tail.find("?=")?;
    let text = &tail[..end];
    if charset.is_empty() || text.contains(' ') {
        return None;
    }
    let bytes = match kind {
        "B" | "b" => B64_STD.decode(text).ok()?,
        "Q" | "q" => q_decode(text),
        _ => return None,
    };
    let label = charset.split('*').next().unwrap_or(charset);
    let encoding = Encoding::for_label(label.as_bytes()).unwrap_or(UTF_8);
    let len = 2 + charset.len() + 1 + kind.len() + 1 + end + 2;
    Some((encoding.decode(&bytes).0.into_owned(), len))
}

fn q_decode(text: &str) -> Vec<u8> {
    let raw = text.as_bytes();
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        match raw[i] {
            b'_' => out.push(b' '),
            b'=' if i + 2 < raw.len() => {
                let hex = std::str::from_utf8(&raw[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
                match hex {
                    Some(b) => {
                        out.push(b);
                        i += 2;
                    }
                    None => out.push(b'='),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    out
}

/// Parses an address list header (`"Ada L." <ada@x.org>, bob@y.org`).
pub(crate) fn addresses(value: &str) -> Vec<Address> {
    let mut list = Vec::new();
    let (mut start, mut quoted, mut angle) = (0, false, false);
    let mut push = |piece: &str| {
        if let Some(a) = address(piece) {
            list.push(a);
        }
    };
    for (i, c) in value.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '<' if !quoted => angle = true,
            '>' if !quoted => angle = false,
            ',' if !quoted && !angle => {
                push(&value[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    push(&value[start..]);
    list
}

fn address(piece: &str) -> Option<Address> {
    let piece = piece.trim();
    if piece.is_empty() {
        return None;
    }
    let (name, email) = match (piece.rfind('<'), piece.rfind('>')) {
        (Some(l), Some(r)) if l < r => (piece[..l].trim(), piece[l + 1..r].trim()),
        _ => ("", piece),
    };
    let name = decode_words(name.trim_matches('"').trim()).replace("\\\"", "\"");
    Some(Address { name, email: email.to_string() })
}

/// The name to show for a person: their display name, or the part of the address before the @.
pub(crate) fn display_name(a: &Address) -> String {
    if !a.name.is_empty() {
        return a.name.clone();
    }
    a.email.split('@').next().unwrap_or(&a.email).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_encoded_words() {
        assert_eq!(decode_words("=?UTF-8?B?Q2Fmw6k=?= menu"), "Café menu");
        assert_eq!(decode_words("=?iso-8859-1?Q?Caf=E9_au_lait?="), "Café au lait");
        assert_eq!(decode_words("=?UTF-8?Q?a?= =?UTF-8?Q?b?="), "ab");
        assert_eq!(decode_words("plain =? text"), "plain =? text");
    }

    #[test]
    fn parses_address_lists() {
        let list = addresses(r#""Lovelace, Ada" <ada@x.org>, bob@y.org, =?UTF-8?B?Q2Fmw6k=?= <c@z.org>"#);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0], Address { name: "Lovelace, Ada".into(), email: "ada@x.org".into() });
        assert_eq!(display_name(&list[1]), "bob");
        assert_eq!(list[2].name, "Café");
    }
}
