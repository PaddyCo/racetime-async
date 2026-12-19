//! Links to the racers' own broadcasts of a race.

use std::collections::HashMap;

use chrono::DateTime;
use futures_util::{StreamExt, TryStreamExt, stream};
use racetime_async_core::Phase;
use serde::Serialize;
use ts_rs::TS;

use crate::{
    error::{CommandError, Result},
    service::Service,
};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// A channel keeps its ID, even when it is renamed.
const CHANNEL_MAX_AGE: i64 = 30 * DAY_MS;
const MISSING_CHANNEL_MAX_AGE: i64 = DAY_MS;
/// Broadcasts are deleted after a while.
const VODS_MAX_AGE: i64 = DAY_MS;
const PARALLEL_REQUESTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TwitchStatus {
    /// This build can use Twitch.
    pub available: bool,
    pub connected: bool,
}

/// The user enters the code at the address to connect.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TwitchLogin {
    pub code: String,
    pub url: String,
    /// How often to ask whether that has happened.
    pub interval_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RacerVod {
    /// Same as the ID in the standings.
    pub racer: usize,
    /// Starts playing at the start of the race.
    pub url: String,
}

impl Service {
    pub async fn twitch_status(&self) -> TwitchStatus {
        TwitchStatus {
            available: self.twitch.is_available(),
            connected: self.twitch.is_connected().await,
        }
    }

    pub async fn connect_twitch(&self) -> Result<TwitchLogin> {
        let login = self.twitch.start_login().await?;
        Ok(TwitchLogin {
            code: login.code,
            url: login.url,
            interval_ms: login.interval_ms,
        })
    }

    /// Only once your race is complete: a broadcast shows how it went.
    pub async fn race_vods(&self, name: &str) -> Result<Vec<RacerVod>> {
        let phase = self.settled_session(name, self.now())?.map(|s| s.phase());
        let Some(Phase::Complete(completed)) = phase else {
            return Err(CommandError::new("finish the race first"));
        };
        let race = self.loaded(name)?;
        let racers: Vec<_> = race.field.twitch_logins(&completed).collect();
        let start = DateTime::from_timestamp_millis(race.started_at)
            .ok_or_else(|| CommandError::new("this race has no valid start time"))?;

        let vods = self.vods_at(name, &racers, start).await?;
        let found = racers.iter().filter_map(|(racer, login)| {
            let url = vods.get(*login)?.clone();
            Some(RacerVod { racer: *racer, url })
        });
        Ok(found.collect())
    }

    /// Addresses by login name.
    async fn vods_at(
        &self,
        race: &str,
        racers: &[(usize, &str)],
        start: DateTime<chrono::Utc>,
    ) -> Result<HashMap<String, String>> {
        let key = format!("twitch:vods:{race}");
        if let Some(body) = self.cached(&key, |_| VODS_MAX_AGE)?
            && let Ok(vods) = serde_json::from_str(&body)
        {
            return Ok(vods);
        }
        let logins: Vec<_> = racers
            .iter()
            .map(|(_, login)| (*login).to_owned())
            .collect();
        let channels = self.channel_ids(&logins).await?;
        let vods: HashMap<_, _> = stream::iter(channels)
            .map(|(login, id)| async move {
                let vod = self.twitch.vod_at(&id, start).await?;
                Ok::<_, CommandError>(vod.map(|vod| (login, vod.url)))
            })
            .buffer_unordered(PARALLEL_REQUESTS)
            .try_filter_map(|vod| async move { Ok(vod) })
            .try_collect()
            .await?;
        let body = serde_json::to_string(&vods).expect("strings can be serialized");
        self.store().cache_response(&key, &body, self.now())?;
        Ok(vods)
    }

    /// Twitch's IDs by login name, without channels that no longer exist.
    async fn channel_ids(&self, logins: &[String]) -> Result<Vec<(String, String)>> {
        let key = |login: &str| format!("twitch:channel:{login}");
        let mut channels = Vec::new();
        let mut unknown = Vec::new();
        for login in logins {
            let cached = self.cached(&key(login), |id| match id {
                "" => MISSING_CHANNEL_MAX_AGE,
                _ => CHANNEL_MAX_AGE,
            })?;
            match cached {
                Some(id) => channels.push((login.clone(), id)),
                None => unknown.push(login.clone()),
            }
        }
        for logins in unknown.chunks(twitch_client::MAX_LOGINS) {
            let mut ids = self.twitch.user_ids(logins).await?;
            for login in logins {
                let id = ids.remove(login).unwrap_or_default();
                self.store().cache_response(&key(login), &id, self.now())?;
                channels.push((login.clone(), id));
            }
        }
        channels.retain(|(_, id)| !id.is_empty());
        Ok(channels)
    }

