use std::collections::HashMap;

use crate::{Completed, Field, Outcome, Profile, RacerResult};

/// A race you are done with.
#[derive(Debug, Clone, Copy)]
pub struct PastRace<'a> {
    pub field: &'a Field,
    pub completed: Completed,
}

/// How you did against the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    /// Your place, or the one behind all finishers if you forfeited.
    pub rank: u32,
    /// Everyone in the race, you included.
    pub field_size: u32,
    /// Racers who were slower or dropped out while you finished.
    pub beaten: u32,
}

impl PastRace<'_> {
    pub fn placement(&self) -> Placement {
        let wins = |entrant| self.against(entrant) == Some(Versus::Win);
        let entrants = self.field.entrants();
        let yours = self.completed.result();
        let ahead = entrants.iter().filter(|e| match e.result {
            RacerResult::Finished { ms } => yours.outcome == Outcome::Forfeited || ms < yours.ms,
            _ => false,
        });
        Placement {
            rank: 1 + ahead.count() as u32,
            field_size: 1 + entrants.len() as u32,
            beaten: entrants.iter().filter(|e| wins(e.result)).count() as u32,
        }
    }

    /// Nothing if neither of you finished.
    fn against(&self, result: RacerResult) -> Option<Versus> {
        let yours = self.completed.result();
        match (yours.outcome, result) {
            (Outcome::Finished, RacerResult::Finished { ms }) => Some(match yours.ms.cmp(&ms) {
                std::cmp::Ordering::Less => Versus::Win,
                std::cmp::Ordering::Equal => Versus::Tie,
                std::cmp::Ordering::Greater => Versus::Loss,
            }),
            (Outcome::Finished, _) => Some(Versus::Win),
            (Outcome::Forfeited, RacerResult::Finished { .. }) => Some(Versus::Loss),
            (Outcome::Forfeited, _) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Versus {
    Win,
    Loss,
    Tie,
}

/// Forfeits count for places, but not for times.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Summary {
    pub races: u32,
    pub finished: u32,
    pub average_place: Option<f64>,
    /// Average share of the other racers you beat, from 0 to 1. Comparable
    /// between small and large races, unlike places.
    pub average_beaten: Option<f64>,
    pub average_time_ms: Option<i64>,
    pub best_time_ms: Option<i64>,
}

impl Summary {
    pub fn of<'a>(races: impl IntoIterator<Item = PastRace<'a>>) -> Self {
        let races: Vec<_> = races.into_iter().collect();
        let placements: Vec<_> = races.iter().map(PastRace::placement).collect();
        let times: Vec<_> = races
            .iter()
            .map(|race| race.completed.result())
            .filter(|result| result.outcome == Outcome::Finished)
            .map(|result| result.ms)
            .collect();
        Self {
            races: races.len() as u32,
            finished: times.len() as u32,
            average_place: mean(placements.iter().map(|p| f64::from(p.rank))),
            average_beaten: mean(
                placements
                    .iter()
                    .filter(|p| p.field_size > 1)
                    .map(|p| f64::from(p.beaten) / f64::from(p.field_size - 1)),
            ),
            average_time_ms: mean(times.iter().map(|ms| *ms as f64)).map(|ms| ms.round() as i64),
            best_time_ms: times.into_iter().min(),
        }
    }
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0u32), |(sum, count), v| (sum + v, count + 1));
    (count > 0).then(|| sum / f64::from(count))
}

/// Your record against one racer. Races neither of you finished do not count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rival {
    pub profile: Profile,
    pub wins: u32,
    pub losses: u32,
    pub ties: u32,
}

impl Rival {
    pub fn races(&self) -> u32 {
        self.wins + self.losses + self.ties
    }
}

