//! The record of changes, kept in `history.db` next to `envoy.db`, and undo. [`History`] is the
//! [`ChangeLog`] that `DigestService` writes into (its journal is `agent-kit`'s), and the list,
//! undo, restore and erase operations over it that the window, the command line, the Assistant and
//! Franziska call. Undo writes through `DigestService::apply_target`, which records nothing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use agent_kit::history::{
    self as journal, Applier, ChangeId, ChangeRow, Filter, Journal, Merge, NewChange, RequestId, UndoOutcome,
};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use agent_kit::history::{Conflict, Keep, RequestState, Target as RecordTarget};

use crate::changes::{Change, ChangeCtx, ChangeLog, Origin, Target};
use crate::error::{Error, Result};
use crate::model::{ItemFilter, Mark};
use crate::service::DigestService;

/// The most pages of stories looked through for the title of one that was changed.
const TITLE_PAGES: u32 = 10;
const PAGE: u32 = 200;
const TITLE_CHARS: usize = 80;

const ERASED: &str = "That change was erased for good.";

/// What a target held before and after one change.
type Texts = (Option<String>, Option<String>);

/// What the list of changes can be narrowed to. Everything is optional.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeQuery {
    pub request: Option<i64>,
    pub target: Option<RecordTarget>,
    /// Only changes older than this one (paging, newest first).
    pub before: Option<i64>,
    pub limit: Option<usize>,
}

/// One request: what was asked for, and the changes it made.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestEntry {
    pub id: i64,
    /// RFC 3339, UTC.
    pub at: String,
    pub origin: Origin,
    pub label: String,
    pub state: RequestState,
    pub changes: usize,
    pub undone: usize,
}

/// One recorded change.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeEntry {
    pub id: i64,
    pub request: Option<i64>,
    /// RFC 3339, UTC.
    pub at: String,
    pub origin: Origin,
    pub label: String,
    pub target: RecordTarget,
    /// What happened to what, in words for the owner.
    pub what: String,
    /// The target before and after, as `DigestService::read_target` gives it; `None` when it did not
    /// exist, or the text was erased.
    pub before: Option<String>,
    pub after: Option<String>,
    /// The change this one undid.
    pub undoes: Option<i64>,
    /// Set once this change is undone.
    pub undone_by: Option<i64>,
    pub erased: bool,
}

/// The profile as it was after one change.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileVersion {
    pub change: i64,
    pub at: String,
    pub origin: Origin,
    pub label: String,
    /// `None` when the text was erased.
    pub content: Option<String>,
    pub erased: bool,
}

/// A change that an undo had to leave as it is, and why.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Blocked {
    pub change: i64,
    pub message: String,
}

/// What an undo or a restore did.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Undone {
    /// The request that holds what was just done; undoing it brings the changes back.
    pub request: i64,
    pub undone: Vec<i64>,
    /// Changed again since: ask which to keep, then call `resolve`.
    pub conflicts: Vec<Conflict>,
    /// Cannot be undone.
    pub failed: Vec<Blocked>,
    /// Things the owner should know about what came back.
    pub notes: Vec<String>,
}

fn journal_origin(origin: Origin) -> journal::Origin {
    match origin {
        Origin::Owner => journal::Origin::User,
        Origin::Assistant => journal::Origin::AppAi,
        Origin::Franziska => journal::Origin::Franziska,
    }
}

fn origin_of(origin: journal::Origin) -> Origin {
    match origin {
        // Envoy records nothing for command-line agents; they act for the owner.
        journal::Origin::User | journal::Origin::Agent => Origin::Owner,
        journal::Origin::AppAi => Origin::Assistant,
        journal::Origin::Franziska => Origin::Franziska,
    }
}

fn failed(e: journal::Error) -> Error {
    match e {
        journal::Error::NotFound => Error::NotFound,
        other => Error::Other(other.to_string()),
    }
}

/// Writes targets for an undo.
struct Writer<'a>(&'a DigestService);

fn target_of(target: &RecordTarget) -> std::result::Result<Target, String> {
    Target::parse(&target.kind, &target.id).ok_or_else(|| "The record names something Envoy does not know.".into())
}

