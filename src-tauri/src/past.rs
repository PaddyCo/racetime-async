//! Your finished races: history and statistics. Everything is calculated from
//! the stored races when asked for, so it can never go out of date.

use std::{collections::HashMap, path::Path};

use racetime_async_core::{Outcome, PastRace, Rating, YourResult, rivals};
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
    /// Missing if the race was not rated.
    pub score: Option<ScoreChange>,
    pub entered: bool,
    pub notes: String,
}

/// What a race did to your estimated score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ScoreChange {
    pub before: i64,
    pub after: i64,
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
    /// Your score after each rated race, oldest first.
    pub scores: Vec<ScorePoint>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScorePoint {
    /// `<category>/<race>`
    pub race: String,
    pub done_at: i64,
    pub score: i64,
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
    score: Option<ScoreChange>,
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

    fn point(&self) -> Option<ScorePoint> {
        Some(ScorePoint {
            race: self.race.name.clone(),
            done_at: self.done_at(),
            score: self.score?.after,
        })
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
                score: past.score,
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
                        scores: races.iter().filter_map(|past| past.point()).collect(),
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

    pub(crate) fn score_change(&self, name: &str) -> Result<Option<ScoreChange>> {
        let past = self.past_races()?;
        Ok(past
            .iter()
            .find(|past| past.race.name == name)
            .and_then(|past| past.score))
    }

    pub fn export(&self, path: &Path) -> Result<()> {
        Ok(self.store().export(path)?)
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
                Ok(Past {
                    race,
                    record,
                    score: None,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        past.sort_by_key(Past::done_at);
        rate(&mut past);
        Ok(past)
    }
}

/// Work out your score after each race, oldest first. Every goal has its own.
fn rate(past: &mut [Past]) {
    let mut ratings: HashMap<(String, String), Rating> = HashMap::new();
    for past in past {
        if past.race.custom_goal {
            continue;
        }
        let key = (past.race.category_slug().to_owned(), past.race.goal.clone());
        let rating = ratings.entry(key).or_default();
        let before = rating.score();
        *rating = rating.after(&past.view());
        past.score = Some(ScoreChange {
            before,
            after: rating.score(),
        });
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
    use racetime_async_core::{Outcome, UNDO_WINDOW_MS};
    use racetime_async_store::Store;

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

    #[tokio::test(start_paused = true)]
    async fn scores_follow_each_goal_separately() {
        let harness = Harness::new();
        race(&harness, "ootr/a-1", "Standard", 1).await;
        race(&harness, "ootr/b-2", "Blitz", 1).await;
        race(&harness, "ootr/c-3", "Standard", ADA * 10).await;

        let history = harness.service.history().unwrap();
        let scores: Vec<_> = history.iter().rev().map(|e| e.score.unwrap()).collect();
        assert_eq!((scores[0].before, scores[1].before), (833, 833));
        assert!(scores[0].after > 833);
        assert_eq!(scores[2].before, scores[0].after);

        let state = harness.service.race_state("ootr/c-3").unwrap().unwrap();
        assert_eq!(state.score, Some(scores[2]));
        let stats = harness.service.statistics().unwrap();
        let points = &stats.categories[0].goals[0].scores;
        assert_eq!(
            points.iter().map(|p| p.score).collect::<Vec<_>>(),
            [scores[0].after, scores[2].after]
        );

        // Without the first race, the last one starts from scratch.
        harness.service.delete_result("ootr/a-1").unwrap();
        let last = harness.service.history().unwrap()[0].score.unwrap();
        assert_eq!(last.before, 833);
    }

    #[tokio::test(start_paused = true)]
    async fn custom_goals_are_not_rated() {
        let harness = Harness::new();
        let detail = DETAIL.replace(r#""custom": false"#, r#""custom": true"#);
        harness.serve("/ootr/calm-boo-1234/data", &detail);
        let name = "ootr/calm-boo-1234";
        harness.service.open_race(name).await.unwrap();
        harness.service.enter_time(name, 1).unwrap();
        harness.advance(UNDO_WINDOW_MS);
        let state = harness.service.race_state(name).unwrap().unwrap();
        assert_eq!(state.score, None);
        assert!(
            harness.service.statistics().unwrap().categories[0].goals[0]
                .scores
                .is_empty()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_database_from_milestone_3_keeps_its_races() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sqlite");
        let old = rusqlite::Connection::open(&path).unwrap();
        old.execute_batch(include_str!("../../fixtures/database-m3.sql"))
            .unwrap();
        drop(old);

        let harness = Harness::with_store(Store::open(&path).unwrap());
        let history = harness.service.history().unwrap();
        let rows: Vec<_> = history
            .iter()
            .map(|e| (&*e.name, e.time_ms, e.place, e.entered, &*e.notes))
            .collect();
        assert_eq!(
            rows,
            [
                ("ootr/tiny-fez-2222", None, None, false, ""),
                ("ootr/calm-boo-1234", Some(7_000_000), Some(2), false, ""),
            ]
        );
        assert!(history.iter().all(|entry| entry.score.is_some()));

        let running = "ootr/odd-cid-3333";
        let active = harness.service.active_race().unwrap();
        assert_eq!(active.as_deref(), Some(running));
        harness.service.pause_race(running).unwrap();
        harness.service.resume_race(running).unwrap();
        harness
            .service
            .end_race(running, Outcome::Forfeited)
            .unwrap();
        harness.advance(UNDO_WINDOW_MS);
        harness.service.race_state(running).unwrap();
        assert_eq!(harness.service.statistics().unwrap().overall.races, 3);
        assert!(harness.requests().is_empty());
    }
}
