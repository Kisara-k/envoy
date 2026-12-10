//! OAuth 2.0 for a desktop app: PKCE, a loopback redirect on 127.0.0.1, code exchange and refresh.
//! https://developers.google.com/identity/protocols/oauth2/native-app
//!
//! Refresh tokens go to the [`SecretStore`]; access tokens stay in memory.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Notify;
use url::Url;

use crate::error::{Error, Result};
use crate::model::{Endpoints, GMAIL_SCOPE, OAuthClient};
use crate::vault::SecretStore;

const CLIENT_KEY: &str = "oauth-client";
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(300);

fn token_key(account_id: &str) -> String {
    format!("refresh-token:{account_id}")
}

pub(crate) struct Auth {
    http: reqwest::Client,
    endpoints: Endpoints,
    secrets: Arc<dyn SecretStore>,
    access: Mutex<HashMap<String, (String, Instant)>>,
    /// One refresh at a time, so parallel requests share its result.
    refresh_lock: tokio::sync::Mutex<()>,
    sign_in_lock: tokio::sync::Mutex<()>,
    cancel: Notify,
}

/// What a completed sign-in yields, before the account is known.
pub(crate) struct Grant {
    pub access_token: String,
    pub refresh_token: String,
    expires_in: u64,
}

#[derive(Deserialize)]
struct TokenReply {
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
    scope: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

impl Auth {
    pub fn new(http: reqwest::Client, endpoints: Endpoints, secrets: Arc<dyn SecretStore>) -> Self {
        Self {
            http,
            endpoints,
            secrets,
            access: Mutex::new(HashMap::new()),
            refresh_lock: tokio::sync::Mutex::new(()),
            sign_in_lock: tokio::sync::Mutex::new(()),
            cancel: Notify::new(),
        }
    }

    pub fn client(&self) -> Result<Option<OAuthClient>> {
        match self.secrets.get(CLIENT_KEY)? {
            Some(json) => Ok(Some(serde_json::from_str(&json)?)),
            None => Ok(None),
        }
    }

    pub fn set_client(&self, client: &OAuthClient) -> Result<()> {
        self.secrets.set(CLIENT_KEY, &serde_json::to_string(client)?)
    }

    fn require_client(&self) -> Result<OAuthClient> {
        self.client()?.ok_or(Error::NeedsClient)
    }

    /// Runs the whole browser sign-in. `open` receives the URL to show the owner. Ends with an error
    /// after five minutes, on `cancel_sign_in`, or when Google reports a refusal.
    pub async fn sign_in(&self, login_hint: Option<&str>, open: &(dyn Fn(&str) + Send + Sync)) -> Result<Grant> {
        let client = self.require_client()?;
        let _one = self
            .sign_in_lock
            .try_lock()
            .map_err(|_| Error::Other("A sign-in is already waiting in your browser".into()))?;

        let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(Error::other)?;
        let port = listener.local_addr().map_err(Error::other)?.port();
        let redirect_uri = format!("http://127.0.0.1:{port}");

        let verifier = random_token();
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let state = random_token();

        let mut url = Url::parse(&self.endpoints.auth_url).map_err(Error::other)?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("client_id", &client.client_id)
                .append_pair("redirect_uri", &redirect_uri)
                .append_pair("response_type", "code")
                .append_pair("scope", GMAIL_SCOPE)
                .append_pair("code_challenge", &challenge)
                .append_pair("code_challenge_method", "S256")
                .append_pair("state", &state)
                .append_pair("access_type", "offline");
            match login_hint {
                // Consent is always asked so Google returns a refresh token on a repeat sign-in.
                Some(hint) => q.append_pair("prompt", "consent").append_pair("login_hint", hint),
                None => q.append_pair("prompt", "consent select_account"),
            };
        }
        open(url.as_str());

        let code = tokio::select! {
            r = wait_for_code(&listener, &state) => r?,
            _ = self.cancel.notified() => return Err(Error::Cancelled),
            _ = tokio::time::sleep(SIGN_IN_TIMEOUT) => {
                return Err(Error::Other("Sign-in timed out. Start it again when you are ready".into()));
            }
        };
        drop(listener);

