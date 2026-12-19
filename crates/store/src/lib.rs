//! SQLite persistence: migrations and repositories.

use std::{collections::HashSet, path::Path, sync::LazyLock};

use rusqlite::{Connection, OptionalExtension, params};
use rusqlite_migration::{M, Migrations};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the database failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("the database could not be upgraded: {0}")]
    Migration(#[from] rusqlite_migration::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

static MIGRATIONS: LazyLock<Migrations<'static>> =
    LazyLock::new(|| Migrations::new(vec![M::up(include_str!("../migrations/01-initial.sql"))]));

/// Cached responses older than this are deleted.
const CACHE_LIFETIME_MS: i64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedResponse {
    pub body: String,
    pub fetched_at: i64,
}

pub struct Store {
    db: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        Self::prepare(db)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut db: Connection) -> Result<Self> {
        db.pragma_update(None, "foreign_keys", true)?;
        MIGRATIONS.to_latest(&mut db)?;
        Ok(Self { db })
    }

    pub fn cached_response(&self, key: &str) -> Result<Option<CachedResponse>> {
        Ok(self
            .db
            .prepare_cached("SELECT body, fetched_at FROM response_cache WHERE key = ?1")?
            .query_row([key], |row| {
                Ok(CachedResponse {
                    body: row.get(0)?,
                    fetched_at: row.get(1)?,
                })
            })
            .optional()?)
    }

    pub fn cache_response(&self, key: &str, body: &str, now: i64) -> Result<()> {
        self.db.execute(
            "DELETE FROM response_cache WHERE fetched_at < ?1",
            [now - CACHE_LIFETIME_MS],
        )?;
        self.db.execute(
            "INSERT OR REPLACE INTO response_cache (key, body, fetched_at) VALUES (?1, ?2, ?3)",
            params![key, body, now],
        )?;
        Ok(())
    }

    /// Names of all races with a completed async.
    pub fn completed_races(&self) -> Result<HashSet<String>> {
        self.db
            .prepare_cached("SELECT race FROM asyncs WHERE state = 'complete'")?
            .query_map([], |row| row.get(0))?
            .map(|name| Ok(name?))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_valid() {
        MIGRATIONS.validate().unwrap();
    }

    #[test]
    fn cache_replaces_and_expires() {
        let store = Store::open_in_memory().unwrap();
        store.cache_response("a", "old", 1).unwrap();
        store.cache_response("a", "new", 2).unwrap();
        assert_eq!(
            store.cached_response("a").unwrap(),
            Some(CachedResponse {
                body: "new".into(),
                fetched_at: 2
            })
        );

        store
            .cache_response("b", "later", 3 + CACHE_LIFETIME_MS)
            .unwrap();
        assert_eq!(store.cached_response("a").unwrap(), None);
    }
}
