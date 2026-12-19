use std::time::Duration;

use async_trait::async_trait;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Service {
    /// Signing in. Requests are form posts.
    Id,
    /// Data. Requests are GETs with a query.
    Api,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub service: Service,
    pub path: &'static str,
    pub params: Vec<(&'static str, String)>,
    /// Client ID and access token.
    pub credentials: Option<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub body: String,
}

/// The request never produced a response.
#[derive(Debug, Clone, Copy)]
pub struct TransportError;

#[async_trait]
pub trait Transport: Send + Sync {
    async fn send(&self, request: Request) -> Result<Response, TransportError>;
}

pub struct HttpTransport {
    http: reqwest::Client,
    id_url: String,
    api_url: String,
}

impl HttpTransport {
    pub fn new() -> Self {
        Self::with_urls("https://id.twitch.tv/oauth2", "https://api.twitch.tv/helix")
    }

    pub fn with_urls(id_url: &str, api_url: &str) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("the HTTP client configuration is valid");
        Self {
            http,
            id_url: id_url.to_owned(),
            api_url: api_url.to_owned(),
        }
    }
}

impl Default for HttpTransport {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Transport for HttpTransport {
    async fn send(&self, request: Request) -> Result<Response, TransportError> {
        let mut builder = match request.service {
            Service::Id => self
                .http
                .post(format!("{}/{}", self.id_url, request.path))
                .form(&request.params),
            Service::Api => self
                .http
                .get(format!("{}/{}", self.api_url, request.path))
                .query(&request.params),
        };
        if let Some((client_id, token)) = request.credentials {
            builder = builder.header("Client-Id", client_id).bearer_auth(token);
        }
        let response = builder.send().await.map_err(|_| TransportError)?;
        Ok(Response {
            status: response.status().as_u16(),
            body: response.text().await.map_err(|_| TransportError)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_string, header, method, path, query_param},
    };

    use super::*;

    #[tokio::test]
    async fn sends_forms_and_authorized_queries() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/oauth2/token"))
            .and(body_string("client_id=me&scopes="))
            .respond_with(ResponseTemplate::new(400).set_body_string("no"))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/helix/users"))
            .and(query_param("login", "ada"))
            .and(header("client-id", "me"))
            .and(header("authorization", "Bearer secret"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;

        let transport = HttpTransport::with_urls(
            &format!("{}/oauth2", server.uri()),
            &format!("{}/helix", server.uri()),
        );
        let form = Request {
            service: Service::Id,
            path: "token",
            params: vec![("client_id", "me".into()), ("scopes", String::new())],
            credentials: None,
        };
        let response = transport.send(form).await.unwrap();
        assert_eq!((response.status, &*response.body), (400, "no"));
        let query = Request {
            service: Service::Api,
            path: "users",
            params: vec![("login", "ada".into())],
            credentials: Some(("me".into(), "secret".into())),
        };
        assert_eq!(transport.send(query).await.unwrap().status, 200);
    }
}