        let mut form = vec![
            ("grant_type", "authorization_code".to_string()),
            ("code", code),
            ("client_id", client.client_id.clone()),
            ("redirect_uri", redirect_uri),
            ("code_verifier", verifier),
        ];
        if let Some(secret) = &client.client_secret {
            form.push(("client_secret", secret.clone()));
        }
        let reply = self.token_request(&form).await?;
        if let Some(err) = reply.error {
            let detail = reply.error_description.unwrap_or(err);
            return Err(Error::Other(format!("Google refused the sign-in: {detail}")));
        }
        // With granular consent the owner can untick the permission; nothing works without it.
        if !reply.scope.as_deref().unwrap_or(GMAIL_SCOPE).split(' ').any(|s| s == GMAIL_SCOPE) {
            return Err(Error::Other(
                "Permission to read and manage mail was not granted. Sign in again and leave it ticked".into(),
            ));
        }
        match (reply.access_token, reply.refresh_token) {
            (Some(access_token), Some(refresh_token)) => {
                Ok(Grant { access_token, refresh_token, expires_in: reply.expires_in.unwrap_or(3600) })
            }
            _ => Err(Error::Other("Google did not return a refresh token".into())),
        }
    }

    pub fn cancel_sign_in(&self) {
        self.cancel.notify_waiters();
    }

    /// Stores a finished sign-in under its account.
    pub fn adopt(&self, account_id: &str, grant: Grant) -> Result<()> {
        self.secrets.set(&token_key(account_id), &grant.refresh_token)?;
        self.remember(account_id, grant.access_token, grant.expires_in);
        Ok(())
    }

    fn remember(&self, account_id: &str, token: String, expires_in: u64) {
        // Renew a minute early so a request never starts with a token about to lapse.
        let until = Instant::now() + Duration::from_secs(expires_in.saturating_sub(60));
        self.access.lock().unwrap().insert(account_id.into(), (token, until));
    }

    fn cached(&self, account_id: &str) -> Option<String> {
        let map = self.access.lock().unwrap();
        map.get(account_id).filter(|(_, until)| *until > Instant::now()).map(|(t, _)| t.clone())
    }

    pub fn invalidate(&self, account_id: &str) {
        self.access.lock().unwrap().remove(account_id);
    }

    pub async fn access_token(&self, account_id: &str) -> Result<String> {
        if let Some(t) = self.cached(account_id) {
            return Ok(t);
        }
        let _one = self.refresh_lock.lock().await;
        if let Some(t) = self.cached(account_id) {
            return Ok(t);
        }
        let client = self.require_client()?;
        let refresh =
            self.secrets.get(&token_key(account_id))?.ok_or_else(|| Error::NeedsSignIn(account_id.to_string()))?;
        let mut form = vec![
            ("grant_type", "refresh_token".to_string()),
            ("refresh_token", refresh),
            ("client_id", client.client_id.clone()),
        ];
        if let Some(secret) = &client.client_secret {
            form.push(("client_secret", secret.clone()));
        }
        let reply = self.token_request(&form).await?;
        match (reply.access_token, reply.error.as_deref()) {
            (Some(token), _) => {
                self.remember(account_id, token.clone(), reply.expires_in.unwrap_or(3600));
                Ok(token)
            }
            // Revoked, expired, or the password changed: only a new sign-in helps.
            (None, Some("invalid_grant")) => Err(Error::NeedsSignIn(account_id.to_string())),
            (None, Some("invalid_client" | "unauthorized_client")) => Err(Error::Other(
                "Google did not accept the OAuth client. Check the client ID and secret in Settings".into(),
            )),
            (None, other) => Err(Error::Other(format!(
                "Google could not renew access: {}",
                reply.error_description.as_deref().or(other).unwrap_or("unknown error")
            ))),
        }
    }

    async fn token_request(&self, form: &[(&str, String)]) -> Result<TokenReply> {
        let resp = self.http.post(&self.endpoints.token_url).form(form).send().await?;
        let status = resp.status();
        if status.is_server_error() {
            return Err(Error::Offline(format!("sign-in service error {}", status.as_u16())));
        }
        resp.json::<TokenReply>().await.map_err(|_| Error::Other("Unexpected sign-in reply from Google".into()))
    }

    /// Forgets the account's credential, and asks Google to revoke it (best effort).
    pub async fn forget(&self, account_id: &str) -> Result<()> {
        self.invalidate(account_id);
        let key = token_key(account_id);
        if let Some(refresh) = self.secrets.get(&key)? {
            let _ = self.http.post(&self.endpoints.revoke_url).form(&[("token", refresh)]).send().await;
        }
        self.secrets.delete(&key)
    }
}

