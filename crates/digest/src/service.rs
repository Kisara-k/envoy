//! `DigestService`: the one interface to everything that is not mail. It runs the pipeline
//! (collect, merge, judge, compose) and answers the window's and the command line's questions.
//! It holds no HTTP, SQL or prompt text of its own.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Local, NaiveDateTime, TimeDelta};
use envoy_mail::{MailService, SecretStore};
use futures::future::join_all;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai::{self, Model};
use crate::brief::{self, Composed, Offer};
use crate::changes::{Change, ChangeCtx, ChangeLog, Target};
use crate::error::{Error, Result};
use crate::host::{Changed, Host};
use crate::judge;
use crate::model::*;
use crate::schedule::{self, MAX_ATTEMPTS, Past};
use crate::sources::{self, Collected, Ctx};
use crate::store::{self, ItemMarks, Pending, Store, Verdict};
use crate::{catalog, text, views};

const DAY_MS: i64 = 86_400_000;
/// Requests to the model that run at the same time while judging.
const JUDGE_AT_ONCE: usize = 3;
/// Pages read at the same time for the shortlist.
const PAGES_AT_ONCE: usize = 6;
/// The most stories gone through to fill a filtered list.
const LOOK_THROUGH: u32 = 5_000;
/// The most entries of each kind that "since you last looked" names.
const ARRIVED_MOST: u32 = 50;
/// What a story the model could not judge says instead of a reason.
const UNJUDGEABLE: &str = "Could not be judged";

pub struct Config {
    pub data_dir: PathBuf,
    pub endpoints: Endpoints,
    pub secrets: Arc<dyn SecretStore>,
    pub mail: Arc<MailService>,
    /// The message store of the WhatsApp link; empty and unlinked when the owner never linked.
    pub whatsapp: Arc<envoy_whatsapp::Store>,
    /// Carries out what a change means outside this library.
    pub host: Arc<dyn Host>,
    /// Where every change is recorded before it takes effect.
    pub log: Arc<dyn ChangeLog>,
}

pub struct DigestService {
    store: Store,
    http: reqwest::Client,
    pages: reqwest::Client,
    endpoints: Endpoints,
    secrets: Arc<dyn SecretStore>,
    mail: Arc<MailService>,
    whatsapp: Arc<envoy_whatsapp::Store>,
    status: Mutex<RunStatus>,
    model: Arc<dyn Model>,
    lock_path: PathBuf,
    host: Arc<dyn Host>,
    log: Arc<dyn ChangeLog>,
    /// Held while a view's condition is asked, so that no story is asked about twice at once.
    asking: futures::lock::Mutex<()>,
    /// The database's `data_version` when it was last looked at.
    seen_version: Mutex<i64>,
}

/// The fields of a source that a change can set, as `Target::Source` holds them.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SourceFields {
    pub(crate) kind: SourceKind,
    pub(crate) name: String,
    config: SourceConfig,
    lane_hint: Option<Lane>,
    enabled: bool,
    every_min: u32,
}

impl From<Source> for SourceFields {
    fn from(s: Source) -> Self {
        let Source { kind, name, config, lane_hint, enabled, every_min, .. } = s;
        Self { kind, name, config, lane_hint, enabled, every_min }
    }
}

impl SourceFields {
    /// Whether changing the source to `next` deletes what was collected from it: switching mail or
    /// WhatsApp off, or leaving groups out again.
    pub(crate) fn drops_collected(&self, next: &Self) -> bool {
        self.kind.is_private() && (self.enabled && !next.enabled || self.config.groups && !next.config.groups)
    }
}

/// A count that starts again each day (stories judged, X posts read).
#[derive(Debug, Default, Serialize, Deserialize)]
struct Daily {
    day: String,
    used: u32,
}

/// Attempts at a day's brief that did not produce one.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Attempts {
    day: String,
    failed: u32,
    last_ms: i64,
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

fn local(ms: i64) -> Option<NaiveDateTime> {
    chrono::DateTime::from_timestamp_millis(ms).map(|t| t.with_timezone(&Local).naive_local())
}

type Progress<'a> = &'a (dyn Fn(&RunStatus) + Send + Sync);

impl DigestService {
    pub fn open(config: Config) -> Result<Self> {
        let store = Store::open(&config.data_dir)?;
        let http = reqwest::Client::builder().build().map_err(Error::other)?;
        let status = RunStatus { last: store.get("last_run")?, ..RunStatus::default() };
        let seen_version = Mutex::new(store.data_version()?);
        let service = Self {
            store,
            http,
            pages: text::page_client(config.endpoints.allow_local),
            endpoints: config.endpoints,
            secrets: config.secrets,
            mail: config.mail,
            whatsapp: config.whatsapp,
            status: Mutex::new(status),
            model: Arc::new(ai::Unset),
            lock_path: config.data_dir.join("envoy.lock"),
            host: config.host,
            log: config.log,
            asking: futures::lock::Mutex::new(()),
            seen_version,
        };
        // Settings that cannot be read leave everything read-only.
        service.host.set_read_only(service.settings().map_or(true, |s| s.read_only));
        service.sync_accounts()?;
        Ok(service)
    }

    /// Gives the service the model its tasks run on. Without one every task says that no model
    /// is chosen, and everything that needs none works.
    pub fn with_model(mut self, model: Arc<dyn Model>) -> Self {
        self.model = model;
        self
    }

    /// The model seam, for whatever else in Envoy runs a task.
    pub fn model(&self) -> Arc<dyn Model> {
        self.model.clone()
    }

    /// The Models page's commands (`agent-kit` `docs/INTERFACES.md` section 2.4).
    pub async fn models_ui(&self, cmd: &str, args: Value) -> Result<Value> {
        self.model.ui(cmd, args).await
    }

    // Settings and keys.

    pub fn settings(&self) -> Result<Settings> {
        Ok(self.store.get("settings")?.unwrap_or_default())
    }

    /// Changes the named settings and leaves every other one as it is stored now, also when
    /// something else changed it since the caller last read it. Returns the settings as saved.
    pub fn set_settings(&self, patch: &SettingsPatch, ctx: &ChangeCtx) -> Result<Settings> {
        let saved = self.change(ctx, |db| {
            let old: Settings = store::get(db, "settings")?.unwrap_or_default();
            let next = Self::patched(&old, patch)?;
            let before = [read(db, &Target::Settings)?, read(db, &Target::Profile)?];
            store::put(db, "settings", &next)?;
            let after = [read(db, &Target::Settings)?, read(db, &Target::Profile)?];
            let changes = [Target::Settings, Target::Profile]
                .into_iter()
                .zip(before.into_iter().zip(after))
                .map(|(target, (before, after))| Change { target, before, after })
                .collect();
            Ok((next, changes))
        })?;
        self.apply_settings();
        Ok(saved)
    }

