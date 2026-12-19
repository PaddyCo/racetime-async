//! Your finished races: history and statistics. Everything is calculated from
//! the stored races when asked for, so it can never go out of date.

use racetime_async_core::{Outcome, PastRace, YourResult, rivals};
use serde::Serialize;
use ts_rs::TS;

use crate::{
    error::{CommandError, Result},
    room::{LoadedRace, Profile},
    service::Service,
};

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryEntry {
    /// `<category>/<race>`
    pub name: String,
    pub category: String,
    pub goal: String,
    /// When you were done.
    pub done_at: i64,
    /// Missing if you forfeited, like the place.
    pub time_ms: Option<i64>,
    pub place: Option<u32>,
    pub field_size: u32,
    pub entered: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Statistics {
    pub overall: Summary,
    /// Most raced first.
    pub categories: Vec<CategoryStatistics>,
    /// Most raced first.
    pub rivals: Vec<Rival>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct CategoryStatistics {
    pub name: String,
    pub summary: Summary,
    /// Most raced first.
    pub goals: Vec<GoalStatistics>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct GoalStatistics {
    pub name: String,
    pub summary: Summary,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Summary {
    pub races: u32,
    pub finished: u32,
    /// A forfeit counts as the place behind all finishers.
    pub average_place: Option<f64>,
    /// Average share of the other racers you beat, from 0 to 1.
    pub average_beaten: Option<f64>,
    pub average_time_ms: Option<i64>,
    pub best_time_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Rival {
    pub profile: Profile,
    pub wins: u32,
    pub losses: u32,
    pub ties: u32,
}

/// One of your finished races, loaded from the database.
struct Past {
    race: LoadedRace,
    record: racetime_async_store::ResultRecord,
}

impl Past {
    fn view(&self) -> PastRace<'_> {
        PastRace {
            field: &self.race.field,
            completed: self.record.completed,
        }
    }

    fn result(&self) -> YourResult {
        self.record.completed.result()
    }

    fn done_at(&self) -> i64 {
        self.record.started_at + self.result().ms
    }
}

impl Service {
    /// Newest first.
    pub fn history(&self) -> Result<Vec<HistoryEntry>> {
        let entries = self.past_races()?.into_iter().rev().map(|past| {
            let placement = past.view().placement();
            let finished = past.result().outcome == Outcome::Finished;
            HistoryEntry {
                done_at: past.done_at(),
                time_ms: finished.then(|| past.result().ms),
                place: finished.then_some(placement.rank),
                field_size: placement.field_size,
                name: past.race.name,
                category: past.race.category,
                goal: past.race.goal,
                entered: past.record.entered,
                notes: past.record.notes,
            }
        });
        Ok(entries.collect())
    }

    pub fn statistics(&self) -> Result<Statistics> {
        let past = self.past_races()?;
        let all: Vec<_> = past.iter().collect();
        let categories = grouped(&all, |past| past.race.category_slug())
            .into_iter()
            .map(|(_, races)| CategoryStatistics {
                // Categories can be renamed; use the latest name.
                name: races.last().unwrap().race.category.clone(),
                summary: summary(&races),
                goals: grouped(&races, |past| &past.race.goal)
                    .into_iter()
                    .map(|(goal, races)| GoalStatistics {
                        name: goal.to_owned(),
                        summary: summary(&races),
                    })
                    .collect(),
            });
        Ok(Statistics {
            overall: summary(&all),
            categories: categories.collect(),
            rivals: rivals(all.iter().map(|past| past.view()))
                .into_iter()
                .map(|rival| Rival {
                    profile: rival.profile.into(),
                    wins: rival.wins,
                    losses: rival.losses,
                    ties: rival.ties,
                })
                .collect(),
        })
    }

    pub fn save_notes(&self, name: &str, notes: &str) -> Result<()> {
        Ok(self.store().save_notes(name, notes)?)
    }

    /// Remove a finished race from your history, so it can be raced again.
    pub fn delete_result(&self, name: &str) -> Result<()> {
        if !self.store().completed_races()?.contains(name) {
            return Err(CommandError::new("this race has no result"));
        }
        Ok(self.store().delete_session(name)?)
    }

    /// Oldest first.
    fn past_races(&self) -> Result<Vec<Past>> {
        let records = self.store().results()?;
        let mut past = records
            .into_iter()
            .map(|record| {
                let race = LoadedRace::parse(&record.race)?;
                Ok(Past { race, record })
            })
            .collect::<Result<Vec<_>>>()?;
        past.sort_by_key(Past::done_at);
        Ok(past)
    }
}

/// Group races by a key, largest group first. Keeps the order within groups.
fn grouped<'a>(
    races: &[&'a Past],
    key: impl Fn(&'a Past) -> &'a str,
) -> Vec<(&'a str, Vec<&'a Past>)> {
    let mut groups: Vec<(&str, Vec<&Past>)> = Vec::new();
    for &past in races {
        let key = key(past);
        match groups.iter_mut().find(|(name, _)| *name == key) {
            Some((_, group)) => group.push(past),
            None => groups.push((key, vec![past])),
        }
    }
    groups.sort_by_key(|(name, group)| (std::cmp::Reverse(group.len()), *name));
    groups
}

fn summary(races: &[&Past]) -> Summary {
    let summary = racetime_async_core::Summary::of(races.iter().map(|past| past.view()));
    Summary {
        races: summary.races,
        finished: summary.finished,
        average_place: summary.average_place,
        average_beaten: summary.average_beaten,
        average_time_ms: summary.average_time_ms,
        best_time_ms: summary.best_time_ms,
    }
}

#[cfg(test)]
mod tests {
    use racetime_async_core::UNDO_WINDOW_MS;

    use crate::testing::Harness;

    const DETAIL: &str = include_str!("../../fixtures/race.json");
    const ADA: i64 = 6_984_836;

    /// Enter a time for a copy of the fixture race.
    async fn race(harness: &Harness, name: &str, goal: &str, ms: i64) {
        let (category, slug) = name.split_once('/').unwrap();
        let detail = DETAIL
            .replace("ootr/calm-boo-1234", name)
            .replace("calm-boo-1234", slug)
            .replace(r#""slug": "ootr""#, &format!(r#""slug": "{category}""#))
            .replace("Standard Ruleset", goal);
        harness.serve(&format!("/{name}/data"), &detail);
        harness.service.open_race(name).await.unwrap();
        harness.service.enter_time(name, ms).unwrap();
        harness.advance(UNDO_WINDOW_MS);
        harness.service.race_state(name).unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn history_is_newest_first_and_can_be_annotated_and_deleted() {
        let harness = Harness::new();
        assert!(harness.service.history().unwrap().is_empty());
        race(&harness, "ootr/a-1", "Standard", ADA - 1).await;
        race(&harness, "ootr/b-2", "Standard", ADA + 1).await;
        harness.service.save_notes("ootr/a-1", "so close").unwrap();

        let history = harness.service.history().unwrap();
        let rows: Vec<_> = history
            .iter()
            .map(|e| (&*e.name, e.place, e.field_size, &*e.notes, e.entered))
            .collect();
        assert_eq!(
            rows,
            [
                ("ootr/b-2", Some(2), 6, "", true),
                ("ootr/a-1", Some(1), 6, "so close", true)
            ]
        );

        harness.service.delete_result("ootr/a-1").unwrap();
        assert_eq!(harness.service.history().unwrap().len(), 1);
        assert_eq!(harness.service.statistics().unwrap().overall.races, 1);
        assert!(harness.service.delete_result("ootr/a-1").is_err());
        harness.service.start_race("ootr/a-1").unwrap();
        assert!(
            harness.service.delete_result("ootr/a-1").is_err(),
            "a race in progress is not a result"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn statistics_are_grouped_by_category_and_goal() {
        let harness = Harness::new();
        let empty = harness.service.statistics().unwrap();
        assert_eq!(empty.overall.races, 0);
        assert!(empty.categories.is_empty() && empty.rivals.is_empty());

        race(&harness, "sm64/a-1", "16 star", ADA - 4).await;
        race(&harness, "ootr/b-2", "Blitz", ADA - 3).await;
        race(&harness, "ootr/c-3", "Standard", ADA - 2).await;
        race(&harness, "ootr/d-4", "Standard", ADA + 2).await;
        let stats = harness.service.statistics().unwrap();

        let ootr = &stats.categories[0];
        assert_eq!((ootr.summary.races, stats.categories.len()), (3, 2));
        assert_eq!(ootr.summary.best_time_ms, Some(ADA - 3));
        let standard = &ootr.goals[0];
        assert_eq!((&*standard.name, ootr.goals.len()), ("Standard", 2));
        assert_eq!(standard.summary.average_time_ms, Some(ADA));
        assert_eq!(standard.summary.average_place, Some(1.5));
        assert_eq!(standard.summary.average_beaten, Some(0.9));

        let ada = stats.rivals.iter().find(|r| r.profile.name == "Ada");
        let ada = ada.unwrap();
        assert_eq!((ada.wins, ada.losses, ada.ties), (3, 1, 0));
    }
}
