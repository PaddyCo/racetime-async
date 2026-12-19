use std::{collections::HashMap, path::PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, de::DeserializeOwned};
use tokio::sync::Mutex;

use crate::{
    Error, Request, Response, Result, Service, Transport, VodLink,
    tokens::{TokenFile, Tokens},
    video::Video,
};

/// Twitch's limit for looking up channels in one request.
pub const MAX_LOGINS: usize = 100;
/// Pages of 100 broadcasts to look through for one channel.
const MAX_PAGES: usize = 10;

/// What the user needs to sign in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Login {
    pub code: String,
    /// Where to enter the code.
    pub url: String,
    /// How often to call [`Client::poll_login`].
    pub interval_ms: u32,
}

pub struct Client {
    transport: Box<dyn Transport>,
    client_id: String,
    file: TokenFile,
    /// Held while refreshing, because a refresh token works only once.
    tokens: Mutex<Option<Tokens>>,
    device_code: Mutex<Option<String>>,
}

impl Client {
    /// `token_file` is where the sign-in is kept between starts.
    pub fn new(transport: impl Transport + 'static, client_id: &str, token_file: PathBuf) -> Self {
        let file = TokenFile(token_file);
        Self {
            transport: Box::new(transport),
            client_id: client_id.to_owned(),
            tokens: Mutex::new(file.load()),
            device_code: Mutex::default(),
            file,
        }
    }

    /// Whether this build can talk to Twitch at all.
    pub fn is_available(&self) -> bool {
        !self.client_id.is_empty()
    }

    pub async fn is_connected(&self) -> bool {
        self.tokens.lock().await.is_some()
    }

    /// Begin signing in. No permissions are requested: everything we read is
    /// public.
    pub async fn start_login(&self) -> Result<Login> {
        #[derive(Deserialize)]
        struct Device {
            device_code: String,
            user_code: String,
            verification_uri: String,
            interval: u32,
        }
        let response = self
            .sign_in("device", vec![("scopes", String::new())])
            .await?;
        let device: Device = parse(expect_ok(response)?)?;
        *self.device_code.lock().await = Some(device.device_code);
        Ok(Login {
            code: device.user_code,
            url: device.verification_uri,
            interval_ms: device.interval.clamp(1, 60) * 1000,
        })
    }

    /// Whether the user has confirmed the code by now.
    pub async fn poll_login(&self) -> Result<bool> {
        let mut pending = self.device_code.lock().await;
        let device_code = pending.clone().ok_or(Error::LoginFailed)?;
        let params = vec![
            ("scopes", String::new()),
            ("device_code", device_code),
            (
                "grant_type",
                "urn:ietf:params:oauth:grant-type:device_code".to_owned(),
            ),
        ];
        let response = match self.sign_in("token", params).await {
            Ok(response) => response,
            // The next try may work. The code's own expiry ends this.
            Err(Error::Network) => return Ok(false),
            Err(error) => return Err(error),
        };
        match response.status {
            200 => {
                *pending = None;
                let tokens = parse(response)?;
                self.file.save(&tokens)?;
                *self.tokens.lock().await = Some(tokens);
                Ok(true)
            }
            400 if response.body.contains("authorization_pending") => Ok(false),
            429 | 500.. => Ok(false),
            _ => {
                *pending = None;
                Err(Error::LoginFailed)
            }
        }
    }

    /// Forget the sign-in.
    pub async fn disconnect(&self) -> Result<()> {
        let mut tokens = self.tokens.lock().await;
        self.file.delete()?;
        *tokens = None;
        Ok(())
    }

    /// Twitch's IDs of up to [`MAX_LOGINS`] channels, by login name. Channels
    /// that do not exist are left out.
    pub async fn user_ids(&self, logins: &[String]) -> Result<HashMap<String, String>> {
        #[derive(Deserialize)]
        struct User {
            id: String,
            login: String,
        }
        if logins.is_empty() {
            return Ok(HashMap::new());
        }
        let params = logins.iter().map(|login| ("login", login.clone()));
        let users: Page<User> = self.get("users", params.collect()).await?;
        Ok(users.data.into_iter().map(|u| (u.login, u.id)).collect())
    }

    /// The past broadcast of a channel that shows `moment`.
    pub async fn vod_at(&self, user_id: &str, moment: DateTime<Utc>) -> Result<Option<VodLink>> {
        let mut after = None;
        for _ in 0..MAX_PAGES {
            let mut params = vec![
                ("user_id", user_id.to_owned()),
                ("type", "archive".to_owned()),
                ("first", "100".to_owned()),
            ];
            params.extend(after.map(|cursor| ("after", cursor)));
            let page: Page<Video> = self.get("videos", params).await?;
            if let Some(link) = page.data.iter().find_map(|video| video.link_to(moment)) {
                return Ok(Some(link));
            }
            // Newest first, so everything after this is older still.
            let passed = page.data.last().is_none_or(|v| v.created_at <= moment);
            after = page.pagination.cursor;
            if passed || after.is_none() {
                break;
            }
        }
        Ok(None)
    }