    fn cached(&self, key: &str, max_age: impl Fn(&str) -> i64) -> Result<Option<String>> {
        let cached = self.store().cached_response(key)?;
        let fresh = cached.filter(|cached| {
            (0..max_age(&cached.body)).contains(&(self.now() - cached.fetched_at))
        });
        Ok(fresh.map(|cached| cached.body))
    }
}

#[cfg(test)]
mod tests {
    use racetime_async_core::UNDO_WINDOW_MS;

    use super::*;
    use crate::{error::ErrorKind, testing::Harness};

    const RACE: &str = "ootr/calm-boo-1234";
    /// The fixture, with channels for the first two racers.
    fn detail() -> String {
        let none = r#""twitch_channel": null"#;
        include_str!("../../fixtures/race.json")
            .replacen(none, r#""twitch_channel": "https://www.twitch.tv/Ada""#, 1)
            .replacen(
                none,
                r#""twitch_channel": "https://www.twitch.tv/brook""#,
                1,
            )
    }

    async fn connect(harness: &Harness) {
        harness.answer("device ", r#"{"device_code":"d","user_code":"ABCD","verification_uri":"https://www.twitch.tv/activate","interval":5}"#);
        harness.answer("token ", r#"{"access_token":"a","refresh_token":"r"}"#);
        assert_eq!(harness.service.connect_twitch().await.unwrap().code, "ABCD");
        assert!(harness.service.twitch.poll_login().await.unwrap());
        harness.twitch.requests.lock().unwrap().clear();
    }

    impl Harness {
        fn answer(&self, request: &str, body: &str) {
            let mut answers = self.twitch.answers.lock().unwrap();
            answers.insert(request.into(), body.into());
        }

        fn twitch_requests(&self) -> usize {
            self.twitch.requests.lock().unwrap().len()
        }
    }

    #[tokio::test(start_paused = true)]
    async fn links_to_the_start_of_the_race_but_only_afterwards() {
        let harness = Harness::new();
        harness.serve(&format!("/{RACE}/data"), &detail());
        let room = harness.service.open_race(RACE).await.unwrap();
        let sent = serde_json::to_string(&room).unwrap();
        assert!(!sent.to_lowercase().contains("twitch"));

        connect(&harness).await;
        assert!(harness.service.race_vods(RACE).await.is_err());
        harness.service.enter_time(RACE, 7_000_000).unwrap();
        assert!(harness.service.race_vods(RACE).await.is_err());
        assert_eq!(harness.twitch_requests(), 0);
        harness.advance(UNDO_WINDOW_MS);

        let state = harness.service.race_state(RACE).unwrap().unwrap();
        let ada = state.standings.iter().find(|s| s.profile.name == "Ada");
        // The race started at 02:04:02. Brook was not live.
        harness.answer(
            "users brook,ada",
            r#"{"data":[{"id":"1","login":"ada"},{"id":"2","login":"brook"}]}"#,
        );
        harness.answer(
            "videos 1",
            r#"{"data":[{"id":"55","created_at":"2026-12-19T01:00:00Z","duration":"5h0m0s"}]}"#,
        );
        // One failure must not be remembered as "no broadcast".
        assert!(harness.service.race_vods(RACE).await.is_err());
        harness.answer("videos 2", r#"{"data":[]}"#);

        let vods = harness.service.race_vods(RACE).await.unwrap();
        let expected = RacerVod {
            racer: ada.unwrap().id,
            url: "https://www.twitch.tv/videos/55?t=1h4m2s".into(),
        };
        assert_eq!(vods, [expected]);
        let users = |r: &&String| r.starts_with("users");
        let asked = harness
            .twitch
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(users)
            .count();
        assert_eq!(asked, 1, "channels are remembered");

        let before = harness.twitch_requests();
        assert_eq!(harness.service.race_vods(RACE).await.unwrap(), vods);
        assert_eq!(harness.twitch_requests(), before);
        harness.advance(VODS_MAX_AGE);
        harness.service.race_vods(RACE).await.unwrap();
        assert_eq!(harness.twitch_requests(), before + 2);
    }

    #[tokio::test(start_paused = true)]
    async fn asks_to_connect_first() {
        let harness = Harness::new();
        harness.serve(&format!("/{RACE}/data"), &detail());
        harness.service.open_race(RACE).await.unwrap();
        harness.service.enter_time(RACE, 1).unwrap();
        harness.advance(UNDO_WINDOW_MS);
        let error = harness.service.race_vods(RACE).await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::TwitchDisconnected);
        let status = harness.service.twitch_status().await;
        assert!(status.available && !status.connected);
    }
}