    fn patched(current: &Settings, patch: &SettingsPatch) -> Result<Settings> {
        let Value::Object(mut fields) = serde_json::to_value(current)? else {
            return Err(Error::Other("The settings could not be read".into()));
        };
        for (name, value) in patch {
            let field =
                fields.get_mut(name).ok_or_else(|| Error::Other(format!("There is no setting called {name}")))?;
            *field = value.clone();
        }
        Self::check_settings(serde_json::from_value(Value::Object(fields))?)
    }

    fn check_settings(mut clean: Settings) -> Result<Settings> {
        clean.brief_time = schedule::time_of(&clean.brief_time).format("%H:%M").to_string();
        clean.collect_every_min = clean.collect_every_min.clamp(15, 1440);
        clean.judge_limit = clean.judge_limit.clamp(20, 2000);
        clean.x_daily_reads = clean.x_daily_reads.min(5000);
        clean.keep_days = clean.keep_days.clamp(7, 365);
        clean.profile = text::clip(clean.profile.trim(), 6000);
        Ok(clean)
    }

    /// Hands the host what the stored settings ask of it.
    fn apply_settings(&self) {
        let settings = self.settings();
        self.host.set_read_only(settings.as_ref().map_or(true, |s| s.read_only));
        if let Ok(settings) = settings {
            self.host.set_autostart(settings.autostart);
        }
    }

    pub fn key_status(&self) -> Result<KeyStatus> {
        let has = |name: KeyName| self.secrets.get(name.entry()).map(|v| v.is_some());
        Ok(KeyStatus { x: has(KeyName::X)?, reddit: has(KeyName::Reddit)? })
    }

    /// Stores a key in the credential store, or removes it when `value` is empty.
    pub fn set_key(&self, name: KeyName, value: &str) -> Result<()> {
        let value = value.trim();
        if value.is_empty() {
            self.secrets.delete(name.entry())?
        } else {
            self.secrets.set(name.entry(), value)?
        }
        self.host.changed(&[Changed::Keys]);
        Ok(())
    }

    // Changes.

    /// Makes a change: `write` runs in one transaction and says what it changed, and every change
    /// is recorded before the transaction is committed. A write that fails leaves no record.
    fn change<T>(&self, ctx: &ChangeCtx, write: impl FnOnce(&Connection) -> Result<(T, Vec<Change>)>) -> Result<T> {
        let (value, changes) = self.store.transaction(
            |db| {
                let (value, mut changes) = write(db)?;
                changes.retain(|c| c.before != c.after);
                Ok((value, changes))
            },
            |(_, changes)| self.record(ctx, changes),
            |records| records.into_iter().for_each(|id| self.log.retract(id)),
        )?;
        if !changes.is_empty() {
            let changed: Vec<Changed> = changes.iter().map(|c| changed(&c.target)).collect();
            self.host.changed(&changed);
        }
        Ok(value)
    }

    fn record(&self, ctx: &ChangeCtx, changes: &[Change]) -> Result<Vec<i64>> {
        let ctx = if changes.len() > 1 { self.log.group(ctx)? } else { ctx.clone() };
        let mut records = Vec::new();
        for change in changes {
            match self.log.record(&ctx, change) {
                Ok(id) => records.push(id),
                Err(e) => {
                    records.into_iter().for_each(|id| self.log.retract(id));
                    return Err(e);
                }
            }
        }
        Ok(records)
    }

    /// The context for an operation of several calls that belong to one request.
    pub fn group(&self, ctx: &ChangeCtx) -> Result<ChangeCtx> {
        self.log.group(ctx)
    }

    /// What a target holds now, as the record of changes keeps it; `None` when it does not exist.
    pub fn read_target(&self, target: &Target) -> Result<Option<String>> {
        self.store.read(|db| read(db, target))
    }

    /// Puts a target back to what `read_target` gave earlier; `None` removes it (a source or a
    /// view's filter). Nothing is recorded; the side effects and the report are those of any change.
    pub fn apply_target(&self, target: &Target, content: Option<&str>) -> Result<()> {
        self.store.transaction(|db| Self::put_target(db, target, content), |()| Ok(()), |()| ())?;
        if matches!(target, Target::Settings | Target::Profile) {
            self.apply_settings();
        }
        self.host.changed(&[changed(target)]);
        Ok(())
    }

    /// As `apply_target`, but only if the target still holds `expected`: the check and the write
    /// are one step, so a change made in between by this or another program is never overwritten.
    /// `false` means it had changed and nothing was written.
    pub fn apply_target_if(&self, target: &Target, expected: Option<&str>, content: Option<&str>) -> Result<bool> {
        let done = self.store.transaction(
            |db| {
                if read(db, target)?.as_deref() != expected {
                    return Ok(false);
                }
                Self::put_target(db, target, content)?;
                Ok(true)
            },
            |_| Ok(()),
            |()| (),
        )?;
        if done {
            if matches!(target, Target::Settings | Target::Profile) {
                self.apply_settings();
            }
            self.host.changed(&[changed(target)]);
        }
        Ok(done)
    }

    fn put_target(db: &Connection, target: &Target, content: Option<&str>) -> Result<()> {
        let gone = || Error::Other("This cannot be removed".into());
        match (target, content) {
            (Target::Source(id), Some(content)) => {
                let fields: SourceFields = serde_json::from_str(content)?;
                let old = store::source(db, *id)?;
                // A mail or WhatsApp source comes and goes with its account or link.
                if fields.kind.is_private() && old.is_none() {
                    return Err(Error::NotFound);
                }
                let SourceFields { kind, name, config, lane_hint, enabled, every_min } = fields;
                let source = Self::check_source(&Source {
                    id: *id,
                    kind,
                    name,
                    config,
                    lane_hint,
                    enabled,
                    every_min,
                    last_run_ms: None,
                    last_ok_ms: None,
                    last_error: None,
                    item_count: 0,
                })?;
                store::restore_source(db, &source)?;
                if let Some(old) = old {
                    Self::forget_switched_off(db, &old, &source)?;
                }
                Ok(())
            }
            (Target::Source(id), None) => match store::source(db, *id)? {
                Some(source) if source.kind.is_private() => Err(gone()),
                Some(_) => store::remove_source(db, *id, now_ms()),
                None => Ok(()),
            },
            (Target::Settings, Some(content)) => {
                let old: Settings = store::get(db, "settings")?.unwrap_or_default();
                let mut patch: SettingsPatch = serde_json::from_str(content)?;
                // A record can be older than the settings: fields that are gone are passed over.
                let known = serde_json::to_value(&old)?;
                patch.retain(|name, _| name != "profile" && known.get(name).is_some());
                store::put(db, "settings", &Self::patched(&old, &patch)?)
            }
            (Target::Profile, content) => {
                let old: Settings = store::get(db, "settings")?.unwrap_or_default();
                let patch = SettingsPatch::from_iter([("profile".into(), Value::from(content.unwrap_or_default()))]);
                store::put(db, "settings", &Self::patched(&old, &patch)?)
            }
            (Target::Item(id), Some(content)) => store::set_marks(db, *id, &serde_json::from_str(content)?),
            (Target::View(name), Some(content)) => {
                let filter: SettingsPatch = serde_json::from_str(content)?;
                store::put(db, &view_key(name), &filter)
            }
            (Target::View(name), None) => store::remove(db, &view_key(name)),
            (Target::Settings | Target::Item(_), None) => Err(gone()),
        }
    }

