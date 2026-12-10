//! SQLite cache. Only `accounts` is not rebuildable from Gmail; a schema change drops the rest.
//! No credential is ever written here.

use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::Result;
use crate::model::Account;

const SCHEMA_VERSION: i64 = 1;

pub(crate) struct Store {
    db: Mutex<Connection>,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir).map_err(crate::Error::other)?;
        let db = Connection::open(dir.join("mailroom.db"))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        // Removed mail must not linger in freed pages of the file.
        db.pragma_update(None, "secure_delete", "ON")?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version != SCHEMA_VERSION {
            db.execute_batch(
                "DROP TABLE IF EXISTS thread_summary; DROP TABLE IF EXISTS thread_full; DROP TABLE IF EXISTS list_cache;",
            )?;
        }
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS accounts (
                 id TEXT PRIMARY KEY, email TEXT NOT NULL, added_at INTEGER NOT NULL,
                 needs_sign_in INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE IF NOT EXISTS thread_summary (
                 account_id TEXT NOT NULL, thread_id TEXT NOT NULL, history_id TEXT NOT NULL, json TEXT NOT NULL,
                 PRIMARY KEY (account_id, thread_id));
             CREATE TABLE IF NOT EXISTS thread_full (
                 account_id TEXT NOT NULL, thread_id TEXT NOT NULL, history_id TEXT NOT NULL, json TEXT NOT NULL,
                 PRIMARY KEY (account_id, thread_id));
             CREATE TABLE IF NOT EXISTS list_cache (
                 view_key TEXT PRIMARY KEY, json TEXT NOT NULL, fetched_at INTEGER NOT NULL);",
        )?;
        db.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        Ok(Self { db: Mutex::new(db) })
    }

    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.db.lock().unwrap()
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        let db = self.db();
        let mut stmt = db.prepare("SELECT id, email, needs_sign_in FROM accounts ORDER BY added_at, id")?;
        let rows = stmt.query_map([], |r| {
            Ok(Account { id: r.get(0)?, email: r.get(1)?, needs_sign_in: r.get::<_, i64>(2)? != 0 })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Adds the account, or clears its sign-in flag when it is already there.
    pub fn upsert_account(&self, id: &str, email: &str, now_ms: i64) -> Result<()> {
        self.db().execute(
            "INSERT INTO accounts (id, email, added_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (id) DO UPDATE SET email = ?2, needs_sign_in = 0",
            params![id, email, now_ms],
        )?;
        Ok(())
    }

    pub fn set_needs_sign_in(&self, id: &str, value: bool) -> Result<()> {
        self.db().execute("UPDATE accounts SET needs_sign_in = ?2 WHERE id = ?1", params![id, value as i64])?;
        Ok(())
    }

    pub fn remove_account(&self, id: &str) -> Result<()> {
        let db = self.db();
        db.execute("DELETE FROM accounts WHERE id = ?1", [id])?;
        db.execute("DELETE FROM thread_summary WHERE account_id = ?1", [id])?;
        db.execute("DELETE FROM thread_full WHERE account_id = ?1", [id])?;
        // Lists mix accounts, so every cached list goes.
        db.execute("DELETE FROM list_cache", [])?;
        Ok(())
    }

    /// The cached JSON for a conversation, with the history id it was fetched at.
    pub fn thread(&self, table: Table, account: &str, thread: &str) -> Result<Option<(String, String)>> {
        let sql = format!("SELECT history_id, json FROM {} WHERE account_id = ?1 AND thread_id = ?2", table.name());
        Ok(self.db().query_row(&sql, params![account, thread], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    pub fn put_thread(&self, table: Table, account: &str, thread: &str, history: &str, json: &str) -> Result<()> {
        let sql = format!(
            "INSERT OR REPLACE INTO {} (account_id, thread_id, history_id, json) VALUES (?1, ?2, ?3, ?4)",
            table.name()
        );
        self.db().execute(&sql, params![account, thread, history, json])?;
        Ok(())
    }

    /// Forgets what is cached about a conversation, after it was changed.
    pub fn forget_thread(&self, account: &str, thread: &str) -> Result<()> {
        let db = self.db();
        for table in [Table::Summary, Table::Full] {
            let sql = format!("DELETE FROM {} WHERE account_id = ?1 AND thread_id = ?2", table.name());
            db.execute(&sql, params![account, thread])?;
        }
        Ok(())
    }

    pub fn list(&self, view_key: &str) -> Result<Option<String>> {
        Ok(self
            .db()
            .query_row("SELECT json FROM list_cache WHERE view_key = ?1", [view_key], |r| r.get(0))
            .optional()?)
    }

    pub fn put_list(&self, view_key: &str, json: &str, now_ms: i64) -> Result<()> {
        self.db().execute(
            "INSERT OR REPLACE INTO list_cache (view_key, json, fetched_at) VALUES (?1, ?2, ?3)",
            params![view_key, json, now_ms],
        )?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Table {
    Summary,
    Full,
}

impl Table {
    fn name(self) -> &'static str {
        match self {
            Table::Summary => "thread_summary",
            Table::Full => "thread_full",
        }
    }
}