impl Applier for Writer<'_> {
    fn current(&self, target: &RecordTarget) -> std::result::Result<Option<String>, String> {
        self.0.read_target(&target_of(target)?).map_err(|e| e.to_string())
    }

    fn apply(&self, target: &RecordTarget, content: Option<&str>) -> std::result::Result<(), String> {
        self.0.apply_target(&target_of(target)?, content).map_err(|e| e.to_string())
    }

    fn rename(&self, _from: &RecordTarget, _to: &RecordTarget) -> std::result::Result<(), String> {
        Err("Nothing in Envoy can be renamed this way.".into())
    }

    fn merge(&self, target: &RecordTarget) -> Merge {
        if target.kind == "profile" { Merge::Lines } else { Merge::Fields }
    }
}

/// The record of changes.
pub struct History {
    journal: Journal,
    path: PathBuf,
    /// One undo, restore, resolve or erase at a time. Never taken by `record`, which runs inside the
    /// service's write transaction.
    one_at_a_time: Mutex<()>,
}

impl History {
    /// Opens the record at `path` (`history.db` in the data folder), creating it when missing.
    pub fn open(path: &Path) -> Result<Self> {
        Ok(Self { journal: Journal::open(path).map_err(failed)?, path: path.into(), one_at_a_time: Mutex::new(()) })
    }

    // Requests made by the caller.

    /// Starts a request that further changes join through `ChangeCtx::request`.
    pub fn begin_request(&self, origin: Origin, text: &str) -> Result<i64> {
        Ok(self.journal.begin_request(journal_origin(origin), text).map_err(failed)?.0)
    }

    /// Closes a request; `stopped` says why it did not finish.
    pub fn end_request(&self, id: i64, stopped: Option<&str>) -> Result<()> {
        let state = match stopped {
            Some(reason) => RequestState::Stopped(reason.into()),
            None => RequestState::Done,
        };
        self.journal.set_request_state(RequestId(id), state).map_err(failed)
    }

    // Reading.

    /// Requests that changed something, newest first.
    pub fn requests(&self, limit: usize) -> Result<Vec<RequestEntry>> {
        let rows = self.journal.requests(usize::MAX).map_err(failed)?;
        Ok(rows
            .into_iter()
            .filter(|r| r.changes > 0)
            .take(limit)
            .map(|r| RequestEntry {
                id: r.id.0,
                at: r.at,
                origin: origin_of(r.origin),
                label: r.text,
                state: r.state,
                changes: r.changes,
                undone: r.undone,
            })
            .collect())
    }

    /// Recorded changes, newest first.
    pub fn changes(&self, service: &DigestService, query: &ChangeQuery) -> Result<Vec<ChangeEntry>> {
        let rows = self
            .journal
            .list(Filter {
                request: query.request.map(RequestId),
                target: query.target.clone(),
                before: query.before.map(ChangeId),
                limit: query.limit,
            })
            .map_err(failed)?;
        let mut texts = self.texts(&rows)?;
        let mut names = Names::default();
        rows.into_iter()
            .map(|row| {
                let (before, after) = texts.remove(&row.id.0).unwrap_or_default();
                let what = names.describe(service, &row, before.as_deref(), after.as_deref())?;
                Ok(ChangeEntry {
                    id: row.id.0,
                    request: row.request.map(|r| r.0),
                    at: row.at,
                    origin: origin_of(row.origin),
                    label: row.label,
                    target: row.target,
                    what,
                    before,
                    after,
                    undoes: row.undoes.map(|c| c.0),
                    undone_by: row.undone_by.map(|c| c.0),
                    erased: row.erased,
                })
            })
            .collect()
    }

    /// What the profile has been, newest first.
    pub fn profile_versions(&self) -> Result<Vec<ProfileVersion>> {
        let versions = self.journal.versions(&RecordTarget::new("profile", "")).map_err(failed)?;
        Ok(versions
            .into_iter()
            .map(|v| ProfileVersion {
                change: v.change.0,
                at: v.at,
                origin: origin_of(v.origin),
                label: v.label,
                content: v.content,
                erased: v.erased,
            })
            .collect())
    }

    /// The texts before and after each row. The library lists rows without them, so they are read
    /// from its table; `tests/history.rs` fails if a new library version moves them.
    fn texts(&self, rows: &[ChangeRow]) -> Result<HashMap<i64, Texts>> {
        let db = Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        let mut one = db.prepare("SELECT before, after FROM changes WHERE id = ?1")?;
        rows.iter().map(|r| Ok((r.id.0, one.query_row([r.id.0], |t| Ok((t.get(0)?, t.get(1)?)))?))).collect()
    }

    // Undo.

    fn alone(&self) -> MutexGuard<'_, ()> {
        self.one_at_a_time.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn undo_change(&self, service: &DigestService, origin: Origin, id: i64) -> Result<Undone> {
        self.undo_some(service, origin, &[id])
    }

