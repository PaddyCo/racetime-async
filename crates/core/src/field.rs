use std::cmp::Reverse;

use crate::{Completed, Outcome};

/// How a racer presents themselves.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Profile {
    pub name: String,
    /// Tells apart people with the same name, e.g. `0001`.
    pub discriminator: Option<String>,
    pub pronouns: Option<String>,
    /// Image address.
    pub avatar: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entrant {
    /// Stable across races. Missing for deleted accounts.
    pub racer_id: Option<String>,
    pub profile: Profile,
    /// Login name on Twitch.
    pub twitch: Option<String>,
    pub score: Option<i64>,
    pub comment: Option<String>,
    pub result: RacerResult,
}

/// Times are milliseconds since the start. Some are unknown, because only the
/// race log says when somebody forfeited or was disqualified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RacerResult {
    Finished { ms: i64 },
    Forfeited { at: Option<i64> },
    Disqualified { at: Option<i64> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Racing,
    Finished,
    Forfeited,
    Disqualified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// Stable for the whole race; says nothing about the result.
    pub id: usize,
    pub profile: Profile,
    pub is_you: bool,
    pub score: Option<i64>,
    pub status: Status,
    pub time_ms: Option<i64>,
    pub place: Option<u32>,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedEvent {
    pub at_ms: i64,
    pub racer: usize,
    pub name: String,
    /// Never [`Status::Racing`].
    pub status: Status,
    pub place: Option<u32>,
}

/// Everyone who took part, with their results. The only ways to look inside
/// are limited to a point in time or require your race to be over.
#[derive(Debug, Clone)]
pub struct Field {
    entrants: Vec<Entrant>,
}

const YOUR_NAME: &str = "You";

impl Field {
    pub fn new(mut entrants: Vec<Entrant>) -> Self {
        // racetime.gg lists entrants by result. Forget that order.
        entrants.sort_by_cached_key(|e| (Reverse(e.score), e.profile.name.to_lowercase()));
        Self { entrants }
    }

    /// Only for code that already holds a [`Completed`].
    pub(crate) fn entrants(&self) -> &[Entrant] {
        &self.entrants
    }

    /// Who is racing, best score first.
    pub fn line_up(&self) -> impl Iterator<Item = (&Profile, Option<i64>)> {
        self.entrants.iter().map(|e| (&e.profile, e.score))
    }

    /// Everything that has happened by `elapsed`, oldest first.
    pub fn events_until(&self, elapsed: i64) -> Vec<FeedEvent> {
        self.events(elapsed, None)
    }

    /// The complete feed with you in it. Drop-outs at an unknown time are only
    /// in [`Self::final_standings`].
    pub fn final_events(&self, completed: &Completed) -> Vec<FeedEvent> {
        let yours = completed.result();
        let (status, time) = match yours.outcome {
            Outcome::Finished => (Status::Finished, Some(yours.ms)),
            Outcome::Forfeited => (Status::Forfeited, None),
        };
        let mut events = self.events(i64::MAX, time);
        let index = events.partition_point(|event| event.at_ms < yours.ms);
        events.insert(
            index,
            FeedEvent {
                at_ms: yours.ms,
                racer: self.entrants.len(),
                name: YOUR_NAME.to_owned(),
                status,
                place: time.map(|ms| self.place(ms, None)),
            },
        );
        events
    }

    fn events(&self, elapsed: i64, your_time: Option<i64>) -> Vec<FeedEvent> {
        let mut events: Vec<_> = self
            .entrants
            .iter()
            .enumerate()
            .filter_map(|(racer, entrant)| {
                let (status, at) = entrant.result.known_at(elapsed)?;
                Some(FeedEvent {
                    at_ms: at,
                    racer,
                    name: entrant.profile.name.clone(),
                    status,
                    place: (status == Status::Finished).then(|| self.place(at, your_time)),
                })
            })
            .collect();
        events.sort_by_key(|event| (event.at_ms, event.racer));
        events
    }

    /// The leaderboard as everybody in the room sees it at `elapsed`, with you
    /// still racing.
    pub fn standings_at(&self, elapsed: i64) -> Vec<Standing> {
        let others = self.entrants.iter().enumerate().map(|(id, entrant)| {
            let known = entrant.result.known_at(elapsed);
            let (status, at) = known.unwrap_or((Status::Racing, 0));
            let time_ms = (status == Status::Finished).then_some(at);
            Standing {
                id,
                profile: entrant.profile.clone(),
                is_you: false,
                score: entrant.score,
                status,
                time_ms,
                place: time_ms.map(|ms| self.place(ms, None)),
                comment: None,
            }
        });
        sorted(others.chain([self.you(Status::Racing, None, None)]))
    }

    /// The complete leaderboard with you in it.
    pub fn final_standings(&self, completed: &Completed) -> Vec<Standing> {
        let yours = completed.result();
        let (your_status, your_time) = match yours.outcome {
            Outcome::Finished => (Status::Finished, Some(yours.ms)),
            Outcome::Forfeited => (Status::Forfeited, None),
        };
        let others = self.entrants.iter().enumerate().map(|(id, entrant)| {
            let (status, time_ms) = match entrant.result {
                RacerResult::Finished { ms } => (Status::Finished, Some(ms)),
                RacerResult::Forfeited { .. } => (Status::Forfeited, None),
                RacerResult::Disqualified { .. } => (Status::Disqualified, None),
            };
            Standing {
                id,
                profile: entrant.profile.clone(),
                is_you: false,
                score: entrant.score,
                status,
                time_ms,
                place: time_ms.map(|ms| self.place(ms, your_time)),
                comment: entrant.comment.clone(),
            }
        });
        let your_place = your_time.map(|ms| self.place(ms, None));
        sorted(others.chain([self.you(your_status, your_time, your_place)]))
    }

    /// Twitch login names by racer, as in [`Standing::id`].
    pub fn twitch_logins(&self, _: &Completed) -> impl Iterator<Item = (usize, &str)> {
        let entrants = self.entrants.iter().enumerate();
        entrants.filter_map(|(id, entrant)| Some((id, entrant.twitch.as_deref()?)))
    }

    fn you(&self, status: Status, time_ms: Option<i64>, place: Option<u32>) -> Standing {
        Standing {
            id: self.entrants.len(),
            profile: Profile {
                name: YOUR_NAME.to_owned(),
                ..Default::default()
            },
            is_you: true,
            score: None,
            status,
            time_ms,
            place,
            comment: None,
        }
    }

    /// One more than the number of faster times, so equal times share a place.
    fn place(&self, ms: i64, your_time: Option<i64>) -> u32 {
        let times = self.entrants.iter().filter_map(|e| match e.result {
            RacerResult::Finished { ms } => Some(ms),
            _ => None,
        });
        1 + times.chain(your_time).filter(|time| *time < ms).count() as u32
    }
}

impl RacerResult {
    /// What this racer had done by `elapsed`, and when.
    fn known_at(self, elapsed: i64) -> Option<(Status, i64)> {
        let (status, at) = match self {
            Self::Finished { ms } => (Status::Finished, Some(ms)),
            Self::Forfeited { at } => (Status::Forfeited, at),
            Self::Disqualified { at } => (Status::Disqualified, at),
        };
        at.filter(|at| *at <= elapsed).map(|at| (status, at))
    }
}

fn sorted(standings: impl Iterator<Item = Standing>) -> Vec<Standing> {
    let mut standings: Vec<_> = standings.collect();
    standings.sort_by_key(|s| {
        let group = match s.status {
            Status::Finished => 0,
            Status::Racing => 1,
            Status::Forfeited => 2,
            Status::Disqualified => 3,
        };
        // You come first among equals.
        (group, s.time_ms, !s.is_you, s.id)
    });
    standings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Phase, Session, UNDO_WINDOW_MS};

    fn entrant(name: &str, score: i64, result: RacerResult) -> Entrant {
        Entrant {
            racer_id: None,
            twitch: None,
            profile: Profile {
                name: name.into(),
                ..Default::default()
            },
            score: Some(score),
            comment: Some(format!("{name} spoils")),
            result,
        }
    }

    /// Given in result order, like racetime.gg does.
    fn field() -> Field {
        use RacerResult::*;
        Field::new(vec![
            entrant("Ada", 100, Finished { ms: 1000 }),
            entrant("Brook", 300, Finished { ms: 2000 }),
            entrant("Cleo", 200, Finished { ms: 2000 }),
            entrant("Dev", 500, Finished { ms: 4000 }),
            entrant("Eli", 400, Forfeited { at: Some(1500) }),
            entrant("Fay", 600, Forfeited { at: None }),
            entrant("Gus", 50, Disqualified { at: Some(5000) }),
        ])
    }

    fn completed(outcome: Outcome, ms: i64) -> Completed {
        let mut session = Session::start(0, 0);
        session.end(outcome, ms).unwrap();
        session.settle(ms + UNDO_WINDOW_MS);
        match session.phase() {
            Phase::Complete(completed) => completed,
            _ => unreachable!(),
        }
    }

    fn places(standings: &[Standing]) -> Vec<(&str, Option<u32>)> {
        standings
            .iter()
            .map(|s| (&*s.profile.name, s.place))
            .collect()
    }

    #[test]
    fn line_up_ignores_result_order() {
        let field = field();
        let names: Vec<_> = field.line_up().map(|(profile, _)| &*profile.name).collect();
        assert_eq!(names, ["Fay", "Dev", "Eli", "Brook", "Cleo", "Ada", "Gus"]);
    }

    #[test]
    fn nothing_is_known_before_it_happens() {
        let field = field();
        let mut previous = Vec::new();
        for elapsed in -10..6000 {
            let events = field.events_until(elapsed);
            assert!(events.iter().all(|e| e.at_ms <= elapsed));
            assert!(events.starts_with(&previous), "the feed only grows");

            for standing in field.standings_at(elapsed) {
                assert_eq!(standing.comment, None);
                let seen = events.iter().find(|e| e.racer == standing.id);
                assert_eq!(seen.map_or(Status::Racing, |e| e.status), standing.status);
                assert_eq!(seen.and_then(|e| e.place), standing.place);
            }
            previous = events;
        }
        assert_eq!(previous.len(), 6, "Fay's forfeit time is unknown");
    }

    #[test]
    fn events_appear_exactly_on_time() {
        let field = field();
        assert!(field.events_until(999).is_empty());
        let events = field.events_until(1000);
        assert_eq!((&*events[0].name, events[0].place), ("Ada", Some(1)));
    }

    #[test]
    fn ties_share_a_place() {
        let standings = field().final_standings(&completed(Outcome::Finished, 2000));
        assert_eq!(
            places(&standings),
            [
                ("Ada", Some(1)),
                ("You", Some(2)),
                ("Brook", Some(2)),
                ("Cleo", Some(2)),
                ("Dev", Some(5)),
                ("Fay", None),
                ("Eli", None),
                ("Gus", None),
            ]
        );
    }

    #[test]
    fn first_last_and_forfeited() {
        let place = |outcome, ms| {
            let standings = field().final_standings(&completed(outcome, ms));
            let index = standings.iter().position(|s| s.is_you).unwrap();
            (index, standings[index].place)
        };
        assert_eq!(place(Outcome::Finished, 1), (0, Some(1)));
        assert_eq!(place(Outcome::Finished, 9999), (4, Some(5)));
        assert_eq!(place(Outcome::Forfeited, 1), (4, None));
    }

    #[test]
    fn finishing_first_pushes_others_down() {
        let standings = field().final_standings(&completed(Outcome::Finished, 1));
        assert_eq!(places(&standings)[1], ("Ada", Some(2)));
        assert!(standings[1].comment.is_some());
    }

    #[test]
    fn final_feed_agrees_with_the_leaderboard() {
        for (outcome, ms) in [(Outcome::Finished, 1500), (Outcome::Forfeited, 3000)] {
            let completed = completed(outcome, ms);
            let standings = field().final_standings(&completed);
            let events = field().final_events(&completed);
            assert_eq!(events.len(), standings.len() - 1, "all but Fay");
            assert!(events.is_sorted_by_key(|event| event.at_ms));
            for event in events {
                let standing = standings.iter().find(|s| s.id == event.racer).unwrap();
                assert_eq!(
                    (event.status, event.place),
                    (standing.status, standing.place)
                );
            }
        }
    }

    #[test]
    fn everyone_else_forfeited() {
        let quit = entrant("Ada", 1, RacerResult::Forfeited { at: Some(10) });
        let standings = Field::new(vec![quit]).final_standings(&completed(Outcome::Finished, 9999));
        assert_eq!(places(&standings), [("You", Some(1)), ("Ada", None)]);
    }
}