    async fn get<T: DeserializeOwned>(
        &self,
        path: &'static str,
        params: Vec<(&'static str, String)>,
    ) -> Result<T> {
        let mut token = self.access_token(None).await?;
        let mut retried = false;
        loop {
            let response = self
                .send(Request {
                    service: Service::Api,
                    path,
                    params: params.clone(),
                    credentials: Some((self.client_id.clone(), token.clone())),
                })
                .await?;
            match response.status {
                // Access tokens last a few hours.
                401 if !retried => token = self.access_token(Some(&token)).await?,
                // Twitch's documentation asks for one retry.
                503 if !retried => {}
                401 => return Err(Error::NotConnected),
                _ => return parse(expect_ok(response)?),
            }
            retried = true;
        }
    }

    /// The current access token, replaced first if it is the `rejected` one.
    async fn access_token(&self, rejected: Option<&str>) -> Result<String> {
        let mut tokens = self.tokens.lock().await;
        let current = tokens.as_ref().ok_or(Error::NotConnected)?;
        if rejected != Some(&current.access_token) {
            return Ok(current.access_token.clone());
        }
        let params = vec![
            ("grant_type", "refresh_token".to_owned()),
            ("refresh_token", current.refresh_token.clone()),
        ];
        let response = self.sign_in("token", params).await?;
        if matches!(response.status, 400 | 401) {
            self.file.delete()?;
            *tokens = None;
            return Err(Error::NotConnected);
        }
        let new: Tokens = parse(expect_ok(response)?)?;
        let access_token = new.access_token.clone();
        let saved = self.file.save(&new);
        *tokens = Some(new);
        saved.map(|()| access_token)
    }

    async fn sign_in(
        &self,
        path: &'static str,
        mut params: Vec<(&'static str, String)>,
    ) -> Result<Response> {
        params.push(("client_id", self.client_id.clone()));
        self.send(Request {
            service: Service::Id,
            path,
            params,
            credentials: None,
        })
        .await
    }

    async fn send(&self, request: Request) -> Result<Response> {
        let response = self.transport.send(request).await;
        response.map_err(|_| Error::Network)
    }
}

#[derive(Deserialize)]
struct Page<T> {
    data: Vec<T>,
    #[serde(default)]
    pagination: Pagination,
}

#[derive(Default, Deserialize)]
struct Pagination {
    cursor: Option<String>,
}

fn expect_ok(response: Response) -> Result<Response> {
    match response.status {
        200 => Ok(response),
        429 => Err(Error::RateLimited),
        status => Err(Error::Status(status)),
    }
}

fn parse<T: DeserializeOwned>(response: Response) -> Result<T> {
    serde_json::from_str(&response.body).map_err(|_| Error::Malformed)
}

#[cfg(test)]
mod tests {
    use std::{
        collections::VecDeque,
        sync::{Arc, Mutex as StdMutex},
    };

    use async_trait::async_trait;
    use tempfile::TempDir;

    use super::*;
    use crate::TransportError;

    const TOKENS: &str = r#"{"access_token":"a1","refresh_token":"r1","expires_in":14000}"#;

    /// Gives prepared answers in order and remembers the requests.
    #[derive(Clone, Default)]
    struct Script {
        answers: Arc<StdMutex<VecDeque<(u16, String)>>>,
        requests: Arc<StdMutex<Vec<Request>>>,
    }

    #[async_trait]
    impl Transport for Script {
        async fn send(&self, request: Request) -> std::result::Result<Response, TransportError> {
            self.requests.lock().unwrap().push(request);
            let answer = self.answers.lock().unwrap().pop_front();
            let (status, body) = answer.ok_or(TransportError)?;
            Ok(Response { status, body })
        }
    }

    impl Script {
        fn answer(&self, status: u16, body: &str) {
            let mut answers = self.answers.lock().unwrap();
            answers.push_back((status, body.to_owned()));
        }

        fn param(&self, request: usize, name: &str) -> Option<String> {
            let requests = self.requests.lock().unwrap();
            let mut params = requests[request].params.iter();
            params.find(|p| p.0 == name).map(|p| p.1.clone())
        }

        fn count(&self) -> usize {
            self.requests.lock().unwrap().len()
        }
    }

    struct Setup {
        script: Script,
        client: Client,
        dir: TempDir,
    }

    impl Setup {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let script = Script::default();
            let client = Client::new(script.clone(), "me", dir.path().join("twitch.json"));
            Self {
                script,
                client,
                dir,
            }
        }

        fn connected() -> Self {
            let mut setup = Self::new();
            std::fs::write(setup.dir.path().join("twitch.json"), TOKENS).unwrap();
            setup.client = setup.restarted();
            setup
        }

        fn restarted(&self) -> Client {
            Client::new(
                self.script.clone(),
                "me",
                self.dir.path().join("twitch.json"),
            )
        }
    }

    fn moment() -> DateTime<Utc> {
        "2026-12-19T12:00:00Z".parse().unwrap()
    }

    fn video(id: u32, created_at: &str, cursor: &str) -> String {
        format!(
            r#"{{"data":[{{"id":"{id}","created_at":"{created_at}","duration":"3h0m0s"}}],"pagination":{cursor}}}"#
        )
    }

    #[tokio::test]
    async fn signing_in_waits_for_the_user_and_survives_a_restart() {
        let setup = Setup::new();
        let Setup { script, client, .. } = &setup;
        assert_eq!(client.poll_login().await, Err(Error::LoginFailed));
        script.answer(
            200,
            r#"{"device_code":"d","user_code":"ABCD","verification_uri":"https://www.twitch.tv/activate","interval":5,"expires_in":1800}"#,
        );
        let login = client.start_login().await.unwrap();
        assert_eq!((&*login.code, login.interval_ms), ("ABCD", 5000));
        script.answer(400, r#"{"status":400,"message":"authorization_pending"}"#);
        assert_eq!(client.poll_login().await, Ok(false));
        // Twitch having trouble does not end the login.
        script.answer(503, "");
        assert_eq!(client.poll_login().await, Ok(false));
        assert!(!client.is_connected().await);
        script.answer(200, TOKENS);
        assert_eq!(client.poll_login().await, Ok(true));
        assert_eq!(script.param(1, "device_code").as_deref(), Some("d"));

        assert!(setup.restarted().is_connected().await);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let file = setup.dir.path().join("twitch.json");
            let mode = std::fs::metadata(file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        client.disconnect().await.unwrap();
        assert!(!client.is_connected().await);
        assert!(!setup.restarted().is_connected().await);
    }

    #[tokio::test]
    async fn a_declined_code_ends_the_login() {
        let Setup { script, client, .. } = Setup::new();
        script.answer(
            200,
            r#"{"device_code":"d","user_code":"A","verification_uri":"https://x","interval":5}"#,
        );
        client.start_login().await.unwrap();
        script.answer(400, r#"{"status":400,"message":"invalid device code"}"#);
        assert_eq!(client.poll_login().await, Err(Error::LoginFailed));
    }

    #[tokio::test]
    async fn an_expired_token_is_replaced_once() {
        let setup = Setup::connected();
        let Setup { script, client, .. } = &setup;
        script.answer(401, "");
        script.answer(200, r#"{"access_token":"a2","refresh_token":"r2"}"#);
        script.answer(200, r#"{"data":[{"id":"7","login":"ada"}]}"#);
        let ids = client.user_ids(&["ada".into(), "gone".into()]).await;
        assert_eq!(ids.unwrap(), HashMap::from([("ada".into(), "7".into())]));
        assert_eq!(script.param(1, "refresh_token").as_deref(), Some("r1"));

        // The new refresh token was saved.
        script.answer(401, "");
        script.answer(401, "");
        let result = setup.restarted().user_ids(&["ada".into()]).await;
        assert_eq!(result, Err(Error::NotConnected));
        assert_eq!(script.param(4, "refresh_token").as_deref(), Some("r2"));
        assert!(!setup.restarted().is_connected().await);
    }

    #[tokio::test]
    async fn a_failed_refresh_keeps_the_sign_in_unless_twitch_refuses_it() {
        let Setup { script, client, .. } = &Setup::connected();
        script.answer(401, "");
        assert_eq!(client.user_ids(&["ada".into()]).await, Err(Error::Network));
        assert!(client.is_connected().await);
    }

    #[tokio::test]
    async fn looks_back_until_the_race_is_covered() {
        let Setup { script, client, .. } = &Setup::connected();
        script.answer(
            200,
            &video(2, "2026-12-20T12:00:00Z", r#"{"cursor":"next"}"#),
        );
        script.answer(
            200,
            &video(1, "2026-12-19T11:30:00Z", r#"{"cursor":"more"}"#),
        );
        let vod = client.vod_at("7", moment()).await.unwrap().unwrap();
        assert_eq!(vod.url, "https://www.twitch.tv/videos/1?t=0h30m0s");
        assert_eq!(script.param(1, "after").as_deref(), Some("next"));

        // Too short to cover the race, and older ones cannot either.
        script.answer(
            200,
            &video(1, "2026-12-19T01:00:00Z", r#"{"cursor":"more"}"#),
        );
        assert_eq!(client.vod_at("7", moment()).await, Ok(None));
        script.answer(200, r#"{"data":[],"pagination":{}}"#);
        assert_eq!(client.vod_at("7", moment()).await, Ok(None));
        assert_eq!(script.count(), 4);
    }

    #[tokio::test]
    async fn failures_are_told_apart() {
        let Setup { script, client, .. } = &Setup::connected();
        script.answer(503, "");
        script.answer(200, "{}");
        assert_eq!(client.vod_at("7", moment()).await, Err(Error::Malformed));
        script.answer(429, "");
        assert_eq!(client.vod_at("7", moment()).await, Err(Error::RateLimited));
        script.answer(500, "");
        assert_eq!(client.vod_at("7", moment()).await, Err(Error::Status(500)));
    }
}
