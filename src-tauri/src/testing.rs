//! A [`Service`] with a fake racetime.gg, an in-memory database and a clock
//! that only moves when told to.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicI64, Ordering},
    },
};

use async_trait::async_trait;
use racetime_async_store::Store;
use racetime_client::{Client, Response, Transport, TransportError};

use crate::service::Service;

pub struct Harness {
    pub service: Service,
    site: FakeSite,
    clock: Arc<AtomicI64>,
}

#[derive(Clone, Default)]
struct FakeSite {
    pages: Arc<Mutex<HashMap<String, String>>>,
    requests: Arc<Mutex<Vec<String>>>,
}

#[async_trait]
impl Transport for FakeSite {
    async fn get(&self, path: &str) -> Result<Response, TransportError> {
        self.requests.lock().unwrap().push(path.to_owned());
        let body = self.pages.lock().unwrap().get(path).cloned();
        Ok(Response {
            status: if body.is_some() { 200 } else { 404 },
            body: body.unwrap_or_default(),
            ..Default::default()
        })
    }
}

impl Harness {
    pub fn new() -> Self {
        Self::with_store(Store::open_in_memory().unwrap())
    }

    pub fn with_store(store: Store) -> Self {
        let site = FakeSite::default();
        let clock = Arc::new(AtomicI64::new(1_800_000_000_000));
        let service = Service::new(Client::with_transport(site.clone()), store, {
            let clock = clock.clone();
            move || clock.load(Ordering::Relaxed)
        });
        Self {
            service,
            site,
            clock,
        }
    }

    pub fn serve(&self, path: &str, body: &str) {
        let mut pages = self.site.pages.lock().unwrap();
        pages.insert(path.to_owned(), body.to_owned());
    }

    pub fn stop_serving(&self, path: &str) {
        self.site.pages.lock().unwrap().remove(path);
    }

    pub fn requests(&self) -> Vec<String> {
        self.site.requests.lock().unwrap().clone()
    }

    pub fn store_is_empty(&self, race: &str) -> bool {
        self.service.store().race(race).unwrap().is_none()
    }

    pub fn advance(&self, ms: i64) {
        self.clock.fetch_add(ms, Ordering::Relaxed);
    }
}
