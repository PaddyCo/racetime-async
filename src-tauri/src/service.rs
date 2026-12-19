//! Everything behind the commands, independent of Tauri.

use std::sync::{Arc, Mutex, MutexGuard};

use racetime_async_store::Store;
use racetime_client::{Client, Endpoint};

use crate::{error::Result, room::LoadedRace};

pub struct Service {
    pub(crate) client: Client,
    pub(crate) twitch: twitch_client::Client,
    store: Mutex<Store>,
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
    /// The last race used, so it is not parsed again on every tick.
    recent_race: Mutex<Option<Arc<LoadedRace>>>,
}

impl Service {
    /// `clock` returns milliseconds since the Unix epoch.
    pub fn new(
        client: Client,
        twitch: twitch_client::Client,
        store: Store,
        clock: impl Fn() -> i64 + Send + Sync + 'static,
    ) -> Self {
        Self {
            client,
            twitch,
            store: Mutex::new(store),
            clock: Box::new(clock),
            recent_race: Mutex::default(),
        }
    }

    pub(crate) fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Never hold the guard across an await.
    pub(crate) fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap()
    }

    pub(crate) fn recent_race(
        &self,
        wanted: impl FnOnce(&LoadedRace) -> bool,
    ) -> Option<Arc<LoadedRace>> {
        let recent = self.recent_race.lock().unwrap();
        recent.as_ref().filter(|race| wanted(race)).cloned()
    }

    pub(crate) fn keep_loaded(&self, race: LoadedRace) -> Arc<LoadedRace> {
        let race = Arc::new(race);
        *self.recent_race.lock().unwrap() = Some(race.clone());
        race
    }

    /// Fetch through the cache. A stale copy is used if racetime.gg fails.
    pub(crate) async fn fetch(&self, endpoint: &Endpoint, max_age: i64) -> Result<String> {
        let key = endpoint.path()?;
        let cached = self.store().cached_response(&key)?;
        if let Some(cached) = &cached
            && (0..max_age).contains(&(self.now() - cached.fetched_at))
        {
            return Ok(cached.body.clone());
        }
        match (self.client.fetch(endpoint).await, cached) {
            (Ok(body), _) => {
                self.store().cache_response(&key, &body, self.now())?;
                Ok(body.to_string())
            }
            (Err(_), Some(stale)) => Ok(stale.body),
            (Err(error), None) => Err(error.into()),
        }
    }
}
