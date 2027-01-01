//! The one programmatic interface to mail. No window, HTTP or SQL details leak out of it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::future::Future;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use futures::StreamExt;
use futures::future::join_all;
use serde::{Deserialize, Serialize};

use crate::auth::{self, Auth};
use crate::error::{Error, Result};
use crate::gmail::{Gmail, PAGE_SIZE, RawMessage, RawThread, ThreadRef};
use crate::mime;
use crate::model::*;
use crate::sanitize;
use crate::store::{Store, Table};
use crate::vault::SecretStore;

/// Labels that undoing a move to the bin leaves alone: Gmail sets the first two itself, and read and
/// starred are the owner's to change while the conversation is in the bin.
const NOT_RESTORED: [&str; 4] = ["SENT", "DRAFT", "UNREAD", "STARRED"];

/// Conversations fetched at once when a list has rows that are not cached yet.
const FETCH_CONCURRENCY: usize = 6;
/// A list call stops asking for more pages after this many rounds, whatever it has by then.
const MAX_ROUNDS: usize = 4;

/// Message ids with their labels.
type MessageLabels = Vec<(String, Vec<String>)>;

pub struct Config {
    pub data_dir: PathBuf,
    pub endpoints: Endpoints,
    pub secrets: Arc<dyn SecretStore>,
}

pub struct MailService {
    auth: Auth,
    gmail: Gmail,
    store: Store,
    /// While set, nothing in the owner's mail is changed. Starts set, so a fault in reading the
    /// owner's setting leaves mail untouched.
    read_only: AtomicBool,
    /// By account and conversation: each message with the labels it had when it was moved to the bin.
    binned: Mutex<HashMap<(String, String), MessageLabels>>,
}

/// A list row as cached: the summary plus each message's date and labels, from which the date
/// that matters for a given view is worked out.
#[derive(Serialize, Deserialize, Clone)]
struct CachedSummary {
    summary: ThreadSummary,
    messages: Vec<(i64, Vec<String>)>,
}

