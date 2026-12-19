//! Everything behind the commands, independent of Tauri.

use std::sync::{Mutex, MutexGuard};

use racetime_async_store::Store;
use racetime_client::{Client, Endpoint};

use crate::error::Result;

pub struct Service {
    pub(crate) client: Client,
    store: Mutex<Store>,
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
}

impl Service {
    /// `clock` returns milliseconds since the Unix epoch.
    pub fn new(
        client: Client,
        store: Store,
        clock: impl Fn() -> i64 + Send + Sync + 'static,
    ) -> Self {
        Self {
            client,
            store: Mutex::new(store),
            clock: Box::new(clock),
        }
    }

    pub(crate) fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Never hold the guard across an await.
    pub(crate) fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap()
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
