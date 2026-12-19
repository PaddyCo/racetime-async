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
use tempfile::TempDir;

use crate::service::Service;

/// Answers by path and the parameter that says who is asked about.
#[derive(Clone, Default)]
pub struct FakeTwitch {
    pub answers: Arc<Mutex<HashMap<String, String>>>,
    pub requests: Arc<Mutex<Vec<String>>>,
}

#[async_trait]
impl twitch_client::Transport for FakeTwitch {
    async fn send(
        &self,
        request: twitch_client::Request,
    ) -> Result<twitch_client::Response, twitch_client::TransportError> {
        let about = |p: &&(&str, String)| matches!(p.0, "login" | "user_id");
        let about: Vec<_> = request.params.iter().filter(about).collect();
        let about: Vec<_> = about.into_iter().map(|p| p.1.as_str()).collect();
        let key = format!("{} {}", request.path, about.join(","));
        let body = self.answers.lock().unwrap().get(&key).cloned();
        self.requests.lock().unwrap().push(key);
        Ok(twitch_client::Response {
            status: if body.is_some() { 200 } else { 500 },
            body: body.unwrap_or_default(),
        })
    }
}

pub struct Harness {
    pub service: Service,
    pub twitch: FakeTwitch,
    /// Holds the Twitch sign-in.
    _dir: TempDir,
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
        let twitch = FakeTwitch::default();
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(
            Client::with_transport(site.clone()),
            twitch_client::Client::new(twitch.clone(), "me", dir.path().join("twitch.json")),
            store,
            {
                let clock = clock.clone();
                move || clock.load(Ordering::Relaxed)
            },
        );
        Self {
            service,
            twitch,
            _dir: dir,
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
