//! An estimate of the score racetime.gg would give you, see docs/score.md.

use skillratings::{
    MultiTeamOutcome,
    trueskill::{TrueSkillConfig, TrueSkillRating, trueskill_multi_team},
};

use crate::{Outcome, PastRace, RacerResult};

/// How uncertain we assume racetime.gg to be about other racers, because it
/// only publishes their scores.
const OPPONENT_SIGMA: f64 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rating {
    mu: f64,
    sigma: f64,
}

struct Racer {
    is_you: bool,
    /// Missing for everyone who dropped out.
    time: Option<i64>,
    rating: Rating,
}

impl Default for Rating {
    /// A racer who has never raced.
    fn default() -> Self {
        Self {
            mu: 25.0,
            sigma: 25.0 / 3.0,
        }
    }
}

impl Rating {
    /// The number racetime.gg shows.
    pub fn score(self) -> i64 {
        ((self.mu - 2.0 * self.sigma) * 100.0).round().max(0.0) as i64
    }

    fn of_opponent(score: Option<i64>) -> Self {
        score.map_or_else(Self::default, |score| Self {
            mu: score as f64 / 100.0 + 2.0 * OPPONENT_SIGMA,
            sigma: OPPONENT_SIGMA,
        })
    }

    /// Your rating after a race. Unchanged if there was nobody to race.
    #[must_use]
    pub fn after(self, race: &PastRace) -> Self {
        let entrants = race.field.entrants();
        if entrants.is_empty() {
            return self;
        }
        let yours = race.completed.result();
        let mut racers = vec![Racer {
            is_you: true,
            time: (yours.outcome == Outcome::Finished).then_some(yours.ms),
            rating: self,
        }];
        racers.extend(entrants.iter().map(|entrant| Racer {
            is_you: false,
            time: match entrant.result {
                RacerResult::Finished { ms } => Some(ms),
                _ => None,
            },
            rating: Self::of_opponent(entrant.score),
        }));
        // TrueSkill compares neighbours, so even the order of those who share
        // the last rank matters a little. racetime.gg sorts them by score.
        racers.sort_by_key(|racer| match racer.time {
            Some(ms) => (0, ms),
            None => (1, -racer.rating.score()),
        });

        let teams: Vec<_> = racers
            .iter()
            .map(|racer| {
                let faster = racers
                    .iter()
                    .filter(|other| match (other.time, racer.time) {
                        (Some(other), Some(time)) => other < time,
                        (Some(_), None) => true,
                        (None, _) => false,
                    });
                let rating = TrueSkillRating {
                    rating: racer.rating.mu,
                    uncertainty: racer.rating.sigma,
                };
                ([rating], MultiTeamOutcome::new(1 + faster.count()))
            })
            .collect();
        let teams: Vec<_> = teams
            .iter()
            .map(|(rating, rank)| (rating.as_slice(), *rank))
            .collect();
        let you = racers.iter().position(|racer| racer.is_you);
        // It only fails for odd configurations; keep the rating if it does.
        match (
            trueskill_multi_team(&teams, &TrueSkillConfig::new(), None),
            you,
        ) {
            (Ok(rated), Some(you)) => Self {
                mu: rated[you][0].rating,
                sigma: rated[you][0].uncertainty,
            },
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Completed, Entrant, Field, Phase, Profile, SavedSession, Session, YourResult};

    fn field() -> Field {
        let entrant = |score, result| Entrant {
            racer_id: None,
            twitch: None,
            profile: Profile::default(),
            score,
            comment: None,
            result,
        };
        Field::new(vec![
            entrant(Some(2396), RacerResult::Finished { ms: 1000 }),
            entrant(Some(2751), RacerResult::Finished { ms: 2000 }),
            entrant(None, RacerResult::Finished { ms: 3000 }),
            entrant(Some(1223), RacerResult::Forfeited { at: None }),
        ])
    }

    fn after(rating: Rating, field: &Field, ms: Option<i64>) -> Rating {
        let session = Session::restore(SavedSession {
            started_at: 0,
            result: Some(YourResult {
                outcome: ms.map_or(Outcome::Forfeited, |_| Outcome::Finished),
                ms: ms.unwrap_or(1),
            }),
            complete: true,
            paused_ms: None,
            resumed_ms: None,
            entered: false,
        });
        let completed: Completed = match session.phase() {
            Phase::Complete(completed) => completed,
            _ => unreachable!(),
        };
        rating.after(&PastRace { field, completed })
    }

    /// Expected values come from Python's trueskill 0.4.5, which racetime.gg
    /// uses.
    #[test]
    fn matches_the_reference_implementation() {
        let new = Rating::default();
        let settled = Rating {
            mu: 28.0,
            sigma: 1.5,
        };
        for (rating, ms, mu, sigma) in [
            (new, Some(500), 33.65494, 5.650422),
            (new, Some(1500), 27.548126, 4.459296),
            (new, Some(2500), 23.437384, 4.701283),
            (new, Some(3500), 19.565683, 4.894765),
            (new, Some(2000), 26.092748, 4.384203),
            (new, None, 16.532894, 4.638092),
            (settled, Some(2500), 27.653793, 1.448936),
        ] {
            let got = after(rating, &field(), ms);
            let close = (got.mu - mu).abs() < 0.001 && (got.sigma - sigma).abs() < 0.001;
            assert!(close, "{ms:?}: expected {mu} {sigma}, got {got:?}");
        }
    }

    #[test]
    fn several_races_add_up() {
        let mut rating = Rating::default();
        assert_eq!(rating.score(), 833);
        for (ms, score) in [(500, 2235), (3500, 1750), (1500, 2028)] {
            rating = after(rating, &field(), Some(ms));
            assert_eq!(rating.score(), score);
        }
    }

    #[test]
    fn racing_alone_changes_nothing() {
        let alone = Field::new(vec![]);
        let rating = Rating::default();
        assert_eq!(after(rating, &alone, Some(1)), rating);
    }

    #[test]
    fn scores_are_never_negative() {
        let hopeless = Rating {
            mu: 1.0,
            sigma: 5.0,
        };
        assert_eq!(hopeless.score(), 0);
    }
}
