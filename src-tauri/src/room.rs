//! The race room. What leaves this module is limited to what you may know at
//! that moment; see "Spoiler boundary" in PLAN.md.

use std::sync::Arc;

use racetime_async_core::{Entrant, Field, Outcome, Phase, RacerResult, Session, SessionError};
use racetime_async_store::RaceRecord;
use racetime_client::{
    Endpoint, EntrantStatus, Error as ClientError, LogEventKind, RaceDetail, RaceStatus, parse,
    parse_log,
};
use serde::Serialize;
use ts_rs::TS;

use crate::{
    error::{CommandError, Result},
    service::Service,
};

const DEFAULT_COUNTDOWN_MS: i64 = 15_000;

/// A race ready to be run, without needing the network.
pub struct LoadedRace {
    name: String,
    category: String,
    goal: String,
    info: String,
    started_at: i64,
    countdown_ms: i64,
    has_log: bool,
    field: Field,
}

/// What you may know before the race starts.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RoomView {
    /// `<category>/<race>`
    pub name: String,
    pub category: String,
    pub goal: String,
    pub info: String,
    pub started_at: i64,
    pub countdown_ms: i64,
    /// Without a log, forfeits only show up in the final leaderboard.
    pub has_log: bool,
    pub entrants: Vec<RoomEntrant>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct RoomEntrant {
    pub name: String,
    pub score: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RacePhase {
    Countdown,
    Running,
    /// You are done, but can still undo it.
    Pending,
    Complete,
}

/// What you may know right now.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RaceState {
    pub phase: RacePhase,
    /// Negative during the countdown.
    pub elapsed_ms: i64,
    pub undo_left_ms: i64,
    /// Race time at which you clicked Finish or Forfeit.
    pub your_time_ms: Option<i64>,
    pub standings: Vec<Standing>,
    /// Oldest first.
    pub events: Vec<FeedEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RacerStatus {
    Racing,
    Finished,
    Forfeited,
    Disqualified,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Standing {
    pub id: usize,
    pub name: String,
    pub is_you: bool,
    pub score: Option<i64>,
    pub status: RacerStatus,
    pub time_ms: Option<i64>,
    pub place: Option<u32>,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FeedEvent {
    pub at_ms: i64,
    pub racer: usize,
    pub name: String,
    pub status: RacerStatus,
    pub place: Option<u32>,
}

impl From<racetime_async_core::Status> for RacerStatus {
    fn from(status: racetime_async_core::Status) -> Self {
        use racetime_async_core::Status;
        match status {
            Status::Racing => Self::Racing,
            Status::Finished => Self::Finished,
            Status::Forfeited => Self::Forfeited,
            Status::Disqualified => Self::Disqualified,
        }
    }
}

impl From<racetime_async_core::Standing> for Standing {
    fn from(standing: racetime_async_core::Standing) -> Self {
        Self {
            id: standing.id,
            name: standing.name,
            is_you: standing.is_you,
            score: standing.score,
            status: standing.status.into(),
            time_ms: standing.time_ms,
            place: standing.place,
            comment: standing.comment,
        }
    }
}

impl From<racetime_async_core::FeedEvent> for FeedEvent {
    fn from(event: racetime_async_core::FeedEvent) -> Self {
        Self {
            at_ms: event.at_ms,
            racer: event.racer,
            name: event.name,
            status: event.status.into(),
            place: event.place,
        }
    }
}

impl From<SessionError> for CommandError {
    fn from(error: SessionError) -> Self {
        Self::new(error.to_string())
    }
}

impl Service {
    /// Download a race, unless we already have it.
    pub async fn open_race(&self, name: &str) -> Result<RoomView> {
        let saved = self.store().race(name)?;
        let race = match saved {
            Some(record) => LoadedRace::parse(&record)?,
            None => {
                let detail = self.client.fetch(&Endpoint::Race(name.to_owned())).await?;
                let log = match self.client.fetch(&Endpoint::RaceLog(name.to_owned())).await {
                    Ok(log) => Some(log.to_string()),
                    Err(ClientError::NotFound) => None,
                    Err(error) => return Err(error.into()),
                };
                let record = RaceRecord {
                    detail: detail.to_string(),
                    log,
                };
                let race = LoadedRace::parse(&record)?;
                if race.name != name {
                    return Err(CommandError::new("racetime.gg sent a different race"));
                }
                self.store().save_race(name, &record, self.now())?;
                race
            }
        };
        let view = race.view();
        self.keep_loaded(race);
        Ok(view)
    }

    pub fn active_race(&self) -> Result<Option<String>> {
        Ok(self.store().active_race()?)
    }

    /// The state of your run, or nothing if you have not started this race.
    pub fn race_state(&self, name: &str) -> Result<Option<RaceState>> {
        let now = self.now();
        let Some(session) = self.settled_session(name, now)? else {
            return Ok(None);
        };
        Ok(Some(state(&*self.loaded(name)?, &session, now)))
    }

    pub fn start_race(&self, name: &str) -> Result<RaceState> {
        let race = self.loaded(name)?;
        if self.store().session(name)?.is_some() {
            return Err(CommandError::new("you have already started this race"));
        }
        if self.active_race()?.is_some() {
            return Err(CommandError::new("you are already in another race"));
        }
        let now = self.now();
        let session = Session::start(now, race.countdown_ms);
        self.store().insert_session(name, &session)?;
        Ok(state(&race, &session, now))
    }

    /// Leave during the countdown.
    pub fn cancel_race(&self, name: &str) -> Result<()> {
        let now = self.now();
        self.require_session(name, now)?.check_cancel(now)?;
        Ok(self.store().delete_session(name)?)
    }

    pub fn end_race(&self, name: &str, outcome: Outcome) -> Result<RaceState> {
        self.change_session(name, |session, now| session.end(outcome, now))
    }

    pub fn undo_end(&self, name: &str) -> Result<RaceState> {
        self.change_session(name, |session, now| session.undo(now))
    }

    fn change_session(
        &self,
        name: &str,
        change: impl FnOnce(&mut Session, i64) -> std::result::Result<(), SessionError>,
    ) -> Result<RaceState> {
        let now = self.now();
        let mut session = self.require_session(name, now)?;
        change(&mut session, now)?;
        self.store().update_session(name, &session)?;
        Ok(state(&*self.loaded(name)?, &session, now))
    }

    fn require_session(&self, name: &str, now: i64) -> Result<Session> {
        self.settled_session(name, now)?
            .ok_or_else(|| CommandError::new("you have not started this race"))
    }

    fn settled_session(&self, name: &str, now: i64) -> Result<Option<Session>> {
        let store = self.store();
        let mut session = store.session(name)?;
        if let Some(session) = &mut session
            && session.settle(now)
        {
            store.update_session(name, session)?;
        }
        Ok(session)
    }

    /// The race from memory, or from the database after a restart.
    fn loaded(&self, name: &str) -> Result<Arc<LoadedRace>> {
        if let Some(race) = self.recent_race(|race| race.name == name) {
            return Ok(race);
        }
        let record = self
            .store()
            .race(name)?
            .ok_or_else(|| CommandError::new("this race has not been downloaded"))?;
        Ok(self.keep_loaded(LoadedRace::parse(&record)?))
    }
}

fn state(race: &LoadedRace, session: &Session, now: i64) -> RaceState {
    let elapsed = session.elapsed(now);
    let (phase, your_result) = match session.phase() {
        Phase::Running if elapsed < 0 => (RacePhase::Countdown, None),
        Phase::Running => (RacePhase::Running, None),
        Phase::Pending(result) => (RacePhase::Pending, Some(result)),
        Phase::Complete(completed) => (RacePhase::Complete, Some(completed.result())),
    };
    let (standings, events) = match session.phase() {
        Phase::Complete(completed) => (
            race.field.final_standings(&completed),
            race.field.final_events(&completed),
        ),
        _ => (
            race.field.standings_at(elapsed),
            race.field.events_until(elapsed),
        ),
    };
    RaceState {
        phase,
        elapsed_ms: elapsed,
        undo_left_ms: session.undo_left(now),
        your_time_ms: your_result.map(|r| r.ms),
        standings: standings.into_iter().map(Standing::from).collect(),
        events: events.into_iter().map(FeedEvent::from).collect(),
    }
}

impl LoadedRace {
    fn parse(record: &RaceRecord) -> Result<Self> {
        let race: RaceDetail = parse("race", &record.detail)?;
        if race.team_race {
            return Err(CommandError::new("team races are not supported yet"));
        }
        let started_at = race
            .started_at
            .filter(|_| race.status == RaceStatus::Finished)
            .ok_or_else(|| CommandError::new("this race is not finished"))?
            .timestamp_millis();
        let field = field(&race, started_at, record.log.as_deref().unwrap_or_default());
        Ok(Self {
            name: race.name,
            category: race.category.name,
            goal: race.goal.name,
            info: race.info.unwrap_or_default(),
            started_at,
            countdown_ms: race
                .start_delay
                .filter(|delay| *delay > 0)
                .unwrap_or(DEFAULT_COUNTDOWN_MS),
            has_log: record.log.is_some(),
            field,
        })
    }

    fn view(&self) -> RoomView {
        RoomView {
            name: self.name.clone(),
            category: self.category.clone(),
            goal: self.goal.clone(),
            info: self.info.clone(),
            started_at: self.started_at,
            countdown_ms: self.countdown_ms,
            has_log: self.has_log,
            entrants: self
                .field
                .line_up()
                .map(|(name, score)| RoomEntrant {
                    name: name.to_owned(),
                    score,
                })
                .collect(),
        }
    }
}

/// Results come from the JSON; the log only adds when people dropped out.
fn field(race: &RaceDetail, started_at: i64, log: &str) -> Field {
    let known: Vec<_> = race.entrants.iter().filter(|e| e.user.is_some()).collect();
    let names: Vec<_> = known
        .iter()
        .filter_map(|e| Some(e.user.as_ref()?.full_name.as_str()))
        .collect();
    let log = parse_log(log, &names);

    // The last such event counts: earlier ones were undone.
    let last = |entrant: &racetime_client::Entrant, wanted: fn(usize) -> LogEventKind| {
        let who = known.iter().position(|e| std::ptr::eq(*e, entrant))?;
        let event = log.iter().rev().find(|event| event.kind == wanted(who))?;
        Some((event.at.timestamp_millis() - started_at).max(0))
    };

    let entrants = race.entrants.iter().filter_map(|entrant| {
        let result = match (entrant.status, entrant.finish_time) {
            (EntrantStatus::Done, Some(ms)) => RacerResult::Finished { ms },
            (EntrantStatus::Dnf, _) => RacerResult::Forfeited {
                at: last(entrant, |who| LogEventKind::Forfeited { who }),
            },
            (EntrantStatus::Dq, _) => RacerResult::Disqualified {
                at: last(entrant, |who| LogEventKind::Disqualified { who }),
            },
            _ => return None,
        };
        Some(Entrant {
            name: entrant
                .user
                .as_ref()
                .map_or_else(|| "(deleted user)".to_owned(), |user| user.name.clone()),
            score: entrant.score,
            comment: entrant.comment.clone(),
            result,
        })
    });
    Field::new(entrants.collect())
}

#[cfg(test)]
mod tests {
    use racetime_async_core::UNDO_WINDOW_MS;
    use racetime_async_store::Store;

    use super::*;
    use crate::testing::Harness;

    const RACE: &str = "ootr/calm-boo-1234";
    const DETAIL: &str = include_str!("../../fixtures/race.json");
    const LOG: &str = include_str!("../../fixtures/race-log.txt");
    const COUNTDOWN: i64 = 25_000;
    const ADA: i64 = 6_984_836;
    const BROOK: i64 = 7_765_100;

    async fn opened_with(store: Store, log: Option<&str>) -> Harness {
        let harness = Harness::with_store(store);
        harness.serve("/ootr/calm-boo-1234/data", DETAIL);
        if let Some(log) = log {
            harness.serve("/ootr/calm-boo-1234/log", log);
        }
        harness.service.open_race(RACE).await.unwrap();
        harness
    }

    async fn opened() -> Harness {
        opened_with(Store::open_in_memory().unwrap(), Some(LOG)).await
    }

    async fn racing() -> Harness {
        let harness = opened().await;
        harness.service.start_race(RACE).unwrap();
        harness.advance(COUNTDOWN);
        harness
    }

    fn now(harness: &Harness) -> RaceState {
        harness.service.race_state(RACE).unwrap().unwrap()
    }

    fn board(state: &RaceState) -> Vec<(&str, RacerStatus, Option<u32>)> {
        state
            .standings
            .iter()
            .map(|s| (s.name.as_str(), s.status, s.place))
            .collect()
    }

    #[tokio::test(start_paused = true)]
    async fn the_room_reveals_nothing() {
        let harness = opened().await;
        let room = harness.service.open_race(RACE).await.unwrap();
        let names: Vec<_> = room.entrants.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            ["Cleo", "Brook", "Ada", "(deleted user)", "Dev"],
            "sorted by score, not by result"
        );
        assert_eq!(room.countdown_ms, COUNTDOWN);

        let sent = serde_json::to_value(&room).unwrap();
        let mut keys: Vec<_> = sent.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "category",
                "countdownMs",
                "entrants",
                "goal",
                "hasLog",
                "info",
                "name",
                "startedAt"
            ]
        );
        assert_eq!(sent["entrants"][0].as_object().unwrap().len(), 2);
        assert_eq!(harness.requests().len(), 2, "the second visit is free");
    }

    #[tokio::test(start_paused = true)]
    async fn a_whole_race() {
        use RacerStatus::*;
        let harness = opened().await;
        let state = harness.service.start_race(RACE).unwrap();
        assert_eq!(state.phase, RacePhase::Countdown);
        assert_eq!(state.elapsed_ms, -COUNTDOWN);

        harness.advance(COUNTDOWN);
        assert_eq!(now(&harness).phase, RacePhase::Running);
        harness.advance(ADA);
        let state = now(&harness);
        assert_eq!(board(&state)[0], ("Ada", Finished, Some(1)));
        assert_eq!(state.events.len(), 1);

        harness.advance(1000);
        let state = harness.service.end_race(RACE, Outcome::Finished).unwrap();
        assert_eq!(state.phase, RacePhase::Pending);
        assert_eq!(state.events.len(), 1, "still hidden while you can undo");

        harness.advance(UNDO_WINDOW_MS);
        let state = now(&harness);
        assert_eq!(state.phase, RacePhase::Complete);
        assert_eq!(state.your_time_ms, Some(ADA + 1000));
        assert_eq!(
            board(&state),
            [
                ("Ada", Finished, Some(1)),
                ("You", Finished, Some(2)),
                ("Brook", Finished, Some(3)),
                ("(deleted user)", Finished, Some(4)),
                ("Cleo", Forfeited, None),
                ("Dev", Disqualified, None),
            ]
        );
        assert_eq!(harness.service.active_race().unwrap(), None);
        assert!(harness.service.start_race(RACE).is_err(), "no second try");
    }

    #[tokio::test(start_paused = true)]
    async fn the_future_never_reaches_the_frontend() {
        let harness = racing().await;
        let secrets = [
            ("6984836", ADA),
            ("7765100", BROOK),
            ("13336700", 13_336_700),
            ("7920839", 7_920_839), // Cleo's forfeit
            ("8157839", 8_157_839), // Dev's disqualification
            ("close one", i64::MAX),
            ("got lost", i64::MAX),
        ];
        let mut elapsed = 0;
        for stop in secrets
            .iter()
            .filter(|(_, at)| *at != i64::MAX)
            .flat_map(|(_, at)| [at - 1, *at])
            .collect::<std::collections::BTreeSet<_>>()
        {
            harness.advance(stop - elapsed);
            elapsed = stop;
            let state = now(&harness);
            assert_eq!(state.elapsed_ms, elapsed);
            // The timer itself may coincide with a secret.
            let sent = serde_json::to_string(&(&state.standings, &state.events)).unwrap();
            for (secret, at) in secrets {
                assert_eq!(
                    sent.contains(secret),
                    at <= elapsed,
                    "{secret} at {elapsed}"
                );
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn undo_continues_the_race() {
        let harness = racing().await;
        harness.advance(1000);
        harness.service.end_race(RACE, Outcome::Forfeited).unwrap();
        harness.advance(UNDO_WINDOW_MS - 1);
        let state = harness.service.undo_end(RACE).unwrap();
        assert_eq!(state.phase, RacePhase::Running);
        assert_eq!(state.elapsed_ms, 1000 + UNDO_WINDOW_MS - 1);

        harness.service.end_race(RACE, Outcome::Forfeited).unwrap();
        harness.advance(UNDO_WINDOW_MS);
        assert!(harness.service.undo_end(RACE).is_err());
        let state = now(&harness);
        assert_eq!(state.phase, RacePhase::Complete);
        let you = state.standings.iter().find(|s| s.is_you).unwrap();
        assert_eq!((you.status, you.place), (RacerStatus::Forfeited, None));
    }

    #[tokio::test(start_paused = true)]
    async fn only_the_countdown_can_be_cancelled() {
        let harness = opened().await;
        harness.service.start_race(RACE).unwrap();
        harness.service.cancel_race(RACE).unwrap();
        assert!(harness.service.race_state(RACE).unwrap().is_none());

        harness.service.start_race(RACE).unwrap();
        harness.advance(COUNTDOWN);
        assert!(harness.service.cancel_race(RACE).is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn only_one_race_at_a_time() {
        let harness = racing().await;
        let other = DETAIL.replace("calm-boo-1234", "tiny-fez-2222");
        harness.serve("/ootr/tiny-fez-2222/data", &other);
        harness
            .service
            .open_race("ootr/tiny-fez-2222")
            .await
            .unwrap();
        assert!(harness.service.start_race("ootr/tiny-fez-2222").is_err());
        assert_eq!(
            harness.service.active_race().unwrap().as_deref(),
            Some(RACE)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn survives_a_restart_without_network() {
        let dir = tempfile::tempdir().unwrap();
        let open = || Store::open(&dir.path().join("test.sqlite")).unwrap();
        let before = opened_with(open(), Some(LOG)).await;
        before.service.start_race(RACE).unwrap();
        drop(before);

        let after = Harness::with_store(open());
        after.advance(COUNTDOWN + BROOK);
        assert_eq!(after.service.active_race().unwrap().as_deref(), Some(RACE));
        assert_eq!(now(&after).events.len(), 2);
        after.service.open_race(RACE).await.unwrap();
        after.service.end_race(RACE, Outcome::Finished).unwrap();
        after.advance(UNDO_WINDOW_MS);
        assert_eq!(now(&after).phase, RacePhase::Complete);
        assert!(after.requests().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn without_a_log_forfeits_wait_for_the_end() {
        let harness = opened_with(Store::open_in_memory().unwrap(), None).await;
        assert!(!harness.service.open_race(RACE).await.unwrap().has_log);
        harness.service.start_race(RACE).unwrap();
        harness.advance(COUNTDOWN + 24 * 60 * 60 * 1000);
        let status = |state: &RaceState| {
            let cleo = state.standings.iter().find(|s| s.name == "Cleo");
            cleo.unwrap().status
        };
        assert_eq!(status(&now(&harness)), RacerStatus::Racing);
        harness.service.end_race(RACE, Outcome::Finished).unwrap();
        harness.advance(UNDO_WINDOW_MS);
        assert_eq!(status(&now(&harness)), RacerStatus::Forfeited);
    }

    #[tokio::test(start_paused = true)]
    async fn refuses_races_that_cannot_be_run() {
        for (from, to) in [
            (r#""team_race": false"#, r#""team_race": true"#),
            (r#""value": "finished""#, r#""value": "in_progress""#),
        ] {
            let harness = Harness::new();
            harness.serve("/ootr/calm-boo-1234/data", &DETAIL.replace(from, to));
            assert!(harness.service.open_race(RACE).await.is_err());
            assert!(harness.store_is_empty(RACE));
        }
    }
}
