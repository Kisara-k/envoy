//! SQLite store for everything the digest keeps: sources, collected items, briefs and settings.
//! No credential is ever written here. Unlike the mail cache this cannot be rebuilt, so schema
//! changes are stepwise migrations keyed on `user_version`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::model::*;
use crate::text;

const DAY_MS: i64 = 86_400_000;
/// How long a removed source and its stories are kept, so that removing can be undone.
const REMOVED_KEEP_MS: i64 = 7 * DAY_MS;
/// Stories are compared for likeness with those found this recently.
const SAME_STORY_WINDOW_MS: i64 = 3 * DAY_MS;
/// The most characters of an item's text that are kept.
pub(crate) const TEXT_CAP: usize = 4_000;

pub(crate) struct Store {
    db: Mutex<Connection>,
}

/// An item as the judging step needs it.
#[derive(Debug, Clone)]
pub(crate) struct Pending {
    pub id: i64,
    pub source_name: String,
    pub kind: SourceKind,
    pub lane_hint: Option<Lane>,
    pub title: String,
    pub author: String,
    pub text: String,
    pub published_ms: Option<i64>,
    pub signals: String,
    pub coverage: u32,
}

/// The owner's words on one story, as the journal holds them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ItemMarks {
    pub mark: Mark,
    pub important: Option<bool>,
    pub opp_status: Option<OppStatus>,
}

/// What judging decided about one item.
#[derive(Debug, Clone)]
pub(crate) struct Verdict {
    pub lane: Lane,
    pub score: u32,
    pub summary: String,
    pub why: String,
    pub tags: Vec<String>,
    pub opportunity: Option<Opportunity>,
}

const ITEM_COLUMNS: &str = "i.id, i.source_id, COALESCE(s.name, 'Removed source'), COALESCE(s.kind, 'feed'), i.url,
    i.title, i.author, substr(i.text, 1, 400), i.published_ms, i.found_ms, i.extra,
    (SELECT COUNT(*) FROM items c WHERE c.same_as = i.id AND c.source_id NOT IN
       (SELECT id FROM sources WHERE removed_ms IS NOT NULL)), i.lane, i.score, i.summary, i.why, i.tags, i.opp,
    i.mark, i.opp_status, i.brief_id, i.important";
/// Whether a row counts as important: the owner's mark, else the verdict (`IMPORTANT_SCORE`).
const IMPORTANT: &str = "COALESCE(i.important, i.lane IS NOT NULL AND i.lane != 'none' AND i.score >= 7)";
const ITEM_FROM: &str = "FROM items i LEFT JOIN sources s ON s.id = i.source_id";

fn signals_of(extra: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(points) = extra.get("points").and_then(Value::as_i64) {
        parts.push(format!("{points} points"));
    }
    if let Some(comments) = extra.get("comments").and_then(Value::as_i64) {
        parts.push(format!("{comments} comments"));
    }
    if let Some(likes) = extra.get("likes").and_then(Value::as_i64) {
        parts.push(format!("{likes} likes"));
    }
    parts.join(", ")
}

fn item_of(r: &Row<'_>) -> rusqlite::Result<Item> {
    let extra: Value = serde_json::from_str(&r.get::<_, String>(10)?).unwrap_or(Value::Null);
    let text_of = |key: &str| extra.get(key).and_then(Value::as_str).map(str::to_string);
    let mail = match (text_of("accountId"), text_of("threadId")) {
        (Some(account_id), Some(thread_id)) => Some(MailRef { account_id, thread_id }),
        _ => None,
    };
    let lane: Option<String> = r.get(12)?;
    let lane = lane.as_deref().and_then(Lane::parse);
    let score: Option<u32> = r.get(13)?;
    let important_set: Option<bool> = r.get(21)?;
    let opp: Option<String> = r.get(17)?;
    let status: Option<String> = r.get(19)?;
    Ok(Item {
        id: r.get(0)?,
        source_id: r.get(1)?,
        source_name: r.get(2)?,
        source_kind: SourceKind::parse(&r.get::<_, String>(3)?).unwrap_or(SourceKind::Feed),
        url: r.get(4)?,
        discussion: text_of("discussion"),
        title: r.get(5)?,
        author: r.get(6)?,
        excerpt: r.get(7)?,
        published_ms: r.get(8)?,
        found_ms: r.get(9)?,
        signals: signals_of(&extra),
        coverage: r.get(11)?,
        lane,
        score,
        summary: r.get::<_, Option<String>>(14)?.unwrap_or_default(),
        why: r.get::<_, Option<String>>(15)?.unwrap_or_default(),
        tags: r.get::<_, Option<String>>(16)?.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(),
        opportunity: opp.and_then(|o| serde_json::from_str(&o).ok()),
        mark: Mark::parse(&r.get::<_, String>(18)?),
        opp_status: status.as_deref().and_then(OppStatus::parse),
        brief_id: r.get(20)?,
        mail,
        chat: text_of("chat"),
        important: important_set
            .unwrap_or(lane.is_some_and(|l| l != Lane::None) && score.is_some_and(|s| s >= IMPORTANT_SCORE)),
        important_set,
    })
}

fn source_of(r: &Row<'_>) -> rusqlite::Result<Source> {
    let lane: Option<String> = r.get(4)?;
    Ok(Source {
        id: r.get(0)?,
        kind: SourceKind::parse(&r.get::<_, String>(1)?).unwrap_or(SourceKind::Feed),
        name: r.get(2)?,
        config: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
        lane_hint: lane.as_deref().and_then(Lane::parse),
        enabled: r.get::<_, i64>(5)? != 0,
        every_min: r.get(6)?,
        last_run_ms: r.get(7)?,
        last_ok_ms: r.get(8)?,
        last_error: r.get(9)?,
        item_count: r.get(10)?,
    })
}