impl CachedSummary {
    /// The summary as a view shows it: dated by the newest message carrying the view's label.
    fn for_view(&self, view: &View) -> ThreadSummary {
        let newest = |only: Option<&str>| {
            self.messages
                .iter()
                .filter(|(_, labels)| only.is_none_or(|l| labels.iter().any(|x| x == l)))
                .map(|(date, _)| *date)
                .max()
        };
        let mut summary = self.summary.clone();
        summary.date_ms = newest(view.label.as_deref()).or_else(|| newest(None)).unwrap_or(0);
        summary
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Cursor {
    accounts: Vec<AccountCursor>,
}

/// Where one account stands in a list: its Gmail page token and the rows fetched but not shown yet.
#[derive(Serialize, Deserialize)]
struct AccountCursor {
    id: String,
    page: Option<String>,
    done: bool,
    held: Vec<String>,
}

struct Page {
    rows: Vec<ThreadSummary>,
    next: Option<String>,
}

impl MailService {
    pub fn open(config: Config) -> Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent("Envoy")
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(Error::other)?;
        Ok(Self {
            gmail: Gmail::new(http.clone(), &config.endpoints.api_base),
            auth: Auth::new(http, config.endpoints, config.secrets),
            store: Store::open(&config.data_dir)?,
            read_only: AtomicBool::new(true),
            binned: Mutex::default(),
        })
    }

    /// Read-only mode: while on, `modify_thread` refuses before anything reaches Gmail.
    pub fn set_read_only(&self, on: bool) {
        self.read_only.store(on, Ordering::SeqCst);
    }

    pub fn read_only(&self) -> bool {
        self.read_only.load(Ordering::SeqCst)
    }

    // Accounts

    /// Whether the owner has supplied the Google OAuth client that sign-in needs.
    pub fn oauth_client_ready(&self) -> Result<bool> {
        Ok(self.auth.client()?.is_some())
    }

    /// Accepts the JSON file Google offers for a Desktop client, or a client ID with its secret.
    pub fn set_oauth_client(&self, text: &str, secret: Option<&str>) -> Result<()> {
        self.auth.set_client(&auth::parse_client(text, secret)?)
    }

    /// Connects an account (or reconnects one that needs it) by sign-in in the browser. `open` is
    /// given the URL to show; the call returns when the owner finishes, cancels, or five minutes pass.
    pub async fn sign_in(&self, login_hint: Option<&str>, open: &(dyn Fn(&str) + Send + Sync)) -> Result<Account> {
        let grant = self.auth.sign_in(login_hint, open).await?;
        let email = self.gmail.profile(&grant.access_token).await?.email_address;
        let id = email.to_lowercase();
        self.auth.adopt(&id, grant)?;
        self.store.upsert_account(&id, &email, now_ms())?;
        Ok(Account { id, email, needs_sign_in: false })
    }

    pub fn cancel_sign_in(&self) {
        self.auth.cancel_sign_in();
    }

    pub fn list_accounts(&self) -> Result<Vec<Account>> {
        self.store.accounts()
    }

    /// Removes the account, its credential and everything cached for it.
    pub async fn remove_account(&self, account_id: &str) -> Result<()> {
        self.auth.forget(account_id).await?;
        self.binned.lock().unwrap().retain(|(account, _), _| account != account_id);
        self.store.remove_account(account_id)
    }

    /// Unread count of the inbox and the account's labels.
    pub async fn mailbox(&self, account_id: &str) -> Result<Mailbox> {
        let (labels, inbox) = self
            .with_token(account_id, |t| async move {
                let labels = self.gmail.labels(&t).await?;
                let inbox = self.gmail.label(&t, "INBOX").await?;
                Ok((labels, inbox))
            })
            .await?;
        let mut labels: Vec<Label> =
            labels.into_iter().map(|l| Label { system: l.kind != "user", id: l.id, name: l.name }).collect();
        labels.sort_by_key(|l| l.name.to_lowercase());
        Ok(Mailbox { account_id: account_id.to_string(), inbox_unread: inbox.threads_unread, labels })
    }

    // Lists

    /// Conversations of a view, newest first, merged across accounts. Without a cursor this is the
    /// newest page and always asks Gmail; with the cursor of an earlier page it continues below it.
    /// An account that fails is named in `errors` and the others are still returned; when nothing
    /// could be fetched, the last known list is returned with `stale` set.
    pub async fn list_threads(&self, view: &View, cursor: Option<&str>) -> Result<ThreadPage> {
        let first_page = cursor.is_none();
        let mut state: Cursor = match cursor {
            Some(text) => {
                serde_json::from_str(text).map_err(|_| Error::Other("That list position is no longer valid".into()))?
            }
            None => {
                let ids = match &view.account {
                    Some(id) => vec![id.clone()],
                    None => self.store.accounts()?.into_iter().map(|a| a.id).collect(),
                };
                Cursor {
                    accounts: ids
                        .into_iter()
                        .map(|id| AccountCursor { id, page: None, done: false, held: vec![] })
                        .collect(),
                }
            }
        };

        // Rows fetched and waiting to be shown, per account, newest first.
        let mut held: Vec<Vec<ThreadSummary>> = Vec::new();
        for account in &state.accounts {
            let mut rows = Vec::new();
            for thread_id in &account.held {
                if let Some(c) = self.cached_summary(&account.id, thread_id, None)? {
                    rows.push(c.for_view(view));
                }
            }
            held.push(rows);
        }

        let mut out: Vec<ThreadSummary> = Vec::new();
        let mut errors: Vec<AccountError> = Vec::new();
        for _ in 0..MAX_ROUNDS {
            let wanted: Vec<usize> =
                (0..state.accounts.len()).filter(|&i| !state.accounts[i].done && held[i].is_empty()).collect();
            if wanted.is_empty() {
                break;
            }
            // Built as a plain list first: the futures must be `Send` for the shell's commands.
            let mut fetches = Vec::with_capacity(wanted.len());
            for &i in &wanted {
                let account = &state.accounts[i];
                fetches.push(self.fetch_page(&account.id, view, account.page.as_deref()));
            }
            let pages = join_all(fetches).await;
            for (&i, page) in wanted.iter().zip(pages) {
                let account = &mut state.accounts[i];
                match page {
                    Ok(page) => {
                        held[i] = page.rows;
                        account.done = page.next.is_none();
                        account.page = page.next;
                    }
                    Err(e) => {
                        account.done = true;
                        errors.push(AccountError {
                            account_id: account.id.clone(),
                            kind: e.kind().to_string(),
                            message: e.to_string(),
                        });
                    }
                }
            }
            // Everything an account has not delivered yet is older than its oldest fetched row, so
            // rows at or above the newest such boundary cannot be overtaken by a later page.
            let boundary = (0..state.accounts.len())
                .filter(|&i| !state.accounts[i].done)
                .filter_map(|i| held[i].iter().map(|t| t.date_ms).min())
                .max();
            for rows in &mut held {
                let (ready, later): (Vec<_>, Vec<_>) =
                    rows.drain(..).partition(|t| boundary.is_none_or(|b| t.date_ms >= b));
                out.extend(ready);
                *rows = later;
            }
            if out.len() >= PAGE_SIZE as usize {
                break;
            }
        }
        out.sort_by(|a, b| {
            b.date_ms.cmp(&a.date_ms).then_with(|| a.account_id.cmp(&b.account_id)).then_with(|| a.id.cmp(&b.id))
        });

        for (account, rows) in state.accounts.iter_mut().zip(&held) {
            account.held = rows.iter().map(|t| t.id.clone()).collect();
        }
        let more = state.accounts.iter().any(|a| !a.done || !a.held.is_empty());
        let cursor = if more { Some(serde_json::to_string(&state)?) } else { None };

        let mut stale = false;
        if first_page {
            let key = view.key();
            if errors.is_empty() {
                self.store.put_list(&key, &serde_json::to_string(&out)?, now_ms())?;
            } else if let Some(json) = self.store.list(&key)? {
                // Fill in the accounts that failed from the last known list.
                let failed: HashSet<&str> = errors.iter().map(|e| e.account_id.as_str()).collect();
                let known: Vec<ThreadSummary> = serde_json::from_str(&json).unwrap_or_default();
                let before = out.len();
                out.extend(known.into_iter().filter(|t| failed.contains(t.account_id.as_str())));
                stale = out.len() > before;
                out.sort_by_key(|t| std::cmp::Reverse(t.date_ms));
            }
        }
        Ok(ThreadPage { threads: out, cursor, stale, errors })
    }

    async fn fetch_page(&self, account_id: &str, view: &View, page: Option<&str>) -> Result<Page> {
        let list = self
            .with_token(account_id, |t| async move {
                self.gmail.list_threads(&t, view.label.as_deref(), view.query.as_deref(), page).await
            })
            .await?;
        let mut fetches = Vec::with_capacity(list.threads.len());
        for r in &list.threads {
            fetches.push(self.summary(account_id, r));
        }
        let rows: Vec<Result<Option<CachedSummary>>> =
            futures::stream::iter(fetches).buffered(FETCH_CONCURRENCY).collect().await;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            if let Some(c) = row? {
                out.push(c.for_view(view));
            }
        }
        Ok(Page { rows: out, next: list.next_page_token })
    }

