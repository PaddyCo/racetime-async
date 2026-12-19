use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use futures_util::{
    FutureExt,
    future::{BoxFuture, Shared, WeakShared},
};
use tokio::time::{Instant, sleep, sleep_until};

use crate::{Endpoint, Error, HttpTransport, Response, Result, Transport};

/// Minimum time between the start of two requests.
pub const MIN_INTERVAL: Duration = Duration::from_secs(1);
/// Total tries for one request, including the first.
pub const MAX_ATTEMPTS: u32 = 3;
/// Longest wait we sit through silently; beyond this the caller gets an error.
const MAX_WAIT: Duration = Duration::from_secs(30);

type Pending = BoxFuture<'static, Result<Arc<str>>>;

/// Sends requests one at a time, paced, and merges identical ones.
#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
    in_flight: Arc<Mutex<HashMap<String, WeakShared<Pending>>>>,
}

struct Inner {
    transport: Box<dyn Transport>,
    /// Held for a whole request, retries included: when racetime.gg wants us
    /// to wait, every request waits.
    pace: tokio::sync::Mutex<Pace>,
    blocked: AtomicBool,
}

#[derive(Default)]
struct Pace {
    last_start: Option<Instant>,
    not_before: Option<Instant>,
}

impl Client {
    pub fn new() -> Self {
        Self::with_transport(HttpTransport::new("https://racetime.gg"))
    }

    pub fn with_transport(transport: impl Transport + 'static) -> Self {
        Self {
            inner: Arc::new(Inner {
                transport: Box::new(transport),
                pace: Default::default(),
                blocked: AtomicBool::new(false),
            }),
            in_flight: Default::default(),
        }
    }

    /// Fetch an endpoint's raw body.
    pub async fn fetch(&self, endpoint: &Endpoint) -> Result<Arc<str>> {
        let path = endpoint.path()?;
        self.join_or_start(path).await
    }

    /// Allow requests again after [`Error::Blocked`]. Only call this when the
    /// user asks for it.
    pub fn resume(&self) {
        self.inner.blocked.store(false, Ordering::Relaxed);
    }

    fn join_or_start(&self, path: String) -> Shared<Pending> {
        let mut in_flight = self.in_flight.lock().unwrap();
        // Entries die with their last waiter, so drop the leftovers here.
        in_flight.retain(|_, request| request.upgrade().is_some_and(|r| r.peek().is_none()));
        if let Some(request) = in_flight.get(&path).and_then(WeakShared::upgrade) {
            return request;
        }
        let inner = self.inner.clone();
        let key = path.clone();
        let request = async move { inner.send(&path).await }.boxed().shared();
        if let Some(weak) = request.downgrade() {
            in_flight.insert(key, weak);
        }
        request
    }
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

enum Outcome {
    Done(Result<Arc<str>>),
    Retry {
        error: Error,
        retry_after: Option<Duration>,
    },
}

impl Inner {
    async fn send(&self, path: &str) -> Result<Arc<str>> {
        let mut pace = self.pace.lock().await;
        let mut attempt = 1;
        loop {
            if self.blocked.load(Ordering::Relaxed) {
                return Err(Error::Blocked);
            }
            if let Some(retry_after) = pace
                .not_before
                .and_then(|at| at.checked_duration_since(Instant::now()))
                .filter(|wait| !wait.is_zero())
            {
                return Err(Error::RateLimited { retry_after });
            }
            if let Some(last) = pace.last_start {
                sleep_until(last + MIN_INTERVAL).await;
            }
            pace.last_start = Some(Instant::now());

            let outcome = match self.transport.get(path).await {
                Ok(response) => self.classify(response),
                Err(_) => Outcome::Retry {
                    error: Error::Network,
                    retry_after: None,
                },
            };
            let (error, retry_after) = match outcome {
                Outcome::Done(result) => return result,
                Outcome::Retry { error, retry_after } => (error, retry_after),
            };

            let wait = retry_after.unwrap_or_else(|| backoff(attempt));
            if attempt == MAX_ATTEMPTS || wait > MAX_WAIT {
                if matches!(error, Error::RateLimited { .. }) {
                    pace.not_before = Instant::now().checked_add(wait);
                    return Err(Error::RateLimited { retry_after: wait });
                }
                return Err(error);
            }
            sleep(wait).await;
            attempt += 1;
        }
    }