/// Everyone you have raced, most frequent first. Expects the oldest race
/// first, so that racers appear under their latest name.
pub fn rivals<'a>(races: impl IntoIterator<Item = PastRace<'a>>) -> Vec<Rival> {
    let mut rivals: HashMap<&str, Rival> = HashMap::new();
    for race in races {
        for entrant in race.field.entrants() {
            // Deleted accounts cannot be told apart.
            let Some(id) = &entrant.racer_id else {
                continue;
            };
            let Some(versus) = race.against(entrant.result) else {
                continue;
            };
            let rival = rivals.entry(id).or_insert_with(|| Rival {
                profile: Profile::default(),
                wins: 0,
                losses: 0,
                ties: 0,
            });
            rival.profile = entrant.profile.clone();
            *match versus {
                Versus::Win => &mut rival.wins,
                Versus::Loss => &mut rival.losses,
                Versus::Tie => &mut rival.ties,
            } += 1;
        }
    }
    let mut rivals: Vec<_> = rivals.into_values().collect();
    rivals.sort_by_cached_key(|rival| {
        (
            std::cmp::Reverse(rival.races()),
            rival.profile.name.to_lowercase(),
            rival.profile.discriminator.clone(),
        )
    });
    rivals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entrant, Phase, SavedSession, Session, YourResult};

    fn completed(outcome: Outcome, ms: i64) -> Completed {
        let session = Session::restore(SavedSession {
            started_at: 0,
            result: Some(YourResult { outcome, ms }),
            complete: true,
            paused_ms: None,
            resumed_ms: None,
            entered: false,
        });
        match session.phase() {
            Phase::Complete(completed) => completed,
            _ => unreachable!(),
        }
    }

    fn field(results: &[(&str, RacerResult)]) -> Field {
        Field::new(
            results
                .iter()
                .map(|(name, result)| Entrant {
                    racer_id: (*name != "deleted").then(|| name.to_lowercase()),
                    twitch: None,
                    profile: Profile {
                        name: (*name).into(),
                        ..Default::default()
                    },
                    score: None,
                    comment: None,
                    result: *result,
                })
                .collect(),
        )
    }

    const DNF: RacerResult = RacerResult::Forfeited { at: None };

    fn finished(ms: i64) -> RacerResult {
        RacerResult::Finished { ms }
    }

    #[test]
    fn summary_matches_a_calculation_by_hand() {
        let first = field(&[
            ("Ada", finished(100)),
            ("Brook", finished(300)),
            ("Cleo", DNF),
        ]);
        let second = field(&[("Ada", finished(100)), ("Brook", DNF)]);
        let alone = field(&[]);
        let races = [
            // 2nd of 4, beat 2 of 3.
            (&first, completed(Outcome::Finished, 200)),
            // Behind the only finisher: 2nd of 3, beat nobody.
            (&second, completed(Outcome::Forfeited, 50)),
            // 1st of 1. There was nobody to beat, so no share either.
            (&alone, completed(Outcome::Finished, 401)),
        ];
        let summary = Summary::of(races.map(|(field, completed)| PastRace { field, completed }));
        assert_eq!(
            summary,
            Summary {
                races: 3,
                finished: 2,
                average_place: Some(5.0 / 3.0),
                average_beaten: Some(1.0 / 3.0),
                average_time_ms: Some(301),
                best_time_ms: Some(200),
            }
        );
    }

    #[test]
    fn summary_of_nothing_and_of_forfeits() {
        assert_eq!(Summary::of([]), Summary::default());
        let field = field(&[("Ada", DNF)]);
        let summary = Summary::of([PastRace {
            field: &field,
            completed: completed(Outcome::Forfeited, 1),
        }]);
        assert_eq!((summary.races, summary.finished), (1, 0));
        assert_eq!(summary.average_place, Some(1.0));
        assert_eq!(summary.average_beaten, Some(0.0));
        assert_eq!(
            (summary.average_time_ms, summary.best_time_ms),
            (None, None)
        );
    }

    #[test]
    fn rivals_add_up() {
        let first = field(&[
            ("Ada", finished(100)),
            ("Brook", finished(200)),
            ("Cleo", DNF),
            ("deleted", finished(1)),
        ]);
        let second = field(&[("ADA", finished(100)), ("Cleo", DNF)]);
        let rivals = rivals([
            PastRace {
                field: &first,
                completed: completed(Outcome::Finished, 200),
            },
            PastRace {
                field: &second,
                completed: completed(Outcome::Forfeited, 5),
            },
        ]);
        let rows: Vec<_> = rivals
            .iter()
            .map(|r| (&*r.profile.name, r.wins, r.losses, r.ties))
            .collect();
        assert_eq!(
            rows,
            [("ADA", 0, 2, 0), ("Brook", 0, 0, 1), ("Cleo", 1, 0, 0)],
            "the latest name is used, and a double forfeit does not count"
        );
    }
}