    fn cached_summary(
        &self,
        account_id: &str,
        thread_id: &str,
        history: Option<&str>,
    ) -> Result<Option<CachedSummary>> {
        Ok(self
            .store
            .thread(Table::Summary, account_id, thread_id)?
            .filter(|(h, _)| history.is_none_or(|want| want == h))
            .and_then(|(_, json)| serde_json::from_str(&json).ok()))
    }

    /// The list row for a conversation: from the cache when its history id is unchanged, otherwise
    /// fetched. `None` when the conversation vanished between the list and the fetch.
    async fn summary(&self, account_id: &str, r: &ThreadRef) -> Result<Option<CachedSummary>> {
        if let Some(hit) = self.cached_summary(account_id, &r.id, Some(&r.history_id))? {
            return Ok(Some(hit));
        }
        let raw =
            match self.with_token(account_id, |t| async move { self.gmail.thread_metadata(&t, &r.id).await }).await {
                Ok(raw) => raw,
                Err(Error::NotFound) => return Ok(None),
                Err(e) => return Err(e),
            };
        let cached = summarize(account_id, &raw, &r.history_id);
        self.store.put_thread(Table::Summary, account_id, &r.id, &r.history_id, &serde_json::to_string(&cached)?)?;
        Ok(Some(cached))
    }

    // Conversations