fn random_token() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}

/// Accepts browser requests on the loopback port until one carries our `state`. Anything else
/// (a favicon request, another program probing the port) gets a 404 and is ignored.
async fn wait_for_code(listener: &TcpListener, state: &str) -> Result<String> {
    loop {
        let (mut sock, _) = listener.accept().await.map_err(Error::other)?;
        let mut buf = vec![0u8; 8192];
        let n = match tokio::time::timeout(Duration::from_secs(5), sock.read(&mut buf)).await {
            Ok(Ok(n)) => n,
            _ => continue,
        };
        let request = String::from_utf8_lossy(&buf[..n]);
        let path = request.split_whitespace().nth(1).unwrap_or("/");
        let Ok(url) = Url::parse(&format!("http://127.0.0.1{path}")) else { continue };
        let param = |name: &str| url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());

        if param("state").as_deref() != Some(state) {
            respond(&mut sock, "404 Not Found", "Nothing here.").await;
            continue;
        }
        if let Some(err) = param("error") {
            respond(&mut sock, "200 OK", "Sign-in was not completed. You can close this tab and return to Mailroom.")
                .await;
            return Err(if err == "access_denied" {
                Error::Cancelled
            } else {
                Error::Other(format!("Google refused the sign-in: {err}"))
            });
        }
        if let Some(code) = param("code") {
            respond(&mut sock, "200 OK", "Account connected. You can close this tab and return to Mailroom.").await;
            return Ok(code);
        }
        respond(&mut sock, "400 Bad Request", "Missing code.").await;
    }
}

async fn respond(sock: &mut tokio::net::TcpStream, status: &str, text: &str) {
    let body = format!(
        "<!doctype html><meta charset=utf-8><title>Mailroom</title>\
         <body style=\"font:16px 'Segoe UI',system-ui,sans-serif;background:#131514;color:#f3f6f4;\
         display:grid;place-items:center;height:100vh;margin:0\"><p>{text}</p></body>"
    );
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
    let _ = sock.shutdown().await;
}

/// Reads an OAuth client from what the owner pastes: the JSON file Google offers for download
/// (`{"installed": {"client_id": ..., "client_secret": ...}}`) or a bare client ID.
pub(crate) fn parse_client(text: &str, secret: Option<&str>) -> Result<OAuthClient> {
    let text = text.trim();
    let clean = |s: &str| Some(s.trim().to_string()).filter(|s| !s.is_empty());
    if text.starts_with('{') {
        let v: serde_json::Value =
            serde_json::from_str(text).map_err(|_| Error::Other("That is not valid JSON".into()))?;
        let inner = v.get("installed").or_else(|| v.get("web")).unwrap_or(&v);
        if v.get("web").is_some() {
            return Err(Error::Other(
                "This client is of type Web application. Create one of type Desktop app instead".into(),
            ));
        }
        let id = inner.get("client_id").and_then(|x| x.as_str()).and_then(clean);
        let sec = inner.get("client_secret").and_then(|x| x.as_str()).and_then(clean);
        return match id {
            Some(client_id) => Ok(OAuthClient { client_id, client_secret: sec }),
            None => Err(Error::Other("The JSON has no client_id".into())),
        };
    }
    if !text.ends_with(".apps.googleusercontent.com") {
        return Err(Error::Other("A client ID ends with .apps.googleusercontent.com".into()));
    }
    Ok(OAuthClient { client_id: text.to_string(), client_secret: secret.and_then(clean) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_downloaded_json_and_bare_id() {
        let json = r#"{"installed":{"client_id":"1-a.apps.googleusercontent.com","client_secret":"s3"}}"#;
        let c = parse_client(json, None).unwrap();
        assert_eq!(c.client_id, "1-a.apps.googleusercontent.com");
        assert_eq!(c.client_secret.as_deref(), Some("s3"));

        let c = parse_client(" 1-a.apps.googleusercontent.com ", Some(" ")).unwrap();
        assert_eq!(c.client_secret, None);
        assert!(parse_client("hello", None).is_err());
        assert!(parse_client(r#"{"web":{"client_id":"x"}}"#, None).is_err());
    }
}