    fn classify(&self, response: Response) -> Outcome {
        if response.challenged || response.status == 403 {
            self.blocked.store(true, Ordering::Relaxed);
            return Outcome::Done(Err(Error::Blocked));
        }
        match response.status {
            200 => Outcome::Done(Ok(response.body.into())),
            404 => Outcome::Done(Err(Error::NotFound)),
            429 | 503 => Outcome::Retry {
                error: Error::RateLimited {
                    retry_after: Duration::ZERO,
                },
                retry_after: response.retry_after,
            },
            status @ 500.. => Outcome::Retry {
                error: Error::Status(status),
                retry_after: None,
            },
            status => Outcome::Done(Err(Error::Status(status))),
        }
    }
}

/// 2, 4, 8... seconds plus up to a second of jitter.
fn backoff(attempt: u32) -> Duration {
    Duration::from_secs(1 << attempt) + Duration::from_millis(fastrand::u64(0..1000))
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use futures_util::future::join_all;

    use super::*;
    use crate::TransportError;

    type Script = Vec<std::result::Result<Response, TransportError>>;

    /// Plays back scripted responses, then answers 200 with the path as body.
    #[derive(Clone, Default)]
    struct Fake {
        script: Arc<Mutex<Script>>,
        starts: Arc<Mutex<Vec<Instant>>>,
        active: Arc<Mutex<u32>>,
    }

    impl Fake {
        fn new(mut script: Script) -> Self {
            script.reverse();
            Self {
                script: Arc::new(Mutex::new(script)),
                ..Default::default()
            }
        }

        fn client(&self) -> Client {
            Client::with_transport(self.clone())
        }

        fn gaps(&self) -> Vec<Duration> {
            let starts = self.starts.lock().unwrap();
            starts.windows(2).map(|pair| pair[1] - pair[0]).collect()
        }

        fn count(&self) -> usize {
            self.starts.lock().unwrap().len()
        }
    }

    #[async_trait]
    impl Transport for Fake {
        async fn get(&self, path: &str) -> std::result::Result<Response, TransportError> {
            self.starts.lock().unwrap().push(Instant::now());
            *self.active.lock().unwrap() += 1;
            assert_eq!(*self.active.lock().unwrap(), 1, "requests overlap");
            sleep(Duration::from_millis(100)).await;
            *self.active.lock().unwrap() -= 1;
            self.script.lock().unwrap().pop().unwrap_or(Ok(Response {
                status: 200,
                body: path.to_owned(),
                ..Default::default()
            }))
        }
    }

    fn status(status: u16) -> std::result::Result<Response, TransportError> {
        Ok(Response {
            status,
            ..Default::default()
        })
    }

    fn retry_after(status: u16, seconds: u64) -> std::result::Result<Response, TransportError> {
        Ok(Response {
            status,
            retry_after: Some(Duration::from_secs(seconds)),
            ..Default::default()
        })
    }

    fn category(slug: &str) -> Endpoint {
        Endpoint::Category(slug.into())
    }

    #[tokio::test(start_paused = true)]
    async fn spaces_concurrent_requests() {
        let fake = Fake::default();
        let client = fake.client();
        let endpoints: Vec<_> = ["a", "b", "c", "d"].map(category).into();
        let bodies = join_all(endpoints.iter().map(|e| client.fetch(e))).await;

        assert_eq!(&*bodies[3].clone().unwrap(), "/d/data");
        assert_eq!(fake.gaps(), vec![MIN_INTERVAL; 3]);
    }

    #[tokio::test(start_paused = true)]
    async fn merges_identical_requests_only_while_in_flight() {
        let fake = Fake::default();
        let client = fake.client();
        let endpoint = category("a");
        let results = join_all((0..5).map(|_| client.fetch(&endpoint))).await;
        assert!(results.iter().all(Result::is_ok));
        assert_eq!(fake.count(), 1);

        client.fetch(&endpoint).await.unwrap();
        assert_eq!(fake.count(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn an_abandoned_request_does_not_break_the_next() {
        let fake = Fake::default();
        let client = fake.client();
        let endpoint = category("a");
        let abandoned =
            tokio::time::timeout(Duration::from_millis(10), client.fetch(&endpoint)).await;
        assert!(abandoned.is_err());
        *fake.active.lock().unwrap() = 0;

        client.fetch(&endpoint).await.unwrap();
        assert_eq!(fake.gaps(), [MIN_INTERVAL]);
    }

    #[tokio::test(start_paused = true)]
    async fn backs_off_then_gives_up() {
        let fake = Fake::new(vec![status(500), Err(TransportError), status(502)]);
        let client = fake.client();
        assert_eq!(client.fetch(&category("a")).await, Err(Error::Status(502)));

        let gaps = fake.gaps();
        assert_eq!(gaps.len(), MAX_ATTEMPTS as usize - 1);
        assert!(gaps[0] >= Duration::from_secs(2) && gaps[1] >= Duration::from_secs(4));
    }

    #[tokio::test(start_paused = true)]
    async fn honours_retry_after() {
        let fake = Fake::new(vec![retry_after(429, 12)]);
        assert!(fake.client().fetch(&category("a")).await.is_ok());
        assert_eq!(fake.gaps(), [Duration::from_millis(12_100)]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_long_retry_after_fails_fast_and_holds_everything() {
        let fake = Fake::new(vec![retry_after(503, 300)]);
        let client = fake.client();
        let limited = client.fetch(&category("a")).await;
        assert_eq!(
            limited,
            Err(Error::RateLimited {
                retry_after: Duration::from_secs(300)
            })
        );
        assert!(client.fetch(&category("b")).await.is_err());
        assert_eq!(fake.count(), 1);

        sleep(Duration::from_secs(301)).await;
        assert!(client.fetch(&category("b")).await.is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn stops_when_blocked_until_resumed() {
        let challenge = Ok(Response {
            status: 503,
            challenged: true,
            ..Default::default()
        });
        for response in [status(403), challenge] {
            let fake = Fake::new(vec![response]);
            let client = fake.client();
            let (a, b) = (category("a"), category("b"));
            let (first, queued) = tokio::join!(client.fetch(&a), client.fetch(&b));
            assert_eq!(first, Err(Error::Blocked));
            assert_eq!(queued, Err(Error::Blocked));
            assert_eq!(fake.count(), 1);

            client.resume();
            assert!(client.fetch(&b).await.is_ok());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn does_not_retry_missing_pages() {
        let fake = Fake::new(vec![status(404)]);
        assert_eq!(
            fake.client().fetch(&category("a")).await,
            Err(Error::NotFound)
        );
        assert_eq!(fake.count(), 1);
    }
}
