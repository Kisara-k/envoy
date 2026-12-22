//! Commands the front end calls. Each maps onto one `MailService` operation; `src/core/api.ts`
//! mirrors this file by hand, so change both together.

use std::sync::Arc;

use envoy_mail::{Account, Action, Error, MailService, Mailbox, ThreadDetail, ThreadPage, View};
use tauri::State;

type Service<'a> = State<'a, Arc<MailService>>;
type Result<T> = std::result::Result<T, Error>;

#[tauri::command]
pub fn client_ready(service: Service<'_>) -> Result<bool> {
    service.oauth_client_ready()
}

#[tauri::command]
pub fn set_client(service: Service<'_>, text: String, secret: Option<String>) -> Result<()> {
    service.set_oauth_client(&text, secret.as_deref())
}

#[tauri::command]
pub async fn sign_in(
    service: Service<'_>,
    digest: State<'_, Arc<envoy_digest::DigestService>>,
    hint: Option<String>,
) -> Result<Account> {
    let open = |url: &str| {
        let _ = tauri_plugin_opener::open_url(url, None::<&str>);
    };
    let account = service.sign_in(hint.as_deref(), &open).await?;
    // The account gets its source. The sign-in stands even when that fails; the next run retries.
    let _ = digest.sync_accounts();
    Ok(account)
}

#[tauri::command]
pub fn cancel_sign_in(service: Service<'_>) {
    service.cancel_sign_in();
}

#[tauri::command]
pub fn list_accounts(service: Service<'_>) -> Result<Vec<Account>> {
    service.list_accounts()
}

#[tauri::command]
pub async fn remove_account(
    digest: State<'_, Arc<envoy_digest::DigestService>>,
    account: String,
) -> std::result::Result<(), envoy_digest::Error> {
    // Through the digest service, so that what was collected from the account goes with it.
    digest.forget_account(&account).await
}

#[tauri::command]
pub async fn mailbox(service: Service<'_>, account: String) -> Result<Mailbox> {
    service.mailbox(&account).await
}

#[tauri::command]
pub async fn list_threads(service: Service<'_>, view: View, cursor: Option<String>) -> Result<ThreadPage> {
    service.list_threads(&view, cursor.as_deref()).await
}

#[tauri::command]
pub async fn get_thread(
    service: Service<'_>,
    account: String,
    thread: String,
    show_remote: bool,
) -> Result<ThreadDetail> {
    service.get_thread(&account, &thread, show_remote).await
}

#[tauri::command]
pub async fn modify_thread(service: Service<'_>, account: String, thread: String, action: Action) -> Result<()> {
    service.modify_thread(&account, &thread, action).await
}

/// Opens a link from a message in the system browser. Only web and mail links: other schemes
/// (`file:`, `search-ms:` and the like) can start programs on Windows.
#[tauri::command]
pub fn open_link(url: String) -> Result<()> {
    if !is_safe_link(&url) {
        return Err(Error::Other("Only web and email links can be opened".into()));
    }
    tauri_plugin_opener::open_url(&url, None::<&str>).map_err(|e| Error::Other(format!("Could not open the link: {e}")))
}

fn is_safe_link(url: &str) -> bool {
    let lower = url.trim_start().to_ascii_lowercase();
    ["https://", "http://", "mailto:"].iter().any(|scheme| lower.starts_with(scheme))
}

#[cfg(test)]
mod tests {
    use super::is_safe_link;

    #[test]
    fn only_web_and_mail_links_open() {
        assert!(is_safe_link("https://example.org/a?b=c"));
        assert!(is_safe_link("MAILTO:ada@example.org"));
        for bad in [
            "file:///C:/Windows/system32/calc.exe",
            "search-ms:query=x",
            "javascript:alert(1)",
            "ms-msdt:/id",
            "C:\\x.exe",
            "",
        ] {
            assert!(!is_safe_link(bad), "{bad}");
        }
    }
}
