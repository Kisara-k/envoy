//! `requests.db`. A request is one row holding its JSON, with the columns the queue is searched by.
//! Every change goes through `update`, so two writers never lose each other's.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::{Connection, OptionalExtension, params};

use super::error::{Error, Result};
use super::model::{Request, State};

pub(super) struct Store {
    db: Mutex<Connection>,
}

pub(super) fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// The state column.
fn name(state: State) -> &'static str {
    match state {
        State::Waiting => "waiting",
        State::Working => "working",
        State::NeedsAnswer => "needs_answer",
        State::NeedsApproval => "needs_approval",
        State::ReviewReady => "review_ready",
        State::Done => "done",
        State::Stopped => "stopped",
    }
}

fn read(data: &str) -> Result<Request> {
    serde_json::from_str(data).map_err(Error::store)
}

fn find(db: &Connection, id: i64) -> Result<Request> {
    let data: Option<String> =
        db.query_row("SELECT data FROM requests WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    read(&data.ok_or(Error::NotFound)?)
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(Error::store)?;
        }
        let db = Connection::open(path)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS requests (id INTEGER PRIMARY KEY AUTOINCREMENT, \
             state TEXT NOT NULL, queued INTEGER NOT NULL, data TEXT NOT NULL);",
        )?;
        Ok(Self { db: Mutex::new(db) })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Saves a new request at the end of the line and gives it its id.
    pub fn insert(&self, mut request: Request) -> Result<Request> {
        let mut db = self.lock();
        let tx = db.transaction()?;
        tx.execute(
            "INSERT INTO requests (state, queued, data) VALUES (?1, \
             (SELECT COALESCE(MAX(queued), 0) + 1 FROM requests), '')",
            [name(request.state)],
        )?;
        request.id = tx.last_insert_rowid();
        let data = serde_json::to_string(&request).map_err(Error::store)?;
        tx.execute("UPDATE requests SET data = ?2 WHERE id = ?1", params![request.id, data])?;
        tx.commit()?;
        Ok(request)
    }

    pub fn get(&self, id: i64) -> Result<Request> {
        find(&self.lock(), id)
    }

    /// Changes one request. Nothing is saved when `change` fails. A request that becomes waiting
    /// joins the end of the line.
    pub fn update<T>(&self, id: i64, change: impl FnOnce(&mut Request) -> Result<T>) -> Result<T> {
        let db = self.lock();
        let mut request = find(&db, id)?;
        let before = request.state;
        let out = change(&mut request)?;
        request.updated = now();
        let data = serde_json::to_string(&request).map_err(Error::store)?;
        let rejoins = request.state == State::Waiting && before != State::Waiting;
        db.execute(
            "UPDATE requests SET state = ?2, data = ?3, queued = CASE WHEN ?4 THEN \
             (SELECT COALESCE(MAX(queued), 0) + 1 FROM requests) ELSE queued END WHERE id = ?1",
            params![id, name(request.state), data, rejoins],
        )?;
        Ok(out)
    }

    fn many(&self, sql: &str, params: impl rusqlite::Params) -> Result<Vec<Request>> {
        let db = self.lock();
        let mut statement = db.prepare(sql)?;
        let rows = statement.query_map(params, |r| r.get::<_, String>(0))?;
        rows.map(|data| read(&data?)).collect()
    }

    /// Newest first.
    pub fn list(&self, limit: usize) -> Result<Vec<Request>> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        self.many("SELECT data FROM requests ORDER BY id DESC LIMIT ?1", [limit])
    }

    pub fn working(&self) -> Result<Vec<Request>> {
        self.many("SELECT data FROM requests WHERE state = ?1", [name(State::Working)])
    }

    /// The request that has waited longest.
    pub fn next_waiting(&self) -> Result<Option<Request>> {
        Ok(self
            .many("SELECT data FROM requests WHERE state = ?1 ORDER BY queued LIMIT 1", [name(State::Waiting)])?
            .pop())
    }
}
