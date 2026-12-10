//! AC4, and AC6 through the service.

mod support;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use mailroom_core::View;
use serde_json::json;
use support::{FakeGoogle, FakeMessage, FakeThread, ready};

const ADA: &str = "ada@example.org";

fn b64(text: &str) -> String {
    URL_SAFE_NO_PAD.encode(text)
}

fn conversation() -> FakeThread {
    let html = r#"<div style="color:#222">Your <b>invoice</b> is attached.
        <img src="https://track.example/open.gif" width="1" height="1">
        <script>document.location='https://evil.example'</script>
        <a href="https://shop.example/invoice/7" onclick="x()">View online</a></div>"#;
    let multipart = json!({
        "mimeType": "multipart/mixed", "filename": "",
        "headers": [
            { "name": "From", "value": "=?UTF-8?B?Q2Fmw6k=?= Shop <billing@shop.example>" },
            { "name": "To", "value": "Ada <ada@example.org>, \"Lovelace, A.\" <al@example.org>" },
            { "name": "Cc", "value": "accounts@example.org" },
            { "name": "Subject", "value": "=?UTF-8?Q?Invoice_n=C2=BA_7?=" },
        ],
        "body": { "size": 0 },
        "parts": [
            { "mimeType": "multipart/alternative", "filename": "", "headers": [], "body": { "size": 0 }, "parts": [
                { "mimeType": "text/plain", "filename": "",
                  "headers": [{ "name": "Content-Type", "value": "text/plain; charset=\"iso-8859-1\"" }],
                  "body": { "size": 30, "data": URL_SAFE_NO_PAD.encode(b"Your invoice is attached. Caf\xe9") } },
                { "mimeType": "text/html", "filename": "",
                  "headers": [{ "name": "Content-Type", "value": "text/html; charset=UTF-8" }],
                  "body": { "size": html.len(), "data": b64(html) } },
            ] },
            { "mimeType": "application/pdf", "filename": "invoice-7.pdf", "headers": [],
              "body": { "size": 48213, "attachmentId": "att-1" } },
        ],
    });
    FakeThread {
        id: "t1".into(),
        history_id: 5,
        messages: vec![
            FakeMessage {
                id: "m1".into(),
                labels: vec!["INBOX".into(), "UNREAD".into()],
                date_ms: 1_000,
                from: "=?UTF-8?B?Q2Fmw6k=?= Shop <billing@shop.example>".into(),
                subject: "=?UTF-8?Q?Invoice_n=C2=BA_7?=".into(),
                snippet: "Your invoice is attached &amp; ready".into(),
                payload: Some(multipart),
            },
            FakeMessage {
                id: "m2".into(),
                labels: vec!["SENT".into()],
                date_ms: 2_000,
                from: "Ada <ada@example.org>".into(),
                subject: "Re: Invoice".into(),
                snippet: "Thanks, paid.".into(),
                payload: None,
            },
        ],
    }
}

#[tokio::test]
async fn a_conversation_opens_with_every_message_decoded() {
    let fake = FakeGoogle::start();
    fake.add_account(ADA, vec![conversation()]);
    let (service, _dir, _secrets) = ready(&fake);
    fake.connect(&service, ADA).await;

    // The list row: decoded subject and names, dated by its newest inbox message, not the reply.
    let page = service.list_threads(&View::inbox(), None).await.unwrap();
    let row = &page.threads[0];
    assert_eq!(row.subject, "Invoice nº 7");
    assert_eq!(row.senders, ["Café Shop", "Ada"]);
    assert_eq!((row.message_count, row.date_ms, row.unread), (2, 1_000, true));
    assert_eq!(row.snippet, "Thanks, paid.");

    let thread = service.get_thread(ADA, "t1", false).await.unwrap();
    assert_eq!(thread.subject, "Invoice nº 7");
    assert_eq!(thread.messages.len(), 2);

    let first = &thread.messages[0];
    assert_eq!((first.from.name.as_str(), first.from.email.as_str()), ("Café Shop", "billing@shop.example"));
    assert_eq!(first.to.len(), 2);
    assert_eq!(first.to[1].name, "Lovelace, A.");
    assert_eq!(first.cc[0].email, "accounts@example.org");
    assert_eq!(first.date_ms, 1_000);
    assert_eq!(first.snippet, "Your invoice is attached & ready");
    assert_eq!(first.body_text.as_deref(), Some("Your invoice is attached. Café"));
    assert!(first.unread);
    assert_eq!(first.attachments.len(), 1);
    assert_eq!((first.attachments[0].filename.as_str(), first.attachments[0].size), ("invoice-7.pdf", 48213));

    // AC6: safe by default, with the remote image held back.
    let html = first.body_html.as_deref().unwrap();
    assert!(html.contains("<b>invoice</b>") && html.contains(r#"href="https://shop.example/invoice/7""#));
    assert!(!html.contains("script") && !html.contains("onclick") && !html.contains("track.example"));
    assert!(first.remote_blocked);

    let second = &thread.messages[1];
    assert_eq!(second.body_text.as_deref(), Some("Thanks, paid."));
    assert_eq!(second.body_html, None);
    assert!(!second.remote_blocked && second.attachments.is_empty());

    // Asking for remote content brings the image back, still without scripts, from the cached copy.
    fake.lock().log.clear();
    let shown = service.get_thread(ADA, "t1", true).await.unwrap();
    let html = shown.messages[0].body_html.as_deref().unwrap();
    assert!(html.contains("https://track.example/open.gif") && !html.contains("script"));
    assert!(!shown.messages[0].remote_blocked);
    assert_eq!(fake.lock().count("format=full"), 0, "an unchanged conversation is not fetched twice");
}

#[tokio::test]
async fn a_missing_conversation_is_not_found() {
    let fake = FakeGoogle::start();
    fake.add_account(ADA, vec![]);
    let (service, _dir, _secrets) = ready(&fake);
    fake.connect(&service, ADA).await;
    assert_eq!(service.get_thread(ADA, "nope", false).await.unwrap_err().kind(), "not_found");
}