    /// A whole conversation. Remote content in message bodies is held back unless `show_remote`.
    /// When Gmail cannot be reached, the last fetched copy is returned if there is one.
    pub async fn get_thread(&self, account_id: &str, thread_id: &str, show_remote: bool) -> Result<ThreadDetail> {
        let current = self.store.thread(Table::Summary, account_id, thread_id)?.map(|(h, _)| h);
        let cached = self.store.thread(Table::Full, account_id, thread_id)?;
        let fresh = cached.as_ref().filter(|(h, _)| Some(h) == current.as_ref());
        let mut detail: ThreadDetail = match fresh {
            Some((_, json)) => serde_json::from_str(json)?,
            None => {
                let fetched =
                    self.with_token(account_id, |t| async move { self.gmail.thread_full(&t, thread_id).await }).await;
                match (fetched, cached) {
                    (Ok(raw), _) => {
                        let detail = detail_of(account_id, &raw);
                        let json = serde_json::to_string(&detail)?;
                        self.store.put_thread(Table::Full, account_id, thread_id, &raw.history_id, &json)?;
                        detail
                    }
                    (Err(Error::Offline(_)), Some((_, json))) => serde_json::from_str(&json)?,
                    (Err(e), _) => return Err(e),
                }
            }
        };
        for message in &mut detail.messages {
            if let Some(html) = message.body_html.take() {
                let clean = sanitize::clean(&html, show_remote);
                message.remote_blocked = clean.blocked;
                message.body_html = Some(clean.html);
            }
        }
        Ok(detail)
    }

    /// Applies an action to every message of a conversation.
    pub async fn modify_thread(&self, account_id: &str, thread_id: &str, action: Action) -> Result<()> {
        if self.read_only() {
            return Err(Error::ReadOnly);
        }
        let (add, remove): (&[&str], &[&str]) = match action {
            Action::MarkRead => (&[], &["UNREAD"]),
            Action::MarkUnread => (&["UNREAD"], &[]),
            Action::Star => (&["STARRED"], &[]),
            Action::Unstar => (&[], &["STARRED"]),
            Action::Archive => (&[], &["INBOX"]),
            Action::MoveToInbox | Action::Restore => (&["INBOX"], &["SPAM"]),
            Action::Trash | Action::UndoTrash => (&[], &[]),
        };
        match action {
            Action::Trash => self.trash(account_id, thread_id).await?,
            Action::UndoTrash => self.undo_trash(account_id, thread_id).await?,
            _ => {
                self.with_token(account_id, |t| async move {
                    if action == Action::Restore {
                        self.gmail.untrash_thread(&t, thread_id).await?;
                    }
                    self.gmail.modify_thread(&t, thread_id, add, remove).await
                })
                .await?;
            }
        }
        // What is cached no longer matches; the next list or open fetches it again.
        self.store.forget_thread(account_id, thread_id)
    }

    /// Moves a conversation to the bin and remembers the labels of its messages for `undo_trash`.
    async fn trash(&self, account_id: &str, thread_id: &str) -> Result<()> {
        let before = self
            .with_token(account_id, |t| async move {
                let before = self.gmail.thread_metadata(&t, thread_id).await?;
                self.gmail.trash_thread(&t, thread_id).await?;
                Ok(before)
            })
            .await?;
        let labels = before.messages.into_iter().map(|m| (m.id, m.label_ids)).collect();
        self.binned.lock().unwrap().insert((account_id.to_string(), thread_id.to_string()), labels);
        Ok(())
    }

    /// Takes a conversation out of the bin and gives each message the labels it lost on the way there.
    /// Every step can be repeated, so a failure halfway leaves it possible to try again.
    async fn undo_trash(&self, account_id: &str, thread_id: &str) -> Result<()> {
        let key = (account_id.to_string(), thread_id.to_string());
        let before =
            self.binned.lock().unwrap().get(&key).cloned().ok_or_else(|| {
                Error::Other("This can no longer be undone here. Open the bin and choose Restore".into())
            })?;
        let before = &before;
        self.with_token(account_id, |t| async move {
            self.gmail.untrash_thread(&t, thread_id).await?;
            let now = self.gmail.thread_metadata(&t, thread_id).await?;
            // Messages that lost the same labels go in one request.
            let mut lost: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
            for (id, labels) in before {
                let Some(message) = now.messages.iter().find(|m| m.id == *id) else { continue };
                let missing: Vec<String> = labels
                    .iter()
                    .filter(|l| !message.label_ids.contains(l) && !NOT_RESTORED.contains(&l.as_str()))
                    .cloned()
                    .collect();
                if !missing.is_empty() {
                    lost.entry(missing).or_default().push(id.clone());
                }
            }
            for (labels, ids) in lost {
                self.gmail.label_messages(&t, &ids, &labels).await?;
            }
            Ok(())
        })
        .await?;
        self.binned.lock().unwrap().remove(&key);
        Ok(())
    }