const SOURCE_SELECT: &str = "SELECT s.id, s.kind, s.name, s.config, s.lane_hint, s.enabled, s.every_min, s.last_run_ms,
    s.last_ok_ms, s.last_error, (SELECT COUNT(*) FROM items i WHERE i.source_id = s.id) FROM sources s WHERE s.removed_ms IS NULL";

impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir).map_err(Error::other)?;
        let db = Connection::open(dir.join("envoy.db"))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        // Removed mail text must not linger in freed pages of the file.
        db.pragma_update(None, "secure_delete", "ON")?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < 1 {
            db.execute_batch(
                "CREATE TABLE sources (
                     id INTEGER PRIMARY KEY, kind TEXT NOT NULL, name TEXT NOT NULL, config TEXT NOT NULL,
                     lane_hint TEXT, enabled INTEGER NOT NULL DEFAULT 1, every_min INTEGER NOT NULL DEFAULT 180,
                     state TEXT NOT NULL DEFAULT '{}', last_run_ms INTEGER, last_ok_ms INTEGER, last_error TEXT);
                 CREATE TABLE items (
                     id INTEGER PRIMARY KEY, source_id INTEGER NOT NULL, external_id TEXT NOT NULL, url TEXT,
                     canon_url TEXT, title TEXT NOT NULL, author TEXT NOT NULL DEFAULT '', text TEXT NOT NULL DEFAULT '',
                     published_ms INTEGER, found_ms INTEGER NOT NULL, same_as INTEGER, extra TEXT NOT NULL DEFAULT '{}',
                     judged_ms INTEGER, lane TEXT, score INTEGER, summary TEXT, why TEXT, tags TEXT, opp TEXT,
                     mark TEXT NOT NULL DEFAULT 'none', opp_status TEXT, brief_id INTEGER,
                     UNIQUE (source_id, external_id));
                 CREATE INDEX items_canon ON items (canon_url);
                 CREATE INDEX items_found ON items (found_ms);
                 CREATE INDEX items_same ON items (same_as);
                 CREATE TABLE briefs (
                     id INTEGER PRIMARY KEY, day TEXT NOT NULL UNIQUE, created_ms INTEGER NOT NULL,
                     headline TEXT NOT NULL, body TEXT NOT NULL, usage TEXT NOT NULL);
                 CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 PRAGMA user_version = 1;",
            )?;
        }
        if version < 2 {
            db.execute_batch(
                "ALTER TABLE items ADD COLUMN important INTEGER;
                 ALTER TABLE items ADD COLUMN notified INTEGER NOT NULL DEFAULT 0;
                 PRAGMA user_version = 2;",
            )?;
        }
        if version < 3 {
            // Sources are removed by a mark. Ids are never given out again, so that a record of a
            // change cannot come to point at another source or story.
            db.execute_batch(
                "BEGIN IMMEDIATE;
                 CREATE TABLE sources_new (
                     id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, name TEXT NOT NULL, config TEXT NOT NULL,
                     lane_hint TEXT, enabled INTEGER NOT NULL DEFAULT 1, every_min INTEGER NOT NULL DEFAULT 180,
                     state TEXT NOT NULL DEFAULT '{}', last_run_ms INTEGER, last_ok_ms INTEGER, last_error TEXT,
                     removed_ms INTEGER);
                 INSERT INTO sources_new (id, kind, name, config, lane_hint, enabled, every_min, state, last_run_ms,
                                          last_ok_ms, last_error)
                     SELECT id, kind, name, config, lane_hint, enabled, every_min, state, last_run_ms, last_ok_ms,
                            last_error FROM sources;
                 DROP TABLE sources;
                 ALTER TABLE sources_new RENAME TO sources;
                 CREATE TABLE items_new (
                     id INTEGER PRIMARY KEY AUTOINCREMENT, source_id INTEGER NOT NULL, external_id TEXT NOT NULL,
                     url TEXT, canon_url TEXT, title TEXT NOT NULL, author TEXT NOT NULL DEFAULT '',
                     text TEXT NOT NULL DEFAULT '', published_ms INTEGER, found_ms INTEGER NOT NULL, same_as INTEGER,
                     extra TEXT NOT NULL DEFAULT '{}', judged_ms INTEGER, lane TEXT, score INTEGER, summary TEXT,
                     why TEXT, tags TEXT, opp TEXT, mark TEXT NOT NULL DEFAULT 'none', opp_status TEXT,
                     brief_id INTEGER, important INTEGER, notified INTEGER NOT NULL DEFAULT 0,
                     UNIQUE (source_id, external_id));
                 INSERT INTO items_new (id, source_id, external_id, url, canon_url, title, author, text, published_ms,
                                        found_ms, same_as, extra, judged_ms, lane, score, summary, why, tags, opp, mark,
                                        opp_status, brief_id, important, notified)
                     SELECT id, source_id, external_id, url, canon_url, title, author, text, published_ms, found_ms,
                            same_as, extra, judged_ms, lane, score, summary, why, tags, opp, mark, opp_status,
                            brief_id, important, notified FROM items;
                 DROP TABLE items;
                 ALTER TABLE items_new RENAME TO items;
                 CREATE INDEX items_canon ON items (canon_url);
                 CREATE INDEX items_found ON items (found_ms);
                 CREATE INDEX items_same ON items (same_as);
                 PRAGMA user_version = 3;
                 COMMIT;",
            )?;
        }
        if version < 4 {
            // A model's yes or no on one story for one condition of a view's filter.
            db.execute_batch(
                "BEGIN IMMEDIATE;
                 CREATE TABLE answers (
                     item_id INTEGER NOT NULL, condition TEXT NOT NULL, fits INTEGER NOT NULL,
                     PRIMARY KEY (item_id, condition));
                 PRAGMA user_version = 4;
                 COMMIT;",
            )?;
        }
        Ok(Self { db: Mutex::new(db) })
    }

    /// Changes in one transaction, which no other process can write into. Nothing is kept unless
    /// `commit` is called on what `write` leaves; `seal` decides that.
    pub fn transaction<T, S>(
        &self,
        write: impl FnOnce(&Connection) -> Result<T>,
        seal: impl FnOnce(&T) -> Result<S>,
        failed: impl FnOnce(S),
    ) -> Result<T> {
        let mut db = self.db();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let out = write(&tx)?;
        let sealed = seal(&out)?;
        if let Err(e) = tx.commit() {
            failed(sealed);
            return Err(e.into());
        }
        Ok(out)
    }

    /// Reads that need the connection itself.
    pub fn read<T>(&self, read: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        read(&self.db())
    }

    /// A number that moves when another connection has written to the file.
    pub fn data_version(&self) -> Result<i64> {
        Ok(self.db().query_row("PRAGMA data_version", [], |r| r.get(0))?)
    }

    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.db.lock().unwrap()
    }

    // Settings: small JSON values by key.

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        get(&self.db(), key)
    }

    pub fn put<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        put(&self.db(), key, value)
    }

    // Sources.

    pub fn sources(&self) -> Result<Vec<Source>> {
        sources(&self.db())
    }

    pub fn keeps_removed(&self, id: i64) -> Result<bool> {
        Ok(self.db().query_row(
            "SELECT EXISTS (SELECT 1 FROM sources WHERE id = ?1 AND removed_ms IS NOT NULL)",
            [id],
            |r| r.get(0),
        )?)
    }

    pub fn record_collection(&self, id: i64, now_ms: i64, error: Option<&str>) -> Result<()> {
        let db = self.db();
        match error {
            None => db.execute(
                "UPDATE sources SET last_run_ms = ?2, last_ok_ms = ?2, last_error = NULL WHERE id = ?1",
                params![id, now_ms],
            )?,
            Some(e) => db.execute(
                "UPDATE sources SET last_run_ms = ?2, last_error = ?3 WHERE id = ?1",
                params![id, now_ms, e],
            )?,
        };
        Ok(())
    }

    /// What a collector remembers between collections (a page snapshot, the newest post id).
    pub fn source_state(&self, id: i64) -> Result<Value> {
        let text: Option<String> =
            self.db().query_row("SELECT state FROM sources WHERE id = ?1", [id], |r| r.get(0)).optional()?;
        Ok(text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null))
    }

    pub fn set_source_state(&self, id: i64, state: &Value) -> Result<()> {
        self.db().execute("UPDATE sources SET state = ?2 WHERE id = ?1", params![id, state.to_string()])?;
        Ok(())
    }

    // Items.

    /// Stores what a collector found. Returns true when it is new. A story already known from
    /// another source (same link, or a title that is nearly the same among recent stories) is stored
    /// as further coverage of that story. Mail and watched pages are never merged.
    pub fn insert_found(&self, source: &Source, found: &Found, now_ms: i64) -> Result<bool> {
        let db = self.db();
        let known: Option<i64> = db
            .query_row(
                "SELECT id FROM items WHERE source_id = ?1 AND external_id = ?2",
                params![source.id, found.external_id],
                |r| r.get(0),
            )
            .optional()?;
        if known.is_some() {
            return Ok(false);
        }
        let canon = found.url.as_deref().and_then(text::canonical_url);
        let mergeable = !source.kind.is_private() && source.kind != SourceKind::Page;
        let mut same_as: Option<i64> = None;
        if mergeable {
            if let Some(canon) = &canon {
                same_as = db
                    .query_row(
                        "SELECT COALESCE(i.same_as, i.id) FROM items i JOIN sources s ON s.id = i.source_id
                         WHERE i.canon_url = ?1 AND s.kind NOT IN ('mail', 'whatsapp', 'page') AND s.removed_ms IS NULL
                         ORDER BY i.id LIMIT 1",
                        [canon],
                        |r| r.get(0),
                    )
                    .optional()?;
            }
            if same_as.is_none() {
                let words = text::title_words(&found.title);
                if words.len() >= 4 {
                    let mut stmt = db.prepare(
                        "SELECT i.id, i.title FROM items i JOIN sources s ON s.id = i.source_id
                         WHERE i.found_ms > ?1 AND i.same_as IS NULL AND s.kind NOT IN ('mail', 'whatsapp', 'page')
                           AND s.removed_ms IS NULL",
                    )?;
                    let recent = stmt.query_map([now_ms - SAME_STORY_WINDOW_MS], |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                    })?;
                    for row in recent {
                        let (id, title) = row?;
                        if text::title_likeness(&words, &text::title_words(&title)) >= text::SAME_STORY {
                            same_as = Some(id);
                            break;
                        }
                    }
                }
            }
        }
        let body = text::clip(&found.text, TEXT_CAP);
        let extra = if found.extra.is_null() { "{}".to_string() } else { found.extra.to_string() };
        db.execute(
            "INSERT INTO items (source_id, external_id, url, canon_url, title, author, text, published_ms, found_ms,
                                same_as, extra, opp)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                source.id,
                found.external_id,
                found.url.as_deref().filter(|u| text::is_web_link(u)),
                canon,
                text::clip(found.title.trim(), 300),
                text::clip(found.author.trim(), 120),
                body,
                found.published_ms,
                now_ms,
                same_as,
                extra,
                found.extra.get("opp").map(Value::to_string)
            ],
        )?;
        Ok(true)
    }

    /// Stories waiting to be judged, at most `limit`, taking turns between sources so that one
    /// busy source cannot use up the limit. `mail` selects mail items or everything else; only
    /// enabled sources count, so switching a mail account off stops its mail from being judged.
    pub fn pending(&self, mail: bool, limit: u32) -> Result<Vec<Pending>> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT id, name, kind, lane_hint, title, author, text, published_ms, extra, coverage FROM (
                 SELECT i.id, s.name, s.kind, s.lane_hint, i.title, i.author, i.text, i.published_ms, i.extra,
                        (SELECT COUNT(*) FROM items c WHERE c.same_as = i.id AND c.source_id NOT IN
                           (SELECT id FROM sources WHERE removed_ms IS NOT NULL)) AS coverage, i.found_ms,
                        ROW_NUMBER() OVER (PARTITION BY i.source_id ORDER BY i.found_ms DESC, i.id DESC) AS turn
                 FROM items i JOIN sources s ON s.id = i.source_id
                 WHERE i.judged_ms IS NULL AND i.same_as IS NULL AND s.enabled = 1 AND s.removed_ms IS NULL
                   AND (s.kind IN ('mail', 'whatsapp')) = ?1)
             ORDER BY turn, found_ms DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![mail as i64, limit], |r| {
            let extra: Value = serde_json::from_str(&r.get::<_, String>(8)?).unwrap_or(Value::Null);
            let lane: Option<String> = r.get(3)?;
            Ok(Pending {
                id: r.get(0)?,
                source_name: r.get(1)?,
                kind: SourceKind::parse(&r.get::<_, String>(2)?).unwrap_or(SourceKind::Feed),
                lane_hint: lane.as_deref().and_then(Lane::parse),
                title: r.get(4)?,
                author: r.get(5)?,
                text: r.get(6)?,
                published_ms: r.get(7)?,
                signals: signals_of(&extra),
                coverage: r.get(9)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn waiting(&self) -> Result<u32> {
        Ok(self.db().query_row(
            "SELECT COUNT(*) FROM items i JOIN sources s ON s.id = i.source_id
             WHERE i.judged_ms IS NULL AND i.same_as IS NULL AND s.enabled = 1 AND s.removed_ms IS NULL",
            [],
            |r| r.get(0),
        )?)
    }

    pub fn set_verdict(&self, id: i64, verdict: &Verdict, now_ms: i64) -> Result<()> {
        // Facts a collector already holds (Devpost's own data) are kept where judging has none.
        let db = self.db();
        let stored: Option<String> =
            db.query_row("SELECT opp FROM items WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten();
        let mut opp = verdict.opportunity.clone();
        if let (Some(new), Some(old)) =
            (opp.as_mut(), stored.and_then(|s| serde_json::from_str::<Opportunity>(&s).ok()))
        {
            merge_opportunity(new, &old);
        }
        db.execute(
            "UPDATE items SET judged_ms = ?2, lane = ?3, score = ?4, summary = ?5, why = ?6, tags = ?7,
                              opp = COALESCE(?8, opp) WHERE id = ?1",
            params![
                id,
                now_ms,
                verdict.lane.as_str(),
                verdict.score,
                verdict.summary,
                verdict.why,
                serde_json::to_string(&verdict.tags)?,
                opp.map(|o| serde_json::to_string(&o)).transpose()?,
            ],
        )?;
        Ok(())
    }

    pub fn set_opportunity(&self, id: i64, opp: &Opportunity) -> Result<()> {
        self.db().execute("UPDATE items SET opp = ?2 WHERE id = ?1", params![id, serde_json::to_string(opp)?])?;
        Ok(())
    }

    /// The newest stories the owner marked, as examples for judging.
    pub fn examples(&self, limit: u32) -> Result<Vec<(Mark, String)>> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT i.mark, i.title FROM items i JOIN sources s ON s.id = i.source_id
             WHERE i.mark != 'none' AND s.kind NOT IN ('mail', 'whatsapp') AND s.removed_ms IS NULL
             ORDER BY i.id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| Ok((Mark::parse(&r.get::<_, String>(0)?), r.get::<_, String>(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The best stories of a lane that could go into a brief: judged, scored at least `min_score`,
    /// not dismissed, not yet in a brief, found since `since_ms`, from a source that is still on.
    pub fn shortlist(&self, lane: Lane, min_score: u32, since_ms: i64, limit: u32) -> Result<Vec<Item>> {
        let db = self.db();
        let mut stmt = db.prepare(&format!(
            "SELECT {ITEM_COLUMNS} {ITEM_FROM}
             WHERE i.lane = ?1 AND i.score >= ?2 AND i.found_ms >= ?3 AND i.brief_id IS NULL AND i.same_as IS NULL
               AND i.mark NOT IN ('dismissed', 'less') AND COALESCE(i.opp_status, '') != 'dismissed' AND s.enabled = 1
               AND s.removed_ms IS NULL
             ORDER BY i.score DESC, i.found_ms DESC LIMIT ?4"
        ))?;
        let rows = stmt.query_map(params![lane.as_str(), min_score, since_ms, limit], item_of)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn item_text(&self, id: i64) -> Result<String> {
        Ok(self
            .db()
            .query_row("SELECT text FROM items WHERE id = ?1", [id], |r| r.get(0))
            .optional()?
            .unwrap_or_default())
    }

    pub fn item(&self, id: i64) -> Result<Option<Item>> {
        Ok(self
            .db()
            .query_row(
                &format!("SELECT {ITEM_COLUMNS} {ITEM_FROM} WHERE i.id = ?1 AND s.removed_ms IS NULL"),
                [id],
                item_of,
            )
            .optional()?)
    }

    pub fn items(&self, filter: &ItemFilter) -> Result<Vec<Item>> {
        let mut sql = format!("SELECT {ITEM_COLUMNS} {ITEM_FROM} WHERE i.same_as IS NULL AND s.removed_ms IS NULL");
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if let Some(lane) = filter.lane {
            args.push(Box::new(lane.as_str()));
            sql.push_str(&format!(" AND i.lane = ?{}", args.len()));
        }
        if filter.relevant_only {
            sql.push_str(" AND i.lane IS NOT NULL AND i.lane != 'none'");
        }
        if filter.private_only {
            sql.push_str(" AND s.kind IN ('mail', 'whatsapp') AND s.enabled = 1");
        }
        if filter.important_only {
            sql.push_str(&format!(" AND {IMPORTANT}"));
        }
        if let Some(source) = filter.source_id {
            args.push(Box::new(source));
            sql.push_str(&format!(" AND i.source_id = ?{}", args.len()));
        }
        match filter.mark {
            Some(mark) => {
                args.push(Box::new(mark.as_str()));
                sql.push_str(&format!(" AND i.mark = ?{}", args.len()));
            }
            None => sql.push_str(" AND i.mark != 'dismissed'"),
        }
        for word in filter.query.as_deref().unwrap_or_default().split_whitespace().take(12) {
            let escaped = word.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
            args.push(Box::new(format!("%{escaped}%")));
            let n = args.len();
            sql.push_str(&format!(
                " AND (i.title LIKE ?{n} ESCAPE '\\' OR i.summary LIKE ?{n} ESCAPE '\\' OR i.text LIKE ?{n} ESCAPE '\\')"
            ));
        }
        let by_score = filter.lane.is_some() || filter.relevant_only;
        sql.push_str(if filter.private_only {
            // Messages by when they were written, not when Envoy read them.
            " ORDER BY COALESCE(i.published_ms, i.found_ms) DESC, i.id DESC"
        } else if by_score && filter.query.is_none() {
            " ORDER BY date(i.found_ms / 1000, 'unixepoch') DESC, i.score DESC, i.id DESC"
        } else {
            " ORDER BY i.found_ms DESC, i.id DESC"
        });
        args.push(Box::new(filter.limit.unwrap_or(60).min(200)));
        sql.push_str(&format!(" LIMIT ?{}", args.len()));
        args.push(Box::new(filter.offset.unwrap_or(0)));
        sql.push_str(&format!(" OFFSET ?{}", args.len()));
        let db = self.db();
        let mut stmt = db.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args.iter().map(|a| a.as_ref())), item_of)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Makes room for the newest state of a conversation: earlier rows of the same conversation
    /// from this source go, unless the owner kept them or a brief used them. The owner's mark on
    /// importance carries over to the new row through the returned value.
    pub fn drop_thread(&self, source_id: i64, thread: &str, keep_external: &str) -> Result<Option<bool>> {
        let db = self.db();
        let carried: Option<bool> = db
            .query_row(
                "SELECT important FROM items WHERE source_id = ?1 AND json_extract(extra, '$.thread') = ?2
                   AND important IS NOT NULL ORDER BY id DESC LIMIT 1",
                params![source_id, thread],
                |r| r.get(0),
            )
            .optional()?;
        db.execute(
            "DELETE FROM items WHERE source_id = ?1 AND json_extract(extra, '$.thread') = ?2 AND external_id != ?3
               AND mark IN ('none', 'dismissed', 'less') AND brief_id IS NULL AND opp_status IS NULL",
            params![source_id, thread, keep_external],
        )?;
        Ok(carried)
    }

    pub fn carry_important(&self, source_id: i64, external_id: &str, important: bool) -> Result<()> {
        self.db().execute(
            "UPDATE items SET important = ?3 WHERE source_id = ?1 AND external_id = ?2 AND important IS NULL",
            params![source_id, external_id, important],
        )?;
        Ok(())
    }

    /// Important messages not yet reported, reported now: each is returned once.
    pub fn newly_important(&self, limit: u32) -> Result<Vec<Notice>> {
        let db = self.db();
        let mut stmt = db.prepare(&format!(
            "SELECT i.id, i.author, i.title, s.kind FROM items i JOIN sources s ON s.id = i.source_id
             WHERE s.kind IN ('mail', 'whatsapp') AND s.enabled = 1 AND s.removed_ms IS NULL AND i.judged_ms IS NOT NULL AND i.notified = 0
               AND i.mark != 'dismissed' AND {IMPORTANT}
             ORDER BY i.found_ms DESC LIMIT ?1"
        ))?;
        let rows = stmt.query_map([limit], |r| {
            let author: String = r.get(1)?;
            let title: String = r.get(2)?;
            let kind: String = r.get(3)?;
            // A mail's sender without the address; a chat by its name.
            let from =
                if kind == "whatsapp" { title } else { author.split('<').next().unwrap_or("").trim().to_string() };
            Ok(Notice { item_id: r.get(0)?, from, source_kind: kind })
        })?;
        let notices: Vec<Notice> = rows.collect::<rusqlite::Result<_>>()?;
        drop(stmt);
        db.execute(
            "UPDATE items SET notified = 1 WHERE judged_ms IS NOT NULL AND notified = 0
               AND source_id IN (SELECT id FROM sources WHERE kind IN ('mail', 'whatsapp'))",
            [],
        )?;
        Ok(notices)
    }

    /// Messages whose importance the owner set themselves, newest first: (important, who, subject).
    pub fn corrections(&self, limit: u32) -> Result<Vec<(bool, String, String)>> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT i.important, i.author, i.title FROM items i JOIN sources s ON s.id = i.source_id
             WHERE i.important IS NOT NULL AND s.kind IN ('mail', 'whatsapp') AND s.enabled = 1 AND s.removed_ms IS NULL
             ORDER BY i.id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Opportunities marked interested whose deadline falls between the two days (inclusive).
    pub fn deadlines(&self, from_day: &str, to_day: &str) -> Result<Vec<Item>> {
        let db = self.db();
        let mut stmt = db.prepare(&format!(
            "SELECT {ITEM_COLUMNS} {ITEM_FROM}
             WHERE i.opp_status = 'interested' AND json_extract(i.opp, '$.deadline') BETWEEN ?1 AND ?2
               AND s.removed_ms IS NULL
             ORDER BY json_extract(i.opp, '$.deadline')"
        ))?;
        let rows = stmt.query_map(params![from_day, to_day], item_of)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // Views.

    /// The stored answers to a condition, for those of `ids` that have one.
    pub fn answers(&self, condition: &str, ids: &[i64]) -> Result<HashMap<i64, bool>> {
        let db = self.db();
        let mut stmt = db.prepare("SELECT fits FROM answers WHERE item_id = ?1 AND condition = ?2")?;
        let mut known = HashMap::new();
        for id in ids {
            if let Some(fits) = stmt.query_row(params![id, condition], |r| r.get(0)).optional()? {
                known.insert(*id, fits);
            }
        }
        Ok(known)
    }

    pub fn set_answer(&self, id: i64, condition: &str, fits: bool) -> Result<()> {
        self.db().execute(
            "INSERT OR REPLACE INTO answers (item_id, condition, fits) VALUES (?1, ?2, ?3)",
            params![id, condition, fits],
        )?;
        Ok(())
    }

    /// Per source, how many stories were judged since `since_ms` and how many of them had no lane
    /// or a score below `below`. Sources with fewer than `from` judged stories are left out, and so
    /// are stories that could not be judged.
    pub fn noise(&self, since_ms: i64, below: u32, from: u32, unjudgeable: &str) -> Result<Vec<SourceNoise>> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT i.source_id, COUNT(*), SUM(i.lane = 'none' OR i.score < ?2) FROM items i
             JOIN sources s ON s.id = i.source_id
             WHERE i.judged_ms >= ?1 AND s.removed_ms IS NULL AND COALESCE(i.why, '') != ?4
             GROUP BY i.source_id HAVING COUNT(*) >= ?3 ORDER BY i.source_id",
        )?;
        let rows = stmt.query_map(params![since_ms, below, from, unjudgeable], |r| {
            let (judged, not_worth): (u32, u32) = (r.get(1)?, r.get(2)?);
            Ok(SourceNoise { source_id: r.get(0)?, judged, not_worth, share: f64::from(not_worth) / f64::from(judged) })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Important messages of switched-on sources that were collected after `since_ms`.
    pub fn important_since(&self, since_ms: i64, limit: u32) -> Result<Vec<Item>> {
        let db = self.db();
        let mut stmt = db.prepare(&format!(
            "SELECT {ITEM_COLUMNS} {ITEM_FROM}
             WHERE s.kind IN ('mail', 'whatsapp') AND s.enabled = 1 AND s.removed_ms IS NULL AND i.found_ms > ?1
               AND i.mark != 'dismissed' AND {IMPORTANT}
             ORDER BY i.found_ms DESC, i.id DESC LIMIT ?2"
        ))?;
        let rows = stmt.query_map(params![since_ms, limit], item_of)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Stories of public sources found after `since_ms`, newest first. Those judged not worth
    /// showing and dismissed ones are left out.
    pub fn stories_since(&self, since_ms: i64, limit: u32) -> Result<Vec<Item>> {
        let db = self.db();
        let mut stmt = db.prepare(&format!(
            "SELECT {ITEM_COLUMNS} {ITEM_FROM}
             WHERE s.kind NOT IN ('mail', 'whatsapp') AND s.removed_ms IS NULL AND i.same_as IS NULL
               AND i.found_ms > ?1 AND i.mark != 'dismissed' AND COALESCE(i.lane, '') != 'none'
             ORDER BY i.found_ms DESC, i.id DESC LIMIT ?2"
        ))?;
        let rows = stmt.query_map(params![since_ms, limit], item_of)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Opportunities, marked interested or found after `since_ms`, with a deadline between the two
    /// days, soonest first. Dismissed ones are left out.
    pub fn deadlines_since(&self, since_ms: i64, from_day: &str, to_day: &str, limit: u32) -> Result<Vec<Item>> {
        let db = self.db();
        let mut stmt = db.prepare(&format!(
            "SELECT {ITEM_COLUMNS} {ITEM_FROM}
             WHERE s.removed_ms IS NULL AND i.mark NOT IN ('dismissed', 'less')
               AND COALESCE(i.opp_status, '') != 'dismissed'
               AND (i.opp_status = 'interested' OR (i.lane = 'opportunity' AND i.found_ms > ?1))
               AND json_extract(i.opp, '$.deadline') BETWEEN ?2 AND ?3
             ORDER BY json_extract(i.opp, '$.deadline'), i.id LIMIT ?4"
        ))?;
        let rows = stmt.query_map(params![since_ms, from_day, to_day, limit], item_of)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // Briefs.

    /// Saves the day's brief, replacing an earlier one for the same day, and stamps its items, all
    /// or nothing. `entries` are stored as written; items are joined in when a brief is read.
    pub fn save_brief(
        &self,
        day: &str,
        headline: &str,
        body: &Value,
        usage: &Usage,
        items: &[i64],
        now_ms: i64,
    ) -> Result<i64> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let old: Option<i64> = tx.query_row("SELECT id FROM briefs WHERE day = ?1", [day], |r| r.get(0)).optional()?;
        if let Some(old) = old {
            tx.execute("UPDATE items SET brief_id = NULL WHERE brief_id = ?1", [old])?;
            tx.execute("DELETE FROM briefs WHERE id = ?1", [old])?;
        }
        tx.execute(
            "INSERT INTO briefs (day, created_ms, headline, body, usage) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![day, now_ms, headline, body.to_string(), serde_json::to_string(usage)?],
        )?;
        let id = tx.last_insert_rowid();
        for item in items {
            tx.execute("UPDATE items SET brief_id = ?2 WHERE id = ?1", params![item, id])?;
        }
        tx.commit()?;
        Ok(id)
    }

    /// Releases the items of a day's brief so that a rebuild can choose among them again.
    pub fn release_brief(&self, day: &str) -> Result<()> {
        self.db().execute(
            "UPDATE items SET brief_id = NULL WHERE brief_id = (SELECT id FROM briefs WHERE day = ?1)",
            [day],
        )?;
        Ok(())
    }

    fn read_brief(&self, where_sql: &str, arg: &dyn rusqlite::ToSql) -> Result<Option<Brief>> {
        let row: Option<(i64, String, i64, String, String, String)> = self
            .db()
            .query_row(
                &format!("SELECT id, day, created_ms, headline, body, usage FROM briefs {where_sql}"),
                [arg],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()?;
        let Some((id, day, created_ms, headline, body, usage)) = row else { return Ok(None) };
        let body: Value = serde_json::from_str(&body)?;
        let section = |name: &str| -> Result<Vec<Entry>> {
            let mut entries: Vec<Entry> =
                serde_json::from_value(body.get(name).cloned().unwrap_or(Value::Array(vec![])))?;
            for entry in &mut entries {
                entry.item = self.item(entry.item_id)?;
            }
            Ok(entries)
        };
        Ok(Some(Brief {
            id,
            day,
            created_ms,
            headline,
            knowledge: section("knowledge")?,
            opportunities: section("opportunities")?,
            mail: section("mail")?,
            usage: serde_json::from_str(&usage).unwrap_or_default(),
        }))
    }

    pub fn brief(&self, id: i64) -> Result<Option<Brief>> {
        self.read_brief("WHERE id = ?1", &id)
    }

    pub fn brief_of_day(&self, day: &str) -> Result<Option<Brief>> {
        self.read_brief("WHERE day = ?1", &day)
    }

    pub fn latest_brief(&self) -> Result<Option<Brief>> {
        self.read_brief("WHERE ?1 = 1 ORDER BY day DESC LIMIT 1", &1)
    }

    /// Briefs written after `since_ms`, newest day first.
    pub fn briefs(&self, since_ms: i64, limit: u32) -> Result<Vec<BriefRef>> {
        let db = self.db();
        let mut stmt =
            db.prepare("SELECT id, day, headline, body FROM briefs WHERE created_ms > ?1 ORDER BY day DESC LIMIT ?2")?;
        let rows = stmt.query_map(params![since_ms, limit], |r| {
            let body: Value = serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or(Value::Null);
            let count = |name: &str| body.get(name).and_then(Value::as_array).map_or(0, Vec::len) as u32;
            Ok(BriefRef {
                id: r.get(0)?,
                day: r.get(1)?,
                headline: r.get(2)?,
                entries: count("knowledge") + count("opportunities") + count("mail"),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Housekeeping after a run: sources removed more than seven days ago go with their stories,
    /// stories older than `keep_days` that the owner did not keep and no brief used are deleted,
    /// and mail text older than a week is cleared.
    pub fn tidy(&self, now_ms: i64, keep_days: u32) -> Result<()> {
        let db = self.db();
        let cutoff = now_ms - i64::from(keep_days.max(7)) * DAY_MS;
        let gone: Vec<i64> = db
            .prepare("SELECT id FROM sources WHERE removed_ms <= ?1")?
            .query_map([now_ms - REMOVED_KEEP_MS], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for id in gone {
            delete_source(&db, id)?;
        }
        db.execute(
            "DELETE FROM items WHERE found_ms < ?1 AND mark IN ('none', 'dismissed', 'less') AND brief_id IS NULL
               AND opp_status IS NULL AND id NOT IN (SELECT same_as FROM items WHERE same_as IS NOT NULL)
               AND source_id NOT IN (SELECT id FROM sources WHERE removed_ms IS NOT NULL)",
            [cutoff],
        )?;
        db.execute("DELETE FROM answers WHERE item_id NOT IN (SELECT id FROM items)", [])?;
        db.execute(
            "UPDATE items SET text = '' WHERE found_ms < ?1 AND text != ''
               AND source_id IN (SELECT id FROM sources WHERE kind IN ('mail', 'whatsapp'))",
            [now_ms - 7 * DAY_MS],
        )?;
        Ok(())
    }
}

// What a change does inside its transaction.

pub(crate) fn get<T: DeserializeOwned>(db: &Connection, key: &str) -> Result<Option<T>> {
    let text: Option<String> =
        db.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?;
    Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
}

pub(crate) fn put<T: Serialize>(db: &Connection, key: &str, value: &T) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
        params![key, serde_json::to_string(value)?],
    )?;
    Ok(())
}

pub(crate) fn remove(db: &Connection, key: &str) -> Result<()> {
    db.execute("DELETE FROM settings WHERE key = ?1", [key])?;
    Ok(())
}

/// Every source that has not been removed.
pub(crate) fn sources(db: &Connection) -> Result<Vec<Source>> {
    let mut stmt =
        db.prepare(&format!("{SOURCE_SELECT} ORDER BY s.kind IN ('mail', 'whatsapp'), s.name COLLATE NOCASE"))?;
    let rows = stmt.query_map([], source_of)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A source that has not been removed.
pub(crate) fn source(db: &Connection, id: i64) -> Result<Option<Source>> {
    Ok(db.query_row(&format!("{SOURCE_SELECT} AND s.id = ?1"), [id], source_of).optional()?)
}

pub(crate) fn save_source(db: &Connection, source: &Source) -> Result<i64> {
    let config = serde_json::to_string(&source.config)?;
    let lane = source.lane_hint.map(Lane::as_str);
    if source.id == 0 {
        db.execute(
            "INSERT INTO sources (kind, name, config, lane_hint, enabled, every_min) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![source.kind.as_str(), source.name, config, lane, source.enabled as i64, source.every_min],
        )?;
        Ok(db.last_insert_rowid())
    } else {
        let changed = db.execute(
            "UPDATE sources SET name = ?2, config = ?3, lane_hint = ?4, enabled = ?5, every_min = ?6 WHERE id = ?1",
            params![source.id, source.name, config, lane, source.enabled as i64, source.every_min],
        )?;
        if changed == 0 { Err(Error::NotFound) } else { Ok(source.id) }
    }
}

/// Puts a source back under its own id: unmarks a removed one, or adds it again when its removal
/// is older than the seven days.
pub(crate) fn restore_source(db: &Connection, source: &Source) -> Result<()> {
    let known = db.execute(
        "UPDATE sources SET kind = ?2, removed_ms = NULL WHERE id = ?1",
        params![source.id, source.kind.as_str()],
    )?;
    if known == 0 {
        db.execute(
            "INSERT INTO sources (id, kind, name, config) VALUES (?1, ?2, '', '{}')",
            params![source.id, source.kind.as_str()],
        )?;
    }
    save_source(db, source)?;
    Ok(())
}

/// Takes a source out of every list and run, keeping it and its stories for seven days. Stories
/// elsewhere that were counted as further coverage of its stories stand on their own again.
pub(crate) fn remove_source(db: &Connection, id: i64, now_ms: i64) -> Result<()> {
    db.execute(
        "UPDATE items SET same_as = NULL WHERE source_id != ?1
           AND same_as IN (SELECT id FROM items WHERE source_id = ?1)",
        [id],
    )?;
    db.execute("UPDATE sources SET removed_ms = ?2 WHERE id = ?1", params![id, now_ms])?;
    Ok(())
}

/// Removes the source and everything collected from it, for good: its account is gone, or it was
/// removed more than seven days ago.
pub(crate) fn delete_source(db: &Connection, id: i64) -> Result<()> {
    delete_items_of(db, id)?;
    db.execute("DELETE FROM sources WHERE id = ?1", [id])?;
    Ok(())
}

/// Removes what was collected from a source, keeping the source.
pub(crate) fn delete_items_of(db: &Connection, source_id: i64) -> Result<()> {
    db.execute(
        "UPDATE items SET same_as = NULL WHERE same_as IN (SELECT id FROM items WHERE source_id = ?1)",
        [source_id],
    )?;
    db.execute("DELETE FROM items WHERE source_id = ?1", [source_id])?;
    Ok(())
}

/// Forgets what a collector remembered, so that it starts afresh.
pub(crate) fn clear_source_state(db: &Connection, id: i64) -> Result<()> {
    db.execute("UPDATE sources SET state = 'null' WHERE id = ?1", [id])?;
    Ok(())
}

/// What the owner said about a story.
pub(crate) fn marks(db: &Connection, id: i64) -> Result<Option<ItemMarks>> {
    Ok(db
        .query_row("SELECT mark, important, opp_status FROM items WHERE id = ?1", [id], |r| {
            Ok(ItemMarks {
                mark: Mark::parse(&r.get::<_, String>(0)?),
                important: r.get(1)?,
                opp_status: r.get::<_, Option<String>>(2)?.as_deref().and_then(OppStatus::parse),
            })
        })
        .optional()?)
}

pub(crate) fn set_marks(db: &Connection, id: i64, marks: &ItemMarks) -> Result<()> {
    let changed = db.execute(
        "UPDATE items SET mark = ?2, important = ?3, opp_status = ?4 WHERE id = ?1",
        params![id, marks.mark.as_str(), marks.important, marks.opp_status.map(OppStatus::as_str)],
    )?;
    if changed == 0 { Err(Error::NotFound) } else { Ok(()) }
}

/// Fills what `new` does not know from `old`.
pub(crate) fn merge_opportunity(new: &mut Opportunity, old: &Opportunity) {
    let fill = |a: &mut String, b: &String| {
        if a.trim().is_empty() {
            a.clone_from(b);
        }
    };
    fill(&mut new.organizer, &old.organizer);
    fill(&mut new.eligibility, &old.eligibility);
    fill(&mut new.mode, &old.mode);
    fill(&mut new.cost, &old.cost);
    fill(&mut new.team, &old.team);
    fill(&mut new.prize, &old.prize);
    if new.deadline.is_none() {
        new.deadline.clone_from(&old.deadline);
        new.checked = old.checked;
    }
}
