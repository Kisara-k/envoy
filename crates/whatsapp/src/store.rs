//! SQLite `whatsapp.db`: the text of messages received since linking. Nothing here talks to
//! WhatsApp; the link writes, the digest library and the window read.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::Result;
use crate::model::{Chat, ChatNews, Incoming, Message};

/// Characters kept of one message.
const MESSAGE_TEXT: usize = 2_000;
const DAY_MS: i64 = 86_400_000;

pub struct Store {
    db: Mutex<Connection>,
}

impl Store {
    pub fn open(data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(data_dir).map_err(crate::Error::other)?;
        let db = Connection::open(data_dir.join("whatsapp.db"))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS chats (
                 jid TEXT PRIMARY KEY, name TEXT NOT NULL DEFAULT '', is_group INTEGER NOT NULL, last_ms INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS messages (
                 chat TEXT NOT NULL, id TEXT NOT NULL, sender_name TEXT NOT NULL, ts_ms INTEGER NOT NULL,
                 text TEXT NOT NULL, from_me INTEGER NOT NULL, PRIMARY KEY (chat, id));
             CREATE INDEX IF NOT EXISTS messages_by_time ON messages (chat, ts_ms);",
        )?;
        Ok(Self { db: Mutex::new(db) })
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether a session exists. Written by the link, read by everything else.
    pub fn linked(&self) -> Result<bool> {
        let value: Option<String> =
            self.db().query_row("SELECT value FROM meta WHERE key = 'linked'", [], |r| r.get(0)).optional()?;
        Ok(value.as_deref() == Some("1"))
    }

    pub fn set_linked(&self, linked: bool) -> Result<()> {
        self.db().execute(
            "INSERT INTO meta (key, value) VALUES ('linked', ?1) ON CONFLICT (key) DO UPDATE SET value = ?1",
            [if linked { "1" } else { "0" }],
        )?;
        Ok(())
    }

    /// Records a message once. True when it was new.
    pub fn record(&self, message: &Incoming) -> Result<bool> {
        let text: String = message.text.trim().chars().take(MESSAGE_TEXT).collect();
        if message.chat.is_empty() || message.id.is_empty() || text.is_empty() {
            return Ok(false);
        }
        let db = self.db();
        let added = db.execute(
            "INSERT OR IGNORE INTO messages (chat, id, sender_name, ts_ms, text, from_me) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![message.chat, message.id, message.sender_name.trim(), message.ts_ms, text, message.from_me],
        )?;
        // A person's chat is named after them, never after the owner; a group by its subject.
        let name = if message.is_group {
            message.group_name.clone().unwrap_or_default()
        } else if message.from_me {
            String::new()
        } else {
            message.sender_name.trim().to_string()
        };
        db.execute(
            "INSERT INTO chats (jid, name, is_group, last_ms) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (jid) DO UPDATE SET
                 name = CASE WHEN ?2 != '' THEN ?2 ELSE name END, last_ms = MAX(last_ms, ?4)",
            params![message.chat, name, message.is_group, message.ts_ms],
        )?;
        Ok(added > 0)
    }

    fn chat_of(r: &rusqlite::Row<'_>) -> rusqlite::Result<Chat> {
        let jid: String = r.get(0)?;
        let mut name: String = r.get(1)?;
        let is_group: bool = r.get(2)?;
        if name.is_empty() {
            name = if is_group { "Group chat".into() } else { number_of(&jid) };
        }
        Ok(Chat { jid, name, is_group, last_ms: r.get(3)? })
    }

    /// Chats with stored messages, the most recent first.
    pub fn chats(&self) -> Result<Vec<Chat>> {
        let db = self.db();
        let mut stmt = db.prepare("SELECT jid, name, is_group, last_ms FROM chats ORDER BY last_ms DESC LIMIT 200")?;
        let rows = stmt.query_map([], Self::chat_of)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn chat(&self, jid: &str) -> Result<Option<Chat>> {
        Ok(self
            .db()
            .query_row("SELECT jid, name, is_group, last_ms FROM chats WHERE jid = ?1", [jid], Self::chat_of)
            .optional()?)
    }

    /// The latest `limit` messages of a chat, oldest first.
    pub fn messages(&self, chat: &str, limit: u32) -> Result<Vec<Message>> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT id, sender_name, ts_ms, text, from_me FROM (
                 SELECT rowid AS seq, id, sender_name, ts_ms, text, from_me FROM messages WHERE chat = ?1
                 ORDER BY ts_ms DESC, rowid DESC LIMIT ?2)
             ORDER BY ts_ms, seq",
        )?;
        let rows = stmt.query_map(params![chat, limit], |r| {
            Ok(Message { id: r.get(0)?, sender_name: r.get(1)?, ts_ms: r.get(2)?, text: r.get(3)?, from_me: r.get(4)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Chats in which someone else wrote after `since_ms` and where the owner has not written
    /// last, each with its latest `per_chat` messages.
    pub fn news(&self, since_ms: i64, groups: bool, per_chat: u32) -> Result<Vec<ChatNews>> {
        let chats: Vec<Chat> = {
            let db = self.db();
            let mut stmt = db.prepare(
                "SELECT c.jid, c.name, c.is_group, c.last_ms FROM chats c
                 WHERE (c.is_group = 0 OR ?2)
                   AND EXISTS (SELECT 1 FROM messages m WHERE m.chat = c.jid AND m.from_me = 0 AND m.ts_ms > ?1)
                   AND (SELECT m.from_me FROM messages m WHERE m.chat = c.jid ORDER BY m.ts_ms DESC, m.rowid DESC LIMIT 1) = 0
                 ORDER BY c.last_ms DESC LIMIT 100",
            )?;
            let rows = stmt.query_map(params![since_ms, groups], Self::chat_of)?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut news = Vec::new();
        for chat in chats {
            let messages = self.messages(&chat.jid, per_chat)?;
            news.push(ChatNews { chat, messages });
        }
        Ok(news)
    }

    /// (chats, messages) stored.
    pub fn counts(&self) -> Result<(u32, u32)> {
        let db = self.db();
        Ok((
            db.query_row("SELECT COUNT(*) FROM chats", [], |r| r.get(0))?,
            db.query_row("SELECT COUNT(*) FROM messages", [], |r| r.get(0))?,
        ))
    }

    /// Forgets messages older than `keep_days` and chats left without any.
    pub fn tidy(&self, now_ms: i64, keep_days: u32) -> Result<()> {
        let db = self.db();
        db.execute("DELETE FROM messages WHERE ts_ms < ?1", [now_ms - i64::from(keep_days.max(1)) * DAY_MS])?;
        db.execute("DELETE FROM chats WHERE jid NOT IN (SELECT DISTINCT chat FROM messages)", [])?;
        Ok(())
    }

    /// Removes every stored message and the mark that a session exists.
    pub fn clear(&self) -> Result<()> {
        self.db().execute_batch("DELETE FROM messages; DELETE FROM chats; DELETE FROM meta;")?;
        Ok(())
    }
}

/// A phone number for a chat without a known name: the part of the address before `@`.
fn number_of(jid: &str) -> String {
    let user = jid.split(['@', ':']).next().unwrap_or(jid);
    if jid.ends_with("@s.whatsapp.net") && user.chars().all(|c| c.is_ascii_digit()) {
        format!("+{user}")
    } else {
        "Unknown contact".into()
    }
}