    // Tokens

    async fn token(&self, account_id: &str) -> Result<String> {
        match self.auth.access_token(account_id).await {
            Err(e @ Error::NeedsSignIn(_)) => {
                self.store.set_needs_sign_in(account_id, true)?;
                Err(e)
            }
            other => other,
        }
    }

    /// Runs a Gmail call with the account's token, renewing it once if Gmail rejects it.
    async fn with_token<T, F, Fut>(&self, account_id: &str, call: F) -> Result<T>
    where
        F: Fn(String) -> Fut,
        Fut: Future<Output = Result<T>>,
    {
        match call(self.token(account_id).await?).await {
            Err(Error::Unauthorized) => {
                self.auth.invalidate(account_id);
                match call(self.token(account_id).await?).await {
                    Err(Error::Unauthorized) => {
                        self.store.set_needs_sign_in(account_id, true)?;
                        Err(Error::NeedsSignIn(account_id.to_string()))
                    }
                    other => other,
                }
            }
            other => other,
        }
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn date_of(message: &RawMessage) -> i64 {
    message.internal_date.parse().unwrap_or(0)
}

fn header_of<'a>(message: &'a RawMessage, name: &str) -> &'a str {
    message.payload.as_ref().and_then(|p| mime::header(p, name)).unwrap_or("")
}

fn subject_of(raw: &RawThread) -> String {
    let subject = raw.messages.first().map(|m| mime::decode_words(header_of(m, "Subject"))).unwrap_or_default();
    if subject.trim().is_empty() { "(no subject)".to_string() } else { subject }
}

fn summarize(account_id: &str, raw: &RawThread, history_id: &str) -> CachedSummary {
    let mut senders: Vec<String> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    for message in &raw.messages {
        if let Some(from) = mime::addresses(header_of(message, "From")).first() {
            let name = mime::display_name(from);
            if !senders.contains(&name) {
                senders.push(name);
            }
        }
        for label in &message.label_ids {
            if !labels.contains(label) {
                labels.push(label.clone());
            }
        }
    }
    let summary = ThreadSummary {
        account_id: account_id.to_string(),
        id: raw.id.clone(),
        history_id: history_id.to_string(),
        subject: subject_of(raw),
        senders,
        snippet: raw.messages.last().map(|m| unescape(&m.snippet)).unwrap_or_default(),
        date_ms: raw.messages.iter().map(date_of).max().unwrap_or(0),
        message_count: raw.messages.len() as u32,
        unread: labels.iter().any(|l| l == "UNREAD"),
        starred: labels.iter().any(|l| l == "STARRED"),
        labels,
    };
    let messages = raw.messages.iter().map(|m| (date_of(m), m.label_ids.clone())).collect();
    CachedSummary { summary, messages }
}

/// The conversation as cached: bodies are stored as received and made safe on the way out.
fn detail_of(account_id: &str, raw: &RawThread) -> ThreadDetail {
    let messages = raw
        .messages
        .iter()
        .map(|m| {
            let bodies = m.payload.as_ref().map(mime::bodies).unwrap_or_default();
            Message {
                id: m.id.clone(),
                from: mime::addresses(header_of(m, "From")).into_iter().next().unwrap_or_default(),
                to: mime::addresses(header_of(m, "To")),
                cc: mime::addresses(header_of(m, "Cc")),
                date_ms: date_of(m),
                snippet: unescape(&m.snippet),
                body_html: bodies.html,
                body_text: bodies.text,
                remote_blocked: false,
                attachments: bodies.attachments,
                unread: m.label_ids.iter().any(|l| l == "UNREAD"),
                labels: m.label_ids.clone(),
            }
        })
        .collect();
    ThreadDetail {
        account_id: account_id.to_string(),
        id: raw.id.clone(),
        history_id: raw.history_id.clone(),
        subject: subject_of(raw),
        messages,
    }
}

/// Gmail escapes snippets for HTML; they are shown as text here.
fn unescape(snippet: &str) -> String {
    snippet
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}