    /// Looks for writes by another process (the command line). When there were any, the stored
    /// settings are handed to the host again and everything is reported as changed.
    pub fn notice_external_changes(&self) -> Result<bool> {
        let version = self.store.data_version()?;
        if std::mem::replace(&mut *self.seen_version.lock().unwrap(), version) == version {
            return Ok(false);
        }
        let last = self.store.get("last_run")?;
        {
            let mut status = self.status.lock().unwrap();
            if !status.running {
                status.last = last;
            }
        }
        self.apply_settings();
        self.host.changed(&[Changed::Everything]);
        Ok(true)
    }

    // Sources.

    /// Every connected mail account has a source, off until the owner switches it on; a source
    /// whose account is gone is removed with what was collected from it. The same for the WhatsApp
    /// link. Call this after an account or the link came or went. These changes are Envoy's own and
    /// are not recorded.
    pub fn sync_accounts(&self) -> Result<()> {
        let accounts = self.mail.list_accounts()?;
        let linked = self.whatsapp.linked()?;
        let changed = self.store.transaction(
            |db| {
                let mut changed = Vec::new();
                let sources = store::sources(db)?;
                let mail: Vec<&Source> = sources.iter().filter(|s| s.kind == SourceKind::Mail).collect();
                for account in &accounts {
                    if !mail.iter().any(|s| s.config.target == account.id) {
                        let config = SourceConfig {
                            target: account.id.clone(),
                            query: Some(sources::MAIL_QUERY.into()),
                            ..SourceConfig::default()
                        };
                        let source = own_source(SourceKind::Mail, account.email.clone(), config, 60);
                        changed.push(Changed::Source(store::save_source(db, &source)?));
                    }
                }
                for source in mail {
                    if !accounts.iter().any(|a| a.id == source.config.target) {
                        store::delete_source(db, source.id)?;
                        changed.push(Changed::Source(source.id));
                    }
                }
                match (linked, sources.iter().find(|s| s.kind == SourceKind::WhatsApp)) {
                    (true, None) => {
                        let source = own_source(SourceKind::WhatsApp, "WhatsApp".into(), SourceConfig::default(), 15);
                        changed.push(Changed::Source(store::save_source(db, &source)?));
                    }
                    (false, Some(source)) => {
                        store::delete_source(db, source.id)?;
                        changed.push(Changed::Source(source.id));
                    }
                    _ => {}
                }
                Ok(changed)
            },
            |_| Ok(()),
            |()| (),
        )?;
        if !changed.is_empty() {
            self.host.changed(&changed);
        }
        Ok(())
    }

    pub fn list_sources(&self) -> Result<Vec<Source>> {
        self.store.sources()
    }

    /// The starter list, without what is already there.
    pub fn starter_sources(&self) -> Result<Vec<Source>> {
        let have = self.store.sources()?;
        Ok(catalog::starters()
            .into_iter()
            .filter(|s| !have.iter().any(|h| h.kind == s.kind && h.config.target == s.config.target))
            .collect())
    }