    pub fn undo_some(&self, service: &DigestService, origin: Origin, ids: &[i64]) -> Result<Undone> {
        let _alone = self.alone();
        let all = self.journal.list(Filter::default()).map_err(failed)?;
        let rows = ids
            .iter()
            .map(|id| all.iter().find(|r| r.id.0 == *id).cloned().ok_or(Error::NotFound))
            .collect::<Result<Vec<_>>>()?;
        self.undo(service, origin, rows, None)
    }

    /// Undoes everything a request did, newest first.
    pub fn undo_request(&self, service: &DigestService, origin: Origin, request: i64) -> Result<Undone> {
        let _alone = self.alone();
        let rows =
            self.journal.list(Filter { request: Some(RequestId(request)), ..Filter::default() }).map_err(failed)?;
        self.undo(service, origin, rows, Some(RequestId(request)))
    }

    /// Takes out what may not or cannot be undone first, so that one such change does not stop the
    /// others, then lets the journal undo the rest as one request.
    fn undo(
        &self,
        service: &DigestService,
        origin: Origin,
        rows: Vec<ChangeRow>,
        request: Option<RequestId>,
    ) -> Result<Undone> {
        let texts = self.texts(&rows)?;
        let mut blocked = Vec::new();
        let mut take = Vec::new();
        let mut left_out = false;
        for row in &rows {
            let refusal = if row.undone_by.is_some() {
                // Skipped by the journal too; an erased one among them would stop it.
                left_out |= row.erased;
                continue;
            } else if row.erased {
                Some(ERASED)
            } else {
                texts
                    .get(&row.id.0)
                    .and_then(|(before, after)| owner_only(origin, &row.target, after.as_deref(), before.as_deref()))
            };
            match refusal {
                Some(message) => {
                    left_out = true;
                    blocked.push(Blocked { change: row.id.0, message: message.into() });
                }
                None => take.push(row),
            }
        }

        let sources = Sources::before(service, take.iter().map(|r| &r.target))?;
        let writer = Writer(service);
        let origin = journal_origin(origin);
        let outcome: UndoOutcome = match request {
            Some(request) if !left_out => self.journal.undo_request(request, origin, &writer),
            _ => {
                let ids: Vec<ChangeId> = take.iter().map(|r| r.id).collect();
                self.journal.undo_some(&ids, origin, &writer)
            }
        }
        .map_err(failed)?;

        let mut conflicts = Vec::new();
        for conflict in outcome.conflicts {
            match gone(&conflict) {
                Some(message) => blocked.push(Blocked { change: conflict.change.0, message }),
                None => conflicts.push(conflict),
            }
        }
        Ok(Undone {
            request: outcome.request.0,
            undone: outcome.undone.iter().map(|c| c.0).collect(),
            conflicts,
            failed: blocked,
            notes: sources.after(service)?,
        })
    }

    /// Settles one conflict that an undo returned. Returns the same notes as an undo.
    pub fn resolve(
        &self,
        service: &DigestService,
        origin: Origin,
        conflict: &Conflict,
        keep: Keep,
    ) -> Result<Vec<String>> {
        let _alone = self.alone();
        if keep == Keep::Wanted
            && let Some(message) =
                owner_only(origin, &conflict.target, conflict.current.as_deref(), conflict.wanted.as_deref())
        {
            return Err(Error::Other(message.into()));
        }
        let sources = Sources::before(service, [&conflict.target])?;
        self.journal.resolve(conflict, keep, journal_origin(origin), &Writer(service)).map_err(failed)?;
        sources.after(service)
    }

    /// Puts the profile back to what it was after `change`, as a new change.
    pub fn restore_profile(&self, service: &DigestService, origin: Origin, change: i64) -> Result<Undone> {
        let _alone = self.alone();
        let target = RecordTarget::new("profile", "");
        let outcome = self
            .journal
            .restore(&target, ChangeId(change), journal_origin(origin), &Writer(service))
            .map_err(failed)?;
        Ok(Undone {
            request: outcome.request.0,
            undone: Vec::new(),
            conflicts: Vec::new(),
            failed: Vec::new(),
            notes: Vec::new(),
        })
    }

    /// Removes a change's texts for good. Refuses unless the owner confirmed it.
    pub fn erase(&self, change: i64, confirmed: bool) -> Result<()> {
        if !confirmed {
            return Err(Error::Other(
                "Erasing removes the recorded text for good and cannot be undone. Confirm it first.".into(),
            ));
        }
        let _alone = self.alone();
        self.journal.erase(ChangeId(change)).map_err(failed)
    }
}

