use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::USER_AGENT;

#[derive(Debug, Clone, Default)]
pub struct Response {
    pub status: u16,
    /// Cloudflare answered with a challenge instead of the site.
    pub challenged: bool,
    pub retry_after: Option<Duration>,
    pub body: String,
}

/// The request never produced a response.
#[derive(Debug, Clone, Copy)]
pub struct TransportError;

/// Sends one request. Pacing and retries belong to [`crate::Client`].
#[async_trait]
pub trait Transport: Send + Sync {
    async fn get(&self, path: &str) -> Result<Response, TransportError>;
}

pub struct HttpTransport {
    http: reqwest::Client,
    base_url: String,
}

impl HttpTransport {
    pub fn new(base_url: &str) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            // A redirect would be a request the pacing does not see.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("the HTTP client configuration is valid");
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
        }
    }
}

#[async_trait]
impl Transport for HttpTransport {
    async fn get(&self, path: &str) -> Result<Response, TransportError> {
        let response = self
            .http
            .get(format!("{}{path}", self.base_url))
            .send()
            .await
            .map_err(|_| TransportError)?;
        let header = |name: &str| response.headers().get(name)?.to_str().ok();
        let challenged = header("cf-mitigated") == Some("challenge");
        let retry_after = header("retry-after").and_then(|v| parse_retry_after(v, Utc::now()));
        Ok(Response {
            status: response.status().as_u16(),
            challenged,
            retry_after,
            body: response.text().await.map_err(|_| TransportError)?,
        })
    }
}

/// `Retry-After` is either a number of seconds or an HTTP date.
fn parse_retry_after(value: &str, now: DateTime<Utc>) -> Option<Duration> {
    if let Ok(seconds) = value.trim().parse() {
        return Some(Duration::from_secs(seconds));
    }
    let date = DateTime::parse_from_rfc2822(value.trim()).ok()?;
    Some((date.to_utc() - now).to_std().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path, query_param},
    };

    use super::*;

    #[tokio::test]
    async fn sends_user_agent_and_reads_response() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/ootr/races/data"))
            .and(query_param("page", "2"))
            .and(header("user-agent", USER_AGENT))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("retry-after", "7")
                    .set_body_string("slow down"),
            )
            .expect(1)
            .mount(&server)
            .await;

        let response = HttpTransport::new(&server.uri())
            .get("/ootr/races/data?page=2")
            .await
            .unwrap();

        assert_eq!(response.status, 429);
        assert_eq!(response.retry_after, Some(Duration::from_secs(7)));
        assert!(!response.challenged);
        assert_eq!(response.body, "slow down");
    }

    #[tokio::test]
    async fn recognises_challenges_and_does_not_follow_redirects() {
        let server = MockServer::start().await;
        Mock::given(path("/challenge"))
            .respond_with(ResponseTemplate::new(503).insert_header("cf-mitigated", "challenge"))
            .mount(&server)
            .await;
        Mock::given(path("/redirect"))
            .respond_with(ResponseTemplate::new(302).insert_header("location", "/elsewhere"))
            .mount(&server)
            .await;
        Mock::given(path("/elsewhere"))
            .respond_with(ResponseTemplate::new(200))
            .expect(0)
            .mount(&server)
            .await;

        let transport = HttpTransport::new(&server.uri());
        assert!(transport.get("/challenge").await.unwrap().challenged);
        assert_eq!(transport.get("/redirect").await.unwrap().status, 302);
    }

    #[test]
    fn retry_after_accepts_http_dates() {
        let now = "2026-12-19T14:00:00Z".parse().unwrap();
        let parse = |value| parse_retry_after(value, now);
        assert_eq!(
            parse("Sat, 19 Dec 2026 14:00:30 GMT"),
            Some(Duration::from_secs(30))
        );
        assert_eq!(parse("Sat, 19 Dec 2026 13:00:00 GMT"), Some(Duration::ZERO));
        assert_eq!(parse("soon"), None);
    }
}