    fn check_source(source: &Source) -> Result<Source> {
        let mut clean = source.clone();
        clean.name = text::clip(clean.name.trim(), 80);
        clean.config.target = clean.config.target.trim().to_string();
        clean.every_min = clean.every_min.clamp(15, 10_080);
        let target = &clean.config.target;
        let problem = match clean.kind {
            SourceKind::Feed | SourceKind::Page if !text::is_web_link(target) => {
                Some("Give the full web address, starting with https://")
            }
            SourceKind::Reddit if target.is_empty() => Some("Give the name of the community, for example LocalLLaMA"),
            SourceKind::X
                if !(target.starts_with('@') && target.len() > 1
                    || target
                        .strip_prefix("list:")
                        .is_some_and(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))) =>
            {
                Some("Give an account as @name or a list as list:<number>")
            }
            _ => None,
        };
        if let Some(problem) = problem {
            return Err(Error::Other(problem.into()));
        }
        if clean.name.is_empty() {
            clean.name = match clean.kind {
                SourceKind::HackerNews => "Hacker News".into(),
                SourceKind::Devpost => "Devpost hackathons".into(),
                SourceKind::Reddit => format!("r/{}", target.trim_start_matches("r/")),
                _ => text::clip(target, 80),
            };
        }
        Ok(clean)
    }

    /// Adds or changes a source. A mail source exists only for a connected account; switching it
    /// off removes what was collected from that account.
    pub fn save_source(&self, source: &Source, ctx: &ChangeCtx) -> Result<Source> {
        let clean = Self::check_source(source)?;
        self.change(ctx, |db| {
            let old = if clean.id == 0 { None } else { store::source(db, clean.id)? };
            let next = if clean.kind.is_private() {
                let old = old.as_ref().filter(|s| s.kind == clean.kind).ok_or(Error::NotFound)?;
                let mut kept = old.clone();
                kept.enabled = clean.enabled;
                kept.every_min = clean.every_min;
                kept.config.query =
                    clean.config.query.clone().filter(|q| !q.trim().is_empty()).or(old.config.query.clone());
                kept.config.limit = clean.config.limit;
                kept.config.groups = clean.config.groups;
                kept
            } else {
                if clean.id != 0 && old.is_none() {
                    return Err(Error::NotFound);
                }
                clean.clone()
            };
            let before = if next.id == 0 { None } else { read(db, &Target::Source(next.id))? };
            let id = store::save_source(db, &next)?;
            if let Some(old) = &old {
                Self::forget_switched_off(db, old, &next)?;
            }
            let target = Target::Source(id);
            let after = read(db, &target)?;
            let saved = store::source(db, id)?.ok_or(Error::NotFound)?;
            Ok((saved, vec![Change { target, before, after }]))
        })
    }

    /// Removes what was collected when the change calls for it.
    fn forget_switched_off(db: &Connection, old: &Source, new: &Source) -> Result<()> {
        if SourceFields::from(old.clone()).drops_collected(&SourceFields::from(new.clone())) {
            store::delete_items_of(db, old.id)?;
            store::clear_source_state(db, old.id)?;
        }
        Ok(())
    }

    /// Takes a source and its stories out of every list and run. Both are kept for seven days, so
    /// that this can be undone.
    pub fn delete_source(&self, id: i64, ctx: &ChangeCtx) -> Result<()> {
        self.change(ctx, |db| {
            let Some(source) = store::source(db, id)? else { return Ok(((), Vec::new())) };
            if source.kind.is_private() {
                return Err(Error::Other(
                    "This source goes away when its account is removed or unlinked. Switch it off instead".into(),
                ));
            }
            let target = Target::Source(id);
            let before = read(db, &target)?;
            store::remove_source(db, id, now_ms())?;
            Ok(((), vec![Change { target, before, after: None }]))
        })
    }

    /// Whether a removed source and its stories are still there to be put back.
    pub(crate) fn keeps_removed(&self, id: i64) -> Result<bool> {
        self.store.keeps_removed(id)
    }

    /// Removes a mail account everywhere: its sign-in and cached mail, and everything collected from it.
    pub async fn forget_account(&self, account_id: &str) -> Result<()> {
        self.mail.remove_account(account_id).await?;
        self.sync_accounts()
    }

    fn x_allowance(&self, settings: &Settings) -> Result<u32> {
        let used: Daily = self.store.get("x_reads")?.unwrap_or_default();
        Ok(settings.x_daily_reads.saturating_sub(if used.day == today() { used.used } else { 0 }))
    }

    fn spend(&self, key: &str, amount: u32) -> Result<()> {
        let mut daily: Daily = self.store.get(key)?.unwrap_or_default();
        if daily.day != today() {
            daily = Daily { day: today(), used: 0 };
        }
        daily.used += amount;
        self.store.put(key, &daily)
    }

    async fn collect_one(&self, source: &Source, state: Value, x_allowance: u32) -> Result<Collected> {
        let ctx = Ctx {
            http: &self.http,
            pages: &self.pages,
            endpoints: &self.endpoints,
            secrets: self.secrets.as_ref(),
            mail: self.mail.as_ref(),
            whatsapp: self.whatsapp.as_ref(),
            now_ms: now_ms(),
            x_allowance,
        };
        sources::collect(&ctx, source, &state).await
    }

    /// Collects from a source once without keeping anything, to show what it would bring.
    pub async fn try_source(&self, source: &Source) -> Result<Trial> {
        let clean = Self::check_source(source)?;
        if clean.kind.is_private() {
            return Err(Error::Other("Mail and WhatsApp are tried by switching them on and running".into()));
        }
        let allowance = self.x_allowance(&self.settings()?)?.min(5);
        let collected = self.collect_one(&clean, Value::Null, allowance).await?;
        if collected.x_posts > 0 {
            self.spend("x_reads", collected.x_posts)?;
        }
        Ok(Trial {
            count: collected.found.len() as u32,
            titles: collected.found.iter().take(5).map(|f| text::clip(&f.title, 120)).collect(),
        })
    }

    // Items and briefs.

    /// One story by id, whatever its mark; `None` when it is gone.
    pub fn item(&self, id: i64) -> Result<Option<Item>> {
        self.store.item(id)
    }

    pub fn list_items(&self, filter: &ItemFilter) -> Result<Vec<Item>> {
        self.store.items(filter)
    }

    pub fn mark_item(&self, id: i64, mark: Mark, ctx: &ChangeCtx) -> Result<()> {
        self.set_item(id, ctx, |item| item.mark = mark)
    }

    /// The owner's own word on whether a message matters; `None` goes back to Envoy's verdict.
    pub fn set_important(&self, id: i64, important: Option<bool>, ctx: &ChangeCtx) -> Result<()> {
        self.set_item(id, ctx, |item| item.important = important)
    }

    pub fn set_opportunity_status(&self, id: i64, status: Option<OppStatus>, ctx: &ChangeCtx) -> Result<()> {
        self.set_item(id, ctx, |item| item.opp_status = status)
    }

    fn set_item(&self, id: i64, ctx: &ChangeCtx, edit: impl FnOnce(&mut ItemMarks)) -> Result<()> {
        self.change(ctx, |db| {
            let target = Target::Item(id);
            let before = read(db, &target)?;
            let mut marks = store::marks(db, id)?.ok_or(Error::NotFound)?;
            edit(&mut marks);
            store::set_marks(db, id, &marks)?;
            let after = read(db, &target)?;
            Ok(((), vec![Change { target, before, after }]))
        })
    }

    // Views.

    /// The saved filter of a view.
    pub fn view_filter(&self, name: ListName) -> Result<Option<ViewFilter>> {
        Ok(self.store.get::<ViewFilter>(&view_key(name.as_str()))?.filter(|f| !f.is_empty()))
    }

    /// Saves a view's filter, or clears it with `None` or an empty one. Returns what is saved now.
    /// A field the view does not have, or a source that does not exist, is refused.
    pub fn set_view(&self, name: ListName, filter: Option<&ViewFilter>, ctx: &ChangeCtx) -> Result<Option<ViewFilter>> {
        let clean = views::check(name, filter)?;
        self.change(ctx, |db| {
            if let Some(id) = clean.as_ref().and_then(|f| f.source_id)
                && store::source(db, id)?.is_none()
            {
                return Err(Error::NotFound);
            }
            let target = Target::View(name.as_str().into());
            let before = read(db, &target)?;
            match &clean {
                Some(filter) => store::put(db, &view_key(name.as_str()), &serde_json::to_value(filter)?)?,
                None => store::remove(db, &view_key(name.as_str()))?,
            }
            let after = read(db, &target)?;
            Ok((clean.clone(), vec![Change { target, before, after }]))
        })
    }

    /// What a view shows: `list` is the view's own choice (tab, search, paging), and the saved
    /// filter narrows it. Opportunities is always the opportunity lane and the Inbox always the
    /// messages. A condition in free words is asked of a model once per story and condition, so
    /// this can take a while the first time; when the model fails, the stories not yet answered are
    /// left out and `problem` says why.
    pub async fn view(&self, name: ListName, list: &ItemFilter) -> Result<ViewList> {
        let mut list = list.clone();
        match name {
            ListName::Opportunities => list.lane = Some(Lane::Opportunity),
            ListName::Inbox => list.private_only = true,
            ListName::Library => {}
        }
        let Some(filter) = self.view_filter(name)? else {
            return Ok(ViewList { items: self.store.items(&list)?, ..ViewList::default() });
        };
        let skip = list.offset.unwrap_or(0) as usize;
        let take = list.limit.unwrap_or(60).min(200) as usize;
        let words: Vec<&str> = [&list.query, &filter.query].into_iter().filter_map(|q| q.as_deref()).collect();
        let mut page = ItemFilter { query: Some(words.join(" ")), limit: Some(200), offset: Some(0), ..list.clone() };
        let today = today();
        let ahead = i64::from(filter.deadline_within_days.unwrap_or(0));
        let last = (Local::now() + TimeDelta::days(ahead)).format("%Y-%m-%d").to_string();
        let mut out = ViewList::default();
        let mut found = Vec::new();
        let mut at = 0;
        'pages: loop {
            page.offset = Some(at);
            let items = self.store.items(&page)?;
            let full = items.len() == 200;
            for item in items {
                if views::passes(&filter, &item, &today, &last) {
                    if found.len() == views::CONSIDER {
                        out.limited = true;
                        break 'pages;
                    }
                    found.push(item);
                }
            }
            at += 200;
            if !full {
                break;
            }
            if at >= LOOK_THROUGH {
                out.limited = true;
                break;
            }
        }
        if let Some(condition) = &filter.condition {
            let (fits, unchecked, problem) = self.fitting(condition, found).await?;
            (found, out.unchecked, out.problem) = (fits, unchecked, problem);
        }
        out.items = found.into_iter().skip(skip).take(take).collect();
        out.filter = Some(filter);
        Ok(out)
    }

    /// The stories that fit a condition, how many could not be answered, and why. Messages go to
    /// the task that judges messages, and only from sources that are switched on; everything else
    /// to the one that judges stories. A batch the model declines is split until the story that
    /// causes it stands alone and counts as not fitting, as does one it twice leaves out.
    async fn fitting(&self, condition: &str, found: Vec<Item>) -> Result<(Vec<Item>, u32, Option<String>)> {
        let _turn = self.asking.lock().await;
        let ids: Vec<i64> = found.iter().map(|i| i.id).collect();
        let mut known = self.store.answers(condition, &ids)?;
        let on: HashSet<i64> = self.store.sources()?.iter().filter(|s| s.enabled).map(|s| s.id).collect();
        let system = views::system(condition, &today());
        let mut problem = None;
        for (private, task) in [(false, ai::JUDGE), (true, ai::JUDGE_MAIL)] {
            let mut waiting = Vec::new();
            for item in &found {
                let allowed = !private || on.contains(&item.source_id);
                if item.source_kind.is_private() == private && allowed && !known.contains_key(&item.id) {
                    waiting.push((item.clone(), self.store.item_text(item.id)?));
                }
            }
            let mut queue: VecDeque<Vec<(Item, String)>> =
                waiting.chunks(views::BATCH).map(<[(Item, String)]>::to_vec).collect();
            let mut missed = HashSet::new();
            while let Some(batch) = queue.pop_front() {
                let request = ai::form_request(system.clone(), views::user(&batch), views::schema());
                let reply = self.model.answer(task, request).await.and_then(|answer| {
                    answer.structured.ok_or_else(|| Error::BadAnswer("The model answered without the form".into()))
                });
                let answers = match reply {
                    Ok(value) => views::answers(&value, &batch),
                    Err(Error::BadAnswer(_)) if batch.len() == 1 => vec![(batch[0].0.id, false)],
                    Err(Error::BadAnswer(_)) => {
                        let (a, b) = batch.split_at(batch.len() / 2);
                        queue.push_back(a.to_vec());
                        queue.push_back(b.to_vec());
                        continue;
                    }
                    Err(e) => {
                        problem.get_or_insert(e.to_string());
                        break;
                    }
                };
                for (id, fits) in &answers {
                    self.store.set_answer(*id, condition, *fits)?;
                    known.insert(*id, *fits);
                }
                let mut again = Vec::new();
                for pending in batch {
                    let id = pending.0.id;
                    if answers.iter().any(|(answered, _)| *answered == id) {
                        continue;
                    }
                    if missed.insert(id) {
                        again.push(pending);
                    } else {
                        self.store.set_answer(id, condition, false)?;
                        known.insert(id, false);
                    }
                }
                if !again.is_empty() {
                    queue.push_back(again);
                }
            }
        }
        let unchecked = found.iter().filter(|i| !known.contains_key(&i.id)).count() as u32;
        Ok((found.into_iter().filter(|i| known.get(&i.id) == Some(&true)).collect(), unchecked, problem))
    }

    /// The share of each source's recent stories that were not worth showing.
    pub fn source_noise(&self) -> Result<Vec<SourceNoise>> {
        let since = now_ms() - views::NOISE_DAYS * DAY_MS;
        self.store.noise(since, views::NOT_WORTH_BELOW, views::NOISE_FROM, UNJUDGEABLE)
    }

    /// Records that the owner is looking at Envoy now. After more than twelve hours without, the
    /// earlier time is kept as the start of the absence. This is not a change and is not recorded.
    pub fn seen(&self) -> Result<Seen> {
        self.store.transaction(
            |db| {
                let now = now_ms();
                let mut away_from_ms: Option<i64> = store::get(db, "away_from_ms")?;
                if let Some(last) = store::get::<i64>(db, "last_seen_ms")?
                    && now - last > views::AWAY_AFTER_MS
                {
                    away_from_ms = Some(last);
                    store::put(db, "away_from_ms", &last)?;
                }
                store::put(db, "last_seen_ms", &now)?;
                Ok(Seen { last_seen_ms: now, away_from_ms })
            },
            |_| Ok(()),
            |()| (),
        )
    }

    /// What came after `since_ms`. `None` means since the owner was last away: the last look when
    /// that is more than twelve hours ago, else the start of the latest such absence. Someone who
    /// has never been away has seen nothing yet to count from, so everything is listed.
    pub fn arrived_since(&self, since_ms: Option<i64>) -> Result<Arrived> {
        let since_ms = match since_ms {
            Some(since) => since,
            None => {
                let last: Option<i64> = self.store.get("last_seen_ms")?;
                let away: Option<i64> = self.store.get("away_from_ms")?;
                match last {
                    Some(last) if now_ms() - last > views::AWAY_AFTER_MS => last,
                    _ => away.unwrap_or(0),
                }
            }
        };
        // A deadline that passed before anyone ever looked was not missed.
        let from = if since_ms == 0 { Some(Local::now().naive_local()) } else { local(since_ms) };
        let from_day = from.map(|t| t.format("%Y-%m-%d").to_string()).unwrap_or_default();
        let until = (Local::now() + TimeDelta::days(7)).format("%Y-%m-%d").to_string();
        let failing = self
            .store
            .sources()?
            .into_iter()
            .filter(|s| s.enabled && s.last_error.is_some() && s.last_run_ms.is_some_and(|at| at > since_ms));
        Ok(Arrived {
            since_ms,
            briefs: self.store.briefs(since_ms, ARRIVED_MOST)?,
            important: self.store.important_since(since_ms, ARRIVED_MOST)?,
            stories: self.store.stories_since(since_ms, ARRIVED_MOST)?,
            deadlines: self.store.deadlines_since(since_ms, &from_day, &until, ARRIVED_MOST)?,
            failing: failing.collect(),
        })
    }

    pub fn list_briefs(&self) -> Result<Vec<BriefRef>> {
        self.store.briefs(0, 60)
    }

    pub fn get_brief(&self, id: i64) -> Result<Brief> {
        self.store.brief(id)?.ok_or(Error::NotFound)
    }

    pub fn brief_markdown(&self, id: i64) -> Result<String> {
        Ok(brief::markdown(&self.get_brief(id)?))
    }

    pub fn status(&self) -> RunStatus {
        self.status.lock().unwrap().clone()
    }

    pub fn overview(&self) -> Result<Overview> {
        let day = today();
        let todays = self.store.brief_of_day(&day)?;
        let is_today = todays.is_some();
        let brief = match todays {
            Some(b) => Some(b),
            None => self.store.latest_brief()?,
        };
        let until = (Local::now() + TimeDelta::days(7)).format("%Y-%m-%d").to_string();
        let settings = self.settings()?;
        let sources = self.store.sources()?;
        let messages_on = sources.iter().any(|s| s.enabled && s.kind.is_private());
        let needed = [Some(ai::JUDGE), messages_on.then_some(ai::JUDGE_MAIL), Some(ai::BRIEF)];
        let model_problem =
            needed.into_iter().flatten().find_map(|task| self.model.resolve(task).err().map(|e| e.to_string()));
        Ok(Overview {
            brief,
            is_today,
            deadlines: self.store.deadlines(&day, &until)?,
            status: self.status(),
            keys: self.key_status()?,
            model_ready: model_problem.is_none(),
            model_problem,
            profile_set: !settings.profile.trim().is_empty(),
            sources_enabled: sources.iter().filter(|s| s.enabled).count() as u32,
            last_collect_ms: self.store.get("last_collect_ms")?,
            waiting: self.store.waiting()?,
        })
    }

    // Runs.

    fn progress(&self, on: Progress<'_>, step: &str, detail: String) {
        let snapshot = {
            let mut status = self.status.lock().unwrap();
            status.running = !step.is_empty();
            status.step = step.to_string();
            status.detail = detail;
            status.clone()
        };
        on(&snapshot);
    }

    /// One run at a time across the window and the command line: an operating-system lock on a file
    /// in the data folder, released when the run ends or its process dies.
    fn lock(&self) -> Result<File> {
        let file =
            File::options().create(true).truncate(false).write(true).open(&self.lock_path).map_err(Error::other)?;
        file.try_lock().map_err(|_| Error::Busy)?;
        Ok(file)
    }

    /// What the schedule says is due now, run if anything is. `None` when nothing was due.
    pub async fn run_if_due(&self, on: Progress<'_>) -> Result<Option<RunReport>> {
        let settings = self.settings()?;
        let attempts: Attempts = self.store.get("brief_attempts")?.unwrap_or_default();
        let failed_today = attempts.day == today();
        let past = Past {
            last_collect: self.store.get::<i64>("last_collect_ms")?.and_then(local),
            last_brief_day: self
                .store
                .latest_brief()?
                .and_then(|b| chrono::NaiveDate::parse_from_str(&b.day, "%Y-%m-%d").ok()),
            failed_today: if failed_today { attempts.failed } else { 0 },
            last_attempt: if failed_today { local(attempts.last_ms) } else { None },
        };
        let due = schedule::due(
            Local::now().naive_local(),
            schedule::time_of(&settings.brief_time),
            settings.collect_every_min,
            &past,
        );
        if !due.brief && !due.collect {
            return Ok(None);
        }
        match self.run_inner(if due.brief { RunWhat::Brief } else { RunWhat::Collect }, false, on).await {
            Ok(report) => Ok(Some(report)),
            Err(Error::Busy) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Looks at WhatsApp chats that just arrived, if that source is on, and judges them.
    /// `None` when there is nothing to do or another run is in progress.
    pub async fn run_messages(&self, on: Progress<'_>) -> Result<Option<RunReport>> {
        if !self.store.sources()?.iter().any(|s| s.kind == SourceKind::WhatsApp && s.enabled) {
            return Ok(None);
        }
        match self.run_inner(RunWhat::Messages, false, on).await {
            Ok(report) => Ok(Some(report)),
            Err(Error::Busy) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Runs now because the owner asked. `Brief` replaces today's brief if there is one.
    pub async fn run(&self, what: RunWhat, on: Progress<'_>) -> Result<RunReport> {
        self.run_inner(what, true, on).await
    }

    async fn run_inner(&self, what: RunWhat, asked: bool, on: Progress<'_>) -> Result<RunReport> {
        let _lock = self.lock()?;
        let mut report = RunReport { started_ms: now_ms(), ..RunReport::default() };
        let result = self.pipeline(what, asked, &mut report, on).await;
        if let Err(e) = &result {
            report.note = Some(e.to_string());
        }
        report.finished_ms = now_ms();
        let _ = self.store.put("last_run", &report);
        {
            let mut status = self.status.lock().unwrap();
            status.last = Some(report.clone());
        }
        self.progress(on, "", String::new());
        result.map(|()| report)
    }

    async fn pipeline(&self, what: RunWhat, asked: bool, report: &mut RunReport, on: Progress<'_>) -> Result<()> {
        let settings = self.settings()?;
        self.sync_accounts()?;

        // 1. Collect. No model involved.
        let now = now_ms();
        let due =
            |s: &Source| s.last_run_ms.is_none_or(|last| now - last >= i64::from(s.every_min) * 60_000 || last > now);
        let (x_sources, others): (Vec<Source>, Vec<Source>) = self
            .store
            .sources()?
            .into_iter()
            .filter(|s| s.enabled)
            // Chats that just arrived are looked at alone, without reading anything else.
            .filter(|s| what != RunWhat::Messages || s.kind == SourceKind::WhatsApp)
            // X charges per post, so it always keeps to its own interval; a brief reads the rest afresh.
            .filter(|s| if s.kind == SourceKind::X || what == RunWhat::Collect && !asked { due(s) } else { true })
            .partition(|s| s.kind == SourceKind::X);
        self.progress(on, "collecting", format!("Reading {} sources", others.len() + x_sources.len()));
        let mut jobs = Vec::new();
        for source in &others {
            let state = self.store.source_state(source.id)?;
            jobs.push(self.collect_one(source, state, 0));
        }
        let results = join_all(jobs).await;
        let mut reached = 0;
        for (source, result) in others.iter().zip(results) {
            reached += self.keep(source, result, report)? as u32;
        }
        for source in &x_sources {
            let state = self.store.source_state(source.id)?;
            let result = self.collect_one(source, state, self.x_allowance(&settings)?).await;
            reached += self.keep(source, result, report)? as u32;
        }
        report.sources_read = (others.len() + x_sources.len()) as u32;
        if what != RunWhat::Messages && (reached > 0 || report.sources_read == 0) {
            self.store.put("last_collect_ms", &now_ms())?;
        }

        // 2. Judge what is new, within the day's limit.
        let judging = self.judge_all(&settings, report, on).await;
        // What was spent so far counts towards the next brief, also when judging failed.
        let mut usage: Usage = self.store.get("usage_pending")?.unwrap_or_default();
        usage.add(&report.usage);
        self.store.put("usage_pending", &usage)?;
        let failed = judging?;
        match &failed {
            Some(e @ Error::Model { kind: "no_model" | "not_connected", .. }) => report.note = Some(e.to_string()),
            Some(e) => report.note = Some(format!("Judging stopped: {e}")),
            None => {}
        }

        // Messages that turned out important, once each. The first run after switching a source on
        // could name a whole backlog, so the list is short.
        report.important = self.store.newly_important(20)?;

        // 3. Compose the brief.
        if what == RunWhat::Brief {
            let day = today();
            // Every source failing means no network: a brief made now would be made of nothing.
            let outcome = if report.sources_read > 0 && reached == 0 {
                Err(Error::Offline("any source, so no brief was written".into()))
            } else {
                self.compose(&settings, &day, asked, failed, usage.clone(), report, on).await
            };
            match outcome {
                Ok(()) => {
                    report.brief_made = true;
                    self.store.put("brief_attempts", &Attempts::default())?;
                    self.store.put("usage_pending", &Usage::default())?;
                }
                Err(e) => {
                    let mut attempts: Attempts = self.store.get("brief_attempts")?.unwrap_or_default();
                    if attempts.day != day {
                        attempts = Attempts { day: day.clone(), ..Attempts::default() };
                    }
                    // A run the owner asked for does not use up the schedule's attempts.
                    if !asked {
                        attempts.failed += 1;
                    }
                    attempts.last_ms = now_ms();
                    // A scheduled brief the model cannot do is delivered unjudged: at once when
                    // there is no model to try again, else after the last attempt.
                    let give_up = !asked
                        && e.is_model()
                        && (matches!(e.kind(), "no_model" | "not_connected") || attempts.failed >= MAX_ATTEMPTS);
                    if !give_up {
                        self.store.put("brief_attempts", &attempts)?;
                        self.store.tidy(now_ms(), settings.keep_days)?;
                        return Err(e);
                    }
                    self.save_unjudged(&day, &e.to_string(), &usage)?;
                    report.note = Some(e.to_string());
                    report.brief_made = true;
                    self.store.put("brief_attempts", &Attempts::default())?;
                    self.store.put("usage_pending", &Usage::default())?;
                }
            }
        }
        self.store.tidy(now_ms(), settings.keep_days)?;
        self.whatsapp.tidy(now_ms(), WHATSAPP_KEEP_DAYS)?;
        Ok(())
    }

    /// Stores what one source brought and records how it went. True when the source answered.
    fn keep(&self, source: &Source, result: Result<Collected>, report: &mut RunReport) -> Result<bool> {
        let now = now_ms();
        match result {
            Ok(collected) => {
                for found in &collected.found {
                    if found.title.trim().is_empty() && found.text.trim().is_empty() {
                        continue;
                    }
                    // A conversation is one row: its newest state replaces the earlier one.
                    let carried = match found.extra.get("thread").and_then(Value::as_str) {
                        Some(thread) => self.store.drop_thread(source.id, thread, &found.external_id)?,
                        None => None,
                    };
                    report.new_items += self.store.insert_found(source, found, now)? as u32;
                    if let Some(important) = carried {
                        self.store.carry_important(source.id, &found.external_id, important)?;
                    }
                }
                if let Some(state) = &collected.state {
                    self.store.set_source_state(source.id, state)?;
                }
                if collected.x_posts > 0 {
                    self.spend("x_reads", collected.x_posts)?;
                    report.usage.x_posts += collected.x_posts;
                }
                self.store.record_collection(source.id, now, None)?;
                Ok(true)
            }
            Err(e) => {
                let message = e.to_string();
                self.store.record_collection(source.id, now, Some(&message))?;
                report.errors.push(SourceError { source: source.name.clone(), message });
                Ok(false)
            }
        }
    }

    /// Judges waiting stories in batches. Mail and chats are judged in requests of their own, by
    /// their own task, apart from public stories. A batch the model declines or answers badly is
    /// split until the story that causes it stands alone and is set aside. Any other failure stops
    /// that task only, its stories wait, and the first such failure is returned.
    async fn judge_all(&self, settings: &Settings, report: &mut RunReport, on: Progress<'_>) -> Result<Option<Error>> {
        let judged: Daily = self.store.get("judged")?.unwrap_or_default();
        let mut allowance = settings.judge_limit.saturating_sub(if judged.day == today() { judged.used } else { 0 });
        let mut queue: VecDeque<(&'static str, Vec<Pending>)> = VecDeque::new();
        for (mail, task) in [(true, ai::JUDGE_MAIL), (false, ai::JUDGE)] {
            let pending = self.store.pending(mail, allowance)?;
            allowance = allowance.saturating_sub(pending.len() as u32);
            queue.extend(pending.chunks(judge::BATCH).map(|c| (task, c.to_vec())));
        }
        let total: usize = queue.iter().map(|(_, batch)| batch.len()).sum();
        if total == 0 {
            return Ok(None);
        }
        let examples = self.store.examples(20)?;
        let corrections = self.store.corrections(20)?;
        let system = judge::system(&settings.profile, &examples, &corrections, &today());
        let schema = judge::schema();
        let mut missed: HashMap<i64, u8> = HashMap::new();
        let mut failed = None;
        while !queue.is_empty() {
            self.progress(on, "judging", format!("Judged {} of {total} stories", report.judged));
            let round: Vec<(&'static str, Vec<Pending>)> =
                (0..JUDGE_AT_ONCE).filter_map(|_| queue.pop_front()).collect();
            let mut jobs = Vec::new();
            for (task, batch) in &round {
                let request = ai::form_request(system.clone(), judge::user(batch), schema.clone());
                jobs.push(self.model.answer(task, request));
            }
            let replies = join_all(jobs).await;
            let mut stopped = HashSet::new();
            for ((task, batch), reply) in round.into_iter().zip(replies) {
                let reply = reply.and_then(|answer| {
                    report.usage.spend(task, &answer.resolved, answer.usage);
                    answer.structured.ok_or_else(|| Error::BadAnswer("The model answered without the form".into()))
                });
                match reply {
                    Ok(value) => {
                        let verdicts = judge::verdicts(&value, &batch);
                        for (id, verdict) in &verdicts {
                            self.store.set_verdict(*id, verdict, now_ms())?;
                        }
                        report.judged += verdicts.len() as u32;
                        self.spend("judged", verdicts.len() as u32)?;
                        // Stories the model left out get one more try, then are set aside.
                        let mut again = Vec::new();
                        for pending in batch {
                            if verdicts.iter().any(|(id, _)| *id == pending.id) {
                                continue;
                            }
                            let tries = missed.entry(pending.id).or_insert(0);
                            *tries += 1;
                            if *tries >= 2 {
                                self.set_aside(pending.id)?;
                            } else {
                                again.push(pending);
                            }
                        }
                        if !again.is_empty() {
                            queue.push_back((task, again));
                        }
                    }
                    Err(Error::BadAnswer(_)) => {
                        if batch.len() == 1 {
                            self.set_aside(batch[0].id)?;
                        } else {
                            let (a, b) = batch.split_at(batch.len() / 2);
                            queue.push_back((task, a.to_vec()));
                            queue.push_back((task, b.to_vec()));
                        }
                    }
                    Err(e) => {
                        stopped.insert(task);
                        failed.get_or_insert(e);
                    }
                }
            }
            queue.retain(|(task, _)| !stopped.contains(task));
        }
        Ok(failed)
    }

    /// Saves today's brief as the newest stories of each source, saying why it was not judged.
    /// The stories are not marked as used, so that a later brief can still choose them.
    fn save_unjudged(&self, day: &str, reason: &str, usage: &Usage) -> Result<()> {
        let since = now_ms() - 3 * DAY_MS;
        let sources = self.store.sources()?;
        let mut newest = Vec::new();
        for source in sources.iter().filter(|s| s.enabled) {
            let filter = ItemFilter { source_id: Some(source.id), limit: Some(UNJUDGED_MOST), ..ItemFilter::default() };
            let fresh: VecDeque<Item> = self
                .store
                .items(&filter)?
                .into_iter()
                .filter(|i| i.found_ms >= since && i.brief_id.is_none() && i.lane != Some(Lane::None))
                .collect();
            newest.push(fresh);
        }
        // One from each source in turn, so that a busy source does not take every place.
        let mut chosen = Vec::new();
        while chosen.len() < UNJUDGED_MOST as usize && newest.iter().any(|q| !q.is_empty()) {
            for queue in &mut newest {
                if chosen.len() < UNJUDGED_MOST as usize {
                    chosen.extend(queue.pop_front());
                }
            }
        }
        let opportunity_sources: HashSet<i64> =
            sources.iter().filter(|s| s.lane_hint == Some(Lane::Opportunity)).map(|s| s.id).collect();
        let brief = brief::unjudged(reason, chosen, &opportunity_sources);
        self.store.save_brief(day, &brief.headline, &brief.body(), usage, &[], now_ms())?;
        Ok(())
    }

    /// A story the model could not judge is kept out of the way instead of being asked again forever.
    fn set_aside(&self, id: i64) -> Result<()> {
        let verdict = Verdict {
            lane: Lane::None,
            score: 0,
            summary: String::new(),
            why: UNJUDGEABLE.into(),
            tags: vec![],
            opportunity: None,
        };
        self.store.set_verdict(id, &verdict, now_ms())
    }

    #[allow(clippy::too_many_arguments)]
    async fn compose(
        &self,
        settings: &Settings,
        day: &str,
        asked: bool,
        judging_failed: Option<Error>,
        mut usage: Usage,
        report: &mut RunReport,
        on: Progress<'_>,
    ) -> Result<()> {
        if asked {
            // A rebuild may choose again among the stories of the brief it replaces.
            self.store.release_brief(day)?;
        }
        let since = now_ms() - 3 * DAY_MS;
        let mut offer = Offer {
            knowledge: self.store.shortlist(Lane::Knowledge, brief::MIN_SCORE, since, brief::OFFER_KNOWLEDGE)?,
            opportunities: self.store.shortlist(
                Lane::Opportunity,
                brief::MIN_SCORE,
                since,
                brief::OFFER_OPPORTUNITIES,
            )?,
            mail: self.store.shortlist(Lane::Mail, brief::MIN_SCORE, since, brief::OFFER_MAIL)?,
            texts: HashMap::new(),
            pages: HashMap::new(),
        };
        // Nothing could be judged and nothing judged earlier is left: an empty brief would
        // claim that nothing needed attention.
        if offer.is_empty()
            && report.judged == 0
            && let Some(e) = judging_failed
        {
            return Err(e);
        }
        let composed = if offer.is_empty() {
            Composed::empty()
        } else {
            self.progress(on, "composing", "Reading the shortlisted pages".into());
            for item in offer.knowledge.iter().chain(&offer.opportunities).chain(&offer.mail) {
                offer.texts.insert(item.id, self.store.item_text(item.id)?);
            }
            // Pages are read for public stories only. A link that arrived by mail is never fetched.
            let readable: Vec<(i64, String)> = offer
                .knowledge
                .iter()
                .chain(&offer.opportunities)
                .filter(|i| !i.source_kind.is_private())
                .filter_map(|i| i.url.clone().map(|u| (i.id, u)))
                .collect();
            for group in readable.chunks(PAGES_AT_ONCE) {
                let mut jobs = Vec::new();
                for (_, url) in group {
                    jobs.push(text::fetch_text(&self.pages, url, "page", self.endpoints.allow_local));
                }
                for ((id, _), page) in group.iter().zip(join_all(jobs).await) {
                    if let Ok(page) = page
                        && page.len() > 200
                    {
                        offer.pages.insert(*id, text::clip(&page, brief::PAGE_TEXT));
                    }
                }
            }
            self.progress(on, "composing", "Writing the brief".into());
            let system = brief::system(&settings.profile, day);
            let request = ai::form_request(system, brief::user(&offer), brief::schema());
            let answer = self.model.answer(ai::BRIEF, request).await?;
            let mut spent = Usage::default();
            spent.spend(ai::BRIEF, &answer.resolved, answer.usage);
            usage.add(&spent);
            report.usage.add(&spent);
            let reply =
                answer.structured.ok_or_else(|| Error::BadAnswer("The model answered without the form".into()))?;
            brief::finish(&reply, &offer)
        };
        for (id, facts) in &composed.facts {
            self.store.set_opportunity(*id, facts)?;
        }
        self.store.save_brief(day, &composed.headline, &composed.body(), &usage, &composed.item_ids(), now_ms())?;
        Ok(())
    }
}

fn changed(target: &Target) -> Changed {
    match target {
        Target::Source(id) => Changed::Source(*id),
        Target::Settings => Changed::Settings,
        Target::Profile => Changed::Profile,
        Target::Item(id) => Changed::Item(*id),
        Target::View(name) => Changed::View(name.clone()),
    }
}

fn view_key(name: &str) -> String {
    format!("view:{name}")
}

/// What a target holds, in the form the record of changes keeps.
fn read(db: &Connection, target: &Target) -> Result<Option<String>> {
    let json = |value: &Value| value.to_string();
    Ok(match target {
        Target::Source(id) => match store::source(db, *id)? {
            Some(source) => Some(serde_json::to_string(&SourceFields::from(source))?),
            None => None,
        },
        Target::Settings => {
            let settings: Settings = store::get(db, "settings")?.unwrap_or_default();
            let mut fields = serde_json::to_value(settings)?;
            if let Some(fields) = fields.as_object_mut() {
                fields.remove("profile");
            }
            Some(json(&fields))
        }
        Target::Profile => Some(store::get::<Settings>(db, "settings")?.unwrap_or_default().profile),
        Target::Item(id) => match store::marks(db, *id)? {
            Some(marks) => Some(serde_json::to_string(&marks)?),
            None => None,
        },
        Target::View(name) => store::get::<Value>(db, &view_key(name))?.map(|v| json(&v)),
    })
}

/// A source Envoy adds itself for a connected account or link, off until the owner switches it on.
fn own_source(kind: SourceKind, name: String, config: SourceConfig, every_min: u32) -> Source {
    Source {
        id: 0,
        kind,
        name,
        config,
        lane_hint: None,
        enabled: false,
        every_min,
        last_run_ms: None,
        last_ok_ms: None,
        last_error: None,
        item_count: 0,
    }
}

/// The most stories a brief that was not judged lists.
const UNJUDGED_MOST: u32 = 20;
/// Days of WhatsApp message text kept on this computer.
const WHATSAPP_KEEP_DAYS: u32 = 30;
