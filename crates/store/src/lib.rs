//! SQLite persistence: migrations and repositories.

use std::{collections::HashSet, path::Path, sync::LazyLock};

use racetime_async_core::{Outcome, Phase, Session, YourResult};
use rusqlite::{Connection, OptionalExtension, Row, params};
use rusqlite_migration::{M, Migrations};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the database failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("the database could not be upgraded: {0}")]
    Migration(#[from] rusqlite_migration::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

static MIGRATIONS: LazyLock<Migrations<'static>> = LazyLock::new(|| {
    Migrations::new(vec![
        M::up(include_str!("../migrations/01-initial.sql")),
        M::up(include_str!("../migrations/02-starred-categories.sql")),
    ])
});

/// Cached responses older than this are deleted.
const CACHE_LIFETIME_MS: i64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedResponse {
    pub body: String,
    pub fetched_at: i64,
}

/// A finished race exactly as racetime.gg sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaceRecord {
    pub detail: String,
    pub log: Option<String>,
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

    pub fn starred_categories(&self) -> Result<HashSet<String>> {
        self.db
            .prepare_cached("SELECT slug FROM starred_categories")?
            .query_map([], |row| row.get(0))?
            .map(|slug| Ok(slug?))
            .collect()
    }

    pub fn star_category(&self, slug: &str, starred: bool) -> Result<()> {
        self.db.execute(
            if starred {
                "INSERT OR IGNORE INTO starred_categories (slug) VALUES (?1)"
            } else {
                "DELETE FROM starred_categories WHERE slug = ?1"
            },
            [slug],
        )?;
        Ok(())
    }

    pub fn race(&self, name: &str) -> Result<Option<RaceRecord>> {
        Ok(self
            .db
            .prepare_cached("SELECT detail, log FROM races WHERE name = ?1")?
            .query_row([name], |row| {
                Ok(RaceRecord {
                    detail: row.get(0)?,
                    log: row.get(1)?,
                })
            })
            .optional()?)
    }

    pub fn save_race(&self, name: &str, race: &RaceRecord, now: i64) -> Result<()> {
        self.db.execute(
            "INSERT INTO races (name, detail, log, fetched_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (name) DO UPDATE
             SET detail = excluded.detail, log = excluded.log, fetched_at = excluded.fetched_at",
            params![name, race.detail, race.log, now],
        )?;
        Ok(())
    }

    /// Your run of a race, if you have started one.
    pub fn session(&self, race: &str) -> Result<Option<Session>> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT started_at, state, outcome, result_ms FROM asyncs WHERE race = ?1",
            )?
            .query_row([race], read_session)
            .optional()?)
    }

    /// The race you are in the middle of.
    pub fn active_race(&self) -> Result<Option<String>> {
        Ok(self
            .db
            .query_row(
                "SELECT race FROM asyncs WHERE state <> 'complete'",
                [],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Fails if this race has a session or another one is active.
    pub fn insert_session(&self, race: &str, session: &Session) -> Result<()> {
        let (state, outcome, ms) = columns(session.phase());
        self.db.execute(
            "INSERT INTO asyncs (race, started_at, state, outcome, result_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![race, session.started_at(), state, outcome, ms],
        )?;
        Ok(())
    }

    pub fn update_session(&self, race: &str, session: &Session) -> Result<()> {
        let (state, outcome, ms) = columns(session.phase());
        self.db.execute(
            "UPDATE asyncs SET state = ?2, outcome = ?3, result_ms = ?4 WHERE race = ?1",
            params![race, state, outcome, ms],
        )?;
        Ok(())
    }

    pub fn delete_session(&self, race: &str) -> Result<()> {
        self.db
            .execute("DELETE FROM asyncs WHERE race = ?1", [race])?;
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

fn columns(phase: Phase) -> (&'static str, Option<&'static str>, Option<i64>) {
    let (state, result) = match phase {
        Phase::Running => ("running", None),
        Phase::Pending(result) => ("pending", Some(result)),
        Phase::Complete(completed) => ("complete", Some(completed.result())),
    };
    let outcome = result.map(|r| match r.outcome {
        Outcome::Finished => "finished",
        Outcome::Forfeited => "forfeited",
    });
    (state, outcome, result.map(|r| r.ms))
}

/// The table's CHECK constraints rule out any other text in these columns.
fn read_session(row: &Row) -> rusqlite::Result<Session> {
    let state: String = row.get(1)?;
    let outcome: Option<String> = row.get(2)?;
    let ms: Option<i64> = row.get(3)?;
    let result = outcome.zip(ms).map(|(outcome, ms)| {
        let outcome = match outcome.as_str() {
            "finished" => Outcome::Finished,
            _ => Outcome::Forfeited,
        };
        (YourResult { outcome, ms }, state == "complete")
    });
    Ok(Session::restore(row.get(0)?, result))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_with_races() -> Store {
        let store = Store::open_in_memory().unwrap();
        let race = RaceRecord {
            detail: "{}".into(),
            log: None,
        };
        store.save_race("ootr/a", &race, 1).unwrap();
        store.save_race("ootr/b", &race, 1).unwrap();
        assert_eq!(store.race("ootr/a").unwrap(), Some(race));
        assert_eq!(store.race("ootr/c").unwrap(), None);
        store
    }

    #[test]
    fn stars_can_be_set_and_removed() {
        let store = Store::open_in_memory().unwrap();
        store.star_category("ootr", true).unwrap();
        store.star_category("ootr", true).unwrap();
        store.star_category("sm64", false).unwrap();
        assert_eq!(
            store.starred_categories().unwrap(),
            HashSet::from(["ootr".to_owned()])
        );
        store.star_category("ootr", false).unwrap();
        assert!(store.starred_categories().unwrap().is_empty());
    }

    #[test]
    fn sessions_survive_every_phase() {
        let store = store_with_races();
        let mut session = Session::start(100, 10);
        store.insert_session("ootr/a", &session).unwrap();
        let saved = || store.session("ootr/a").unwrap().unwrap();
        assert_eq!(saved(), session);
        assert_eq!(store.active_race().unwrap().as_deref(), Some("ootr/a"));

        session.end(Outcome::Forfeited, 500).unwrap();
        store.update_session("ootr/a", &session).unwrap();
        assert_eq!(saved(), session);
        assert!(store.completed_races().unwrap().is_empty());

        assert!(session.settle(50_000));
        store.update_session("ootr/a", &session).unwrap();
        assert_eq!(saved(), session);
        assert_eq!(store.active_race().unwrap(), None);
        assert!(store.completed_races().unwrap().contains("ootr/a"));
    }

    #[test]
    fn only_one_session_is_active() {
        let store = store_with_races();
        let session = Session::start(0, 0);
        store.insert_session("ootr/a", &session).unwrap();
        assert!(store.insert_session("ootr/b", &session).is_err());
        store.delete_session("ootr/a").unwrap();
        store.insert_session("ootr/b", &session).unwrap();
    }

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