impl ChangeLog for History {
    fn record(&self, ctx: &ChangeCtx, change: &Change) -> Result<i64> {
        // Every change belongs to a request. This also keeps the journal from merging the owner's
        // quick successive changes into one row, which would lose the steps in between.
        let ctx = self.group(ctx)?;
        let id = self
            .journal
            .record(NewChange {
                request: ctx.request.map(RequestId),
                origin: journal_origin(ctx.origin),
                target: RecordTarget::new(change.target.kind(), change.target.id()),
                before: change.before.clone(),
                after: change.after.clone(),
                label: ctx.label,
                depends_on: None,
            })
            .map_err(failed)?;
        Ok(id.0)
    }

    fn retract(&self, id: i64) {
        // A record that stays behind is harmless: undoing what never happened does nothing.
        let _ = self.journal.retract(ChangeId(id));
    }

    fn group(&self, ctx: &ChangeCtx) -> Result<ChangeCtx> {
        if ctx.request.is_some() {
            return Ok(ctx.clone());
        }
        // Nothing tells the log when such an operation ends, so it counts as done from the start.
        let id = self.begin_request(ctx.origin, &ctx.label)?;
        self.end_request(id, None)?;
        Ok(ChangeCtx { request: Some(id), ..ctx.clone() })
    }
}

fn object(text: Option<&str>) -> Option<serde_json::Map<String, Value>> {
    serde_json::from_str(text?).ok()
}

/// Why going from `from` to `to` is something only the owner may do: switching read-only mode off,
/// or changing whether Franziska may connect.
fn owner_only(origin: Origin, target: &RecordTarget, from: Option<&str>, to: Option<&str>) -> Option<&'static str> {
    if origin == Origin::Owner || target.kind != "settings" {
        return None;
    }
    let (from, to) = (object(from)?, object(to)?);
    if from.get("readOnly") == Some(&Value::Bool(true)) && to.get("readOnly") == Some(&Value::Bool(false)) {
        Some("Only you can switch read-only mode off.")
    } else if from.get("franziskaAccess") != to.get("franziskaAccess") {
        Some("Only you can change whether Franziska may connect.")
    } else {
        None
    }
}

/// A "conflict" that is none: the thing to put back into is gone for good.
fn gone(conflict: &Conflict) -> Option<String> {
    if conflict.current.is_some() {
        return None;
    }
    let wanted = object(conflict.wanted.as_deref())?;
    match conflict.target.kind.as_str() {
        "item" => Some("That story is no longer kept, so this cannot be undone.".into()),
        // A public source that was removed since can still be put back, so it stays a question.
        "source" if matches!(wanted.get("kind")?.as_str()?, "mail" | "whatsapp") => Some(format!(
            "The account behind the source \"{}\" was removed, so this cannot be undone.",
            wanted.get("name")?.as_str()?
        )),
        _ => None,
    }
}

/// The sources an undo is about to write, as they were, to tell what came back without stories.
struct Sources(Vec<(i64, Option<String>)>);

impl Sources {
    fn before<'a>(service: &DigestService, targets: impl IntoIterator<Item = &'a RecordTarget>) -> Result<Self> {
        let mut held: Vec<(i64, Option<String>)> = Vec::new();
        for target in targets {
            if let Some(Target::Source(id)) = Target::parse(&target.kind, &target.id)
                && held.iter().all(|(h, _)| *h != id)
            {
                held.push((id, service.read_target(&Target::Source(id))?));
            }
        }
        Ok(Self(held))
    }

    fn after(&self, service: &DigestService) -> Result<Vec<String>> {
        let mut notes = Vec::new();
        for (id, before) in &self.0 {
            let now = service.read_target(&Target::Source(*id))?;
            let Some(now) = object(now.as_deref()) else { continue };
            let came_back = match object(before.as_deref()) {
                None => true,
                // Switching mail or WhatsApp off, or leaving groups out, deletes what was collected.
                Some(before) => {
                    let private = matches!(now.get("kind").and_then(Value::as_str), Some("mail" | "whatsapp"));
                    let groups = |s: &serde_json::Map<String, Value>| {
                        s.get("config").and_then(|c| c.get("groups")) == Some(&Value::Bool(true))
                    };
                    let on = |s: &serde_json::Map<String, Value>| s.get("enabled") == Some(&Value::Bool(true));
                    private && (on(&now) && !on(&before) || groups(&now) && !groups(&before))
                }
            };
            let source = service.list_sources()?.into_iter().find(|s| s.id == *id);
            if let Some(source) = source.filter(|s| came_back && s.item_count == 0) {
                notes.push(format!(
                    "No stories from the source \"{}\" are kept. They are collected again at the next run.",
                    source.name
                ));
            }
        }
        Ok(notes)
    }
}

