//! `DigestService`: the one interface to everything that is not mail. It runs the pipeline
//! (collect, merge, judge, compose) and answers the window's and the command line's questions.
//! It holds no HTTP, SQL or prompt text of its own.

use std::collections::{HashMap, VecDeque};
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

use crate::brief::{self, Composed, Offer};
use crate::changes::{Change, ChangeCtx, ChangeLog, Target};
use crate::error::{Error, Result};
use crate::host::{Changed, Host};
use crate::judge;
use crate::llm::{self, Client, Spent};
use crate::model::*;
use crate::schedule::{self, Past};
use crate::sources::{self, Collected, Ctx};
use crate::store::{self, ItemMarks, Pending, Store, Verdict};
use crate::{catalog, text};

const DAY_MS: i64 = 86_400_000;
/// Requests to the model that run at the same time while judging.
const JUDGE_AT_ONCE: usize = 3;
/// Pages read at the same time for the shortlist.
const PAGES_AT_ONCE: usize = 6;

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
    lock_path: PathBuf,
    host: Arc<dyn Host>,
    log: Arc<dyn ChangeLog>,
    /// The database's `data_version` when it was last looked at.
    seen_version: Mutex<i64>,
}

/// The fields of a source that a change can set, as `Target::Source` holds them.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceFields {
    kind: SourceKind,
    name: String,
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
            lock_path: config.data_dir.join("envoy.lock"),
            host: config.host,
            log: config.log,
            seen_version,
        };
        // Settings that cannot be read leave everything read-only.
        service.host.set_read_only(service.settings().map_or(true, |s| s.read_only));
        service.sync_accounts()?;
        Ok(service)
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
        for model in [&mut clean.judge_model, &mut clean.brief_model] {
            *model = model.trim().to_string();
        }
        clean.endpoint = clean.endpoint.trim().trim_end_matches('/').to_string();
        if clean.engine == Engine::Compatible {
            let ok = url::Url::parse(&clean.endpoint).is_ok_and(|u| matches!(u.scheme(), "http" | "https"));
            if !ok {
                return Err(Error::Other("Give the address of the model endpoint, starting with http".into()));
            }
            if clean.judge_model.is_empty() || clean.brief_model.is_empty() {
                return Err(Error::Other("Name the models the endpoint should use".into()));
            }
        }
        let (judge, brief) = clean.engine.models();
        if clean.judge_model.is_empty() {
            clean.judge_model = judge.into();
        }
        if clean.brief_model.is_empty() {
            clean.brief_model = brief.into();
        }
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

    /// The model client for the chosen engine, or what is still missing for it.
    fn client(&self, settings: &Settings) -> Result<Client> {
        match settings.engine {
            Engine::Claude => self
                .endpoints
                .claude_program
                .clone()
                .or_else(llm::find_claude)
                .map(|program| Client::ClaudeCode { program })
                .ok_or_else(|| {
                    Error::NeedsSetup(
                        "Claude Code is not installed. Install it and sign in with your Claude plan, or choose another model engine in Settings".into(),
                    )
                }),
            Engine::Compatible if settings.endpoint.is_empty() => {
                Err(Error::NeedsSetup("Give the address of the model endpoint in Settings".into()))
            }
            Engine::Compatible => Ok(Client::compatible(
                self.http.clone(),
                &settings.endpoint,
                self.secrets.get(KeyName::Model.entry())?,
            )),
            Engine::Anthropic => self
                .secrets
                .get(KeyName::Anthropic.entry())?
                .map(|key| Client::anthropic(self.http.clone(), &self.endpoints.anthropic, key))
                .ok_or(Error::NeedsKey),
        }
    }

    pub fn key_status(&self) -> Result<KeyStatus> {
        let has = |name: KeyName| self.secrets.get(name.entry()).map(|v| v.is_some());
        Ok(KeyStatus {
            anthropic: has(KeyName::Anthropic)?,
            model: has(KeyName::Model)?,
            x: has(KeyName::X)?,
            reddit: has(KeyName::Reddit)?,
        })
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

    /// Switching a mail or WhatsApp source off, or leaving groups out again, removes what was
    /// collected.
    fn forget_switched_off(db: &Connection, old: &Source, new: &Source) -> Result<()> {
        if old.kind.is_private() && (old.enabled && !new.enabled || old.config.groups && !new.config.groups) {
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

    pub fn list_briefs(&self) -> Result<Vec<BriefRef>> {
        self.store.briefs(60)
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
        Ok(Overview {
            brief,
            is_today,
            deadlines: self.store.deadlines(&day, &until)?,
            status: self.status(),
            keys: self.key_status()?,
            engine: settings.engine,
            model_ready: self.client(&settings).is_ok(),
            profile_set: !settings.profile.trim().is_empty(),
            sources_enabled: self.store.sources()?.iter().filter(|s| s.enabled).count() as u32,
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
        let client = self.client(&settings);
        let mut usage: Usage = self.store.get("usage_pending")?.unwrap_or_default();
        if report.usage.x_posts > 0 {
            let charged = f64::from(report.usage.x_posts) * X_POST_USD;
            usage.x_posts += report.usage.x_posts;
            usage.cost_usd += charged;
            report.usage.cost_usd += charged;
            self.store.put("usage_pending", &usage)?;
        }
        match &client {
            Err(missing) => report.note = Some(missing.to_string()),
            Ok(client) => {
                let spent = self.judge_all(client, &settings, report, on).await;
                let (spent, stopped) = match spent {
                    Ok(spent) => (spent, None),
                    Err((spent, e)) => (spent, Some(e)),
                };
                usage.judge_in += spent.input;
                usage.judge_out += spent.output;
                let (cost, unknown) = client.cost(&settings.judge_model, spent);
                usage.cost_usd += cost;
                usage.cost_unknown |= unknown;
                report.usage.judge_in = spent.input;
                report.usage.judge_out = spent.output;
                report.usage.cost_usd += cost;
                self.store.put("usage_pending", &usage)?;
                if let Some(e) = stopped {
                    report.note = Some(format!("Judging stopped: {e}"));
                }
            }
        }

        // Messages that turned out important, once each. The first run after switching a source on
        // could name a whole backlog, so the list is short.
        report.important = self.store.newly_important(20)?;

        // 3. Compose the brief.
        if what == RunWhat::Brief {
            let day = today();
            let outcome = match &client {
                Err(missing) => Err(Error::NeedsSetup(missing.to_string())),
                // Every source failing means no network: a brief made now would be made of nothing.
                Ok(_) if report.sources_read > 0 && reached == 0 => {
                    Err(Error::Offline("any source, so no brief was written".into()))
                }
                Ok(client) => self.compose(client, &settings, &day, asked, usage, report, on).await,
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
                    self.store.put("brief_attempts", &attempts)?;
                    self.store.tidy(now_ms(), settings.keep_days)?;
                    return Err(e);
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

    /// Judges waiting stories in batches. Mail is judged in requests of its own, apart from public
    /// stories. A batch the model declines or answers badly is split until the story that causes it
    /// stands alone and is set aside. Returns the tokens spent, also when judging had to stop.
    async fn judge_all(
        &self,
        client: &Client,
        settings: &Settings,
        report: &mut RunReport,
        on: Progress<'_>,
    ) -> std::result::Result<Spent, (Spent, Error)> {
        let mut spent = Spent::default();
        let fail = |spent: Spent| move |e: Error| (spent, e);
        let judged: Daily = self.store.get("judged").map_err(fail(spent))?.unwrap_or_default();
        let mut allowance = settings.judge_limit.saturating_sub(if judged.day == today() { judged.used } else { 0 });
        let mut queue: VecDeque<Vec<Pending>> = VecDeque::new();
        for mail in [true, false] {
            let pending = self.store.pending(mail, allowance).map_err(fail(spent))?;
            allowance = allowance.saturating_sub(pending.len() as u32);
            queue.extend(pending.chunks(judge::BATCH).map(<[Pending]>::to_vec));
        }
        let total: usize = queue.iter().map(Vec::len).sum();
        if total == 0 {
            return Ok(spent);
        }
        let examples = self.store.examples(20).map_err(fail(spent))?;
        let corrections = self.store.corrections(20).map_err(fail(spent))?;
        let system = judge::system(&settings.profile, &examples, &corrections, &today());
        let schema = judge::schema();
        let mut missed: HashMap<i64, u8> = HashMap::new();
        while !queue.is_empty() {
            self.progress(on, "judging", format!("Judged {} of {total} stories", report.judged));
            let round: Vec<Vec<Pending>> = (0..JUDGE_AT_ONCE).filter_map(|_| queue.pop_front()).collect();
            let prompts: Vec<String> = round.iter().map(|batch| judge::user(batch)).collect();
            let mut jobs = Vec::new();
            for prompt in &prompts {
                jobs.push(client.json(&settings.judge_model, "low", &system, prompt, &schema));
            }
            let replies = join_all(jobs).await;
            for (batch, reply) in round.into_iter().zip(replies) {
                match reply {
                    Ok((value, used)) => {
                        spent.input += used.input;
                        spent.output += used.output;
                        let verdicts = judge::verdicts(&value, &batch);
                        for (id, verdict) in &verdicts {
                            self.store.set_verdict(*id, verdict, now_ms()).map_err(fail(spent))?;
                        }
                        report.judged += verdicts.len() as u32;
                        self.spend("judged", verdicts.len() as u32).map_err(fail(spent))?;
                        // Stories the model left out get one more try, then are set aside.
                        let mut again = Vec::new();
                        for pending in batch {
                            if verdicts.iter().any(|(id, _)| *id == pending.id) {
                                continue;
                            }
                            let tries = missed.entry(pending.id).or_insert(0);
                            *tries += 1;
                            if *tries >= 2 {
                                self.set_aside(pending.id).map_err(fail(spent))?;
                            } else {
                                again.push(pending);
                            }
                        }
                        if !again.is_empty() {
                            queue.push_back(again);
                        }
                    }
                    Err(Error::Refused | Error::BadAnswer(_)) => {
                        if batch.len() == 1 {
                            self.set_aside(batch[0].id).map_err(fail(spent))?;
                        } else {
                            let (a, b) = batch.split_at(batch.len() / 2);
                            queue.push_back(a.to_vec());
                            queue.push_back(b.to_vec());
                        }
                    }
                    Err(e) => return Err((spent, e)),
                }
            }
        }
        Ok(spent)
    }

    /// A story the model could not judge is kept out of the way instead of being asked again forever.
    fn set_aside(&self, id: i64) -> Result<()> {
        let verdict = Verdict {
            lane: Lane::None,
            score: 0,
            summary: String::new(),
            why: "Could not be judged".into(),
            tags: vec![],
            opportunity: None,
        };
        self.store.set_verdict(id, &verdict, now_ms())
    }

    #[allow(clippy::too_many_arguments)]
    async fn compose(
        &self,
        client: &Client,
        settings: &Settings,
        day: &str,
        asked: bool,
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
            let (reply, spent) =
                client.json(&settings.brief_model, "medium", &system, &brief::user(&offer), &brief::schema()).await?;
            usage.brief_in += spent.input;
            usage.brief_out += spent.output;
            let (cost, unknown) = client.cost(&settings.brief_model, spent);
            usage.cost_usd += cost;
            usage.cost_unknown |= unknown;
            report.usage.brief_in = spent.input;
            report.usage.brief_out = spent.output;
            report.usage.cost_usd += cost;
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

/// What X charges for one post read (list price, read 2026-12-15).
const X_POST_USD: f64 = 0.005;
/// Days of WhatsApp message text kept on this computer.
const WHATSAPP_KEEP_DAYS: u32 = 30;