/// Puts changes into words, remembering the titles it looked up.
#[derive(Default)]
struct Names {
    titles: HashMap<i64, Option<String>>,
}

/// A stored field name in the owner's words.
fn field(name: &str) -> String {
    match name {
        "readOnly" => "read-only mode".into(),
        "franziskaAccess" => "Franziska's access".into(),
        "autostart" => "start with Windows".into(),
        "everyMin" => "how often it is collected".into(),
        "laneHint" => "lane".into(),
        "config" => "collection options".into(),
        "enabled" => "on or off".into(),
        "oppStatus" => "opportunity status".into(),
        "important" => "importance".into(),
        _ => name
            .chars()
            .flat_map(|c| [c.is_ascii_uppercase().then_some(' '), Some(c.to_ascii_lowercase())])
            .flatten()
            .collect(),
    }
}

fn differing(before: &serde_json::Map<String, Value>, after: &serde_json::Map<String, Value>) -> Vec<String> {
    let mut keys: Vec<&String> = before.keys().chain(after.keys()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter().filter(|k| before.get(*k) != after.get(*k)).cloned().collect()
}

impl Names {
    fn describe(
        &mut self,
        service: &DigestService,
        row: &ChangeRow,
        before: Option<&str>,
        after: Option<&str>,
    ) -> Result<String> {
        let (old, new) = (object(before), object(after));
        let changed = match (&old, &new) {
            (Some(old), Some(new)) => differing(old, new),
            _ => Vec::new(),
        };
        let listed = || changed.iter().map(|k| field(k)).collect::<Vec<_>>().join(", ");
        Ok(match row.target.kind.as_str() {
            "source" => {
                let name = new.as_ref().or(old.as_ref()).and_then(|s| s.get("name")?.as_str().map(str::to_string));
                let name = match name {
                    Some(name) => format!("the source \"{name}\""),
                    None => "a source".into(),
                };
                if row.created {
                    format!("Added {name}")
                } else if row.deleted {
                    format!("Removed {name}")
                } else if changed == ["enabled"] {
                    let on = new.as_ref().and_then(|s| s.get("enabled")) == Some(&Value::Bool(true));
                    format!("Switched {} {name}", if on { "on" } else { "off" })
                } else if changed.is_empty() {
                    format!("Changed {name}")
                } else {
                    format!("Changed {name}: {}", listed())
                }
            }
            "settings" if !changed.is_empty() => format!("Changed settings: {}", listed()),
            "settings" => "Changed settings".into(),
            "profile" => "Edited the profile".into(),
            "item" => {
                let story = match row.target.id.parse() {
                    Ok(id) => self.title(service, id)?,
                    Err(_) => None,
                };
                let story = match story {
                    Some(title) => format!("the story \"{title}\""),
                    None => "a story".into(),
                };
                if changed.is_empty() { format!("Changed {story}") } else { format!("Changed {story}: {}", listed()) }
            }
            "view" if row.deleted => format!("Cleared the filter of the {} view", row.target.id),
            "view" => format!("Set the filter of the {} view", row.target.id),
            _ => "Changed something".into(),
        })
    }

    /// The title of a story, looked for among those that carry its present mark.
    fn title(&mut self, service: &DigestService, id: i64) -> Result<Option<String>> {
        if let Some(known) = self.titles.get(&id) {
            return Ok(known.clone());
        }
        let mark = object(service.read_target(&Target::Item(id))?.as_deref())
            .and_then(|m| serde_json::from_value::<Mark>(m.get("mark")?.clone()).ok());
        let mut title = None;
        if let Some(mark) = mark {
            let mark = (mark != Mark::None).then_some(mark);
            for page in 0..TITLE_PAGES {
                let filter = ItemFilter { mark, limit: Some(PAGE), offset: Some(page * PAGE), ..Default::default() };
                let items = service.list_items(&filter)?;
                let last = items.len() < PAGE as usize;
                if let Some(item) = items.into_iter().find(|i| i.id == id) {
                    title = Some(item.title.chars().take(TITLE_CHARS).collect());
                }
                if last || title.is_some() {
                    break;
                }
            }
        }
        self.titles.insert(id, title.clone());
        Ok(title)
    }
}
