//! Finding races. Nothing here may reveal how a race went.

use std::cmp::Reverse;

use racetime_client::{
    Categories, CategoryDetail, Endpoint, RacePage, RaceStatus, RaceSummary, User, UserSearch,
    parse, parse_popularity, race_name_from_link,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    error::{CommandError, Result},
    service::Service,
};

const MINUTE: i64 = 60 * 1000;
const CATEGORY_TTL: i64 = 24 * 60 * MINUTE;
const LIST_TTL: i64 = 5 * MINUTE;

/// Most pages one search may read before the user has to ask for more.
const MAX_PAGES: u32 = 5;
/// Stop reading pages once this many races match.
const ENOUGH: usize = 25;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Category {
    pub slug: String,
    pub name: String,
    pub short_name: String,
    pub starred: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Racer {
    pub id: String,
    /// Includes the discriminator, e.g. `Ada#0001`.
    pub name: String,
}

impl From<User> for Racer {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            name: user.full_name,
        }
    }
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RaceQuery {
    pub category: String,
    pub min_entrants: Option<u32>,
    pub racer_id: Option<String>,
    pub goal: Option<String>,
    /// Words that must all appear in the goal, race name or info.
    pub text: Option<String>,
    /// Page to start from: 1, or `nextPage` of the previous results.
    pub page: u32,
}

/// A race as listed. Deliberately has no field that could hold a result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RacePreview {
    /// `<category>/<race>`
    pub name: String,
    pub goal: String,
    pub info: String,
    pub entrants_count: u32,
    pub started_at: i64,
    /// You have already done this race.
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RaceResults {
    pub races: Vec<RacePreview>,
    /// Set when there are more races to search through.
    pub next_page: Option<u32>,
}

impl Service {
    /// All categories, most raced first.
    pub async fn categories(&self) -> Result<Vec<Category>> {
        let body = self.fetch(&Endpoint::Categories, CATEGORY_TTL).await?;
        let list: Categories = parse("category list", &body)?;
        let raced = parse_popularity(&self.home_page().await?);
        let starred = self.store().starred_categories()?;
        let mut categories: Vec<_> = list
            .categories
            .into_iter()
            .map(|category| Category {
                starred: starred.contains(&category.slug),
                slug: category.slug,
                name: category.name,
                short_name: category.short_name,
            })
            .collect();
        // The sort is stable, so the rest stays alphabetical.
        categories.sort_by_key(|c| Reverse(raced.get(&c.slug).copied().unwrap_or(0)));
        Ok(categories)
    }

    /// The home page, only used to order categories. That is not worth any
    /// trouble: after a failure we make do with what we have for a day.
    async fn home_page(&self) -> Result<String> {
        let key = Endpoint::Home.path()?;
        let cached = self.store().cached_response(&key)?;
        if let Some(cached) = &cached
            && (0..CATEGORY_TTL).contains(&(self.now() - cached.fetched_at))
        {
            return Ok(cached.body.clone());
        }
        let page = match self.client.fetch(&Endpoint::Home).await {
            Ok(page) => page.to_string(),
            Err(_) => cached.map(|cached| cached.body).unwrap_or_default(),
        };
        self.store().cache_response(&key, &page, self.now())?;
        Ok(page)
    }

    pub fn star_category(&self, slug: &str, starred: bool) -> Result<()> {
        Ok(self.store().star_category(slug, starred)?)
    }

    pub async fn goals(&self, category: String) -> Result<Vec<String>> {
        let body = self
            .fetch(&Endpoint::Category(category), CATEGORY_TTL)
            .await?;
        let detail: CategoryDetail = parse("category", &body)?;
        Ok(detail.goals)
    }

    pub async fn search_racers(&self, term: &str) -> Result<Vec<Racer>> {
        let term = term.trim();
        if term.is_empty() {
            return Ok(Vec::new());
        }
        let body = self
            .fetch(&Endpoint::UserSearch(term.to_owned()), LIST_TTL)
            .await?;
        let search: UserSearch = parse("racer search", &body)?;
        Ok(search.results.into_iter().map(Racer::from).collect())
    }

    pub async fn find_races(&self, query: &RaceQuery) -> Result<RaceResults> {
        let done = self.store().completed_races()?;
        let mut races = Vec::new();
        let first = query.page.max(1);
        let mut next_page = None;

        for page in first..first.saturating_add(MAX_PAGES) {
            let endpoint = match &query.racer_id {
                Some(user) => Endpoint::UserRaces {
                    user: user.clone(),
                    page,
                },
                None => Endpoint::CategoryRaces {
                    category: query.category.clone(),
                    page,
                },
            };
            let body = self.fetch(&endpoint, LIST_TTL).await?;
            let list: RacePage = parse("race list", &body)?;
            races.extend(list.races.into_iter().filter_map(|race| {
                let done = done.contains(&race.name);
                preview(race, query, done)
            }));
            next_page = (page < list.num_pages).then_some(page + 1);
            if next_page.is_none() || races.len() >= ENOUGH {
                break;
            }
        }
        // racetime.gg sorts by when races ended, which hints at their length.
        races.sort_by_key(|race| Reverse(race.started_at));
        races.dedup_by(|a, b| a.name == b.name);
        Ok(RaceResults { races, next_page })
    }
}

/// The race a pasted link points to, as `<category>/<race>`.
pub fn race_from_link(link: &str) -> Result<String> {
    race_name_from_link(link)
        .ok_or_else(|| CommandError::new("That is not a link to a racetime.gg race."))
}

fn preview(race: RaceSummary, query: &RaceQuery, done: bool) -> Option<RacePreview> {
    let (category, _) = race.name.split_once('/')?;
    let matches = race.status == RaceStatus::Finished
        && category == query.category
        && race.entrants_count >= query.min_entrants.unwrap_or(0)
        && query.goal.as_ref().is_none_or(|g| *g == race.goal.name)
        && contains_words(&race, query.text.as_deref().unwrap_or_default());
    if !matches {
        return None;
    }
    Some(RacePreview {
        started_at: race.started_at?.timestamp_millis(),
        name: race.name,
        goal: race.goal.name,
        info: race.info.unwrap_or_default(),
        entrants_count: race.entrants_count,
        done,
    })
}

fn contains_words(race: &RaceSummary, words: &str) -> bool {
    let info = race.info.as_deref().unwrap_or_default();
    let text = format!("{}\n{}\n{info}", race.goal.name, race.name).to_lowercase();
    words
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::testing::Harness;

    const PAGE_1: &str = "/ootr/races/data?per_page=100&page=1";
    const PAGE_2: &str = "/ootr/races/data?per_page=100&page=2";

    fn query() -> RaceQuery {
        RaceQuery {
            category: "ootr".into(),
            min_entrants: None,
            racer_id: None,
            goal: None,
            text: None,
            page: 1,
        }
    }

    fn names(results: &RaceResults) -> Vec<&str> {
        results.races.iter().map(|r| r.name.as_str()).collect()
    }

    fn harness() -> Harness {
        let harness = Harness::new();
        harness.serve(PAGE_1, include_str!("../../fixtures/races.json"));
        harness.serve(PAGE_2, r#"{"num_pages": 2, "races": []}"#);
        harness
    }

    #[tokio::test(start_paused = true)]
    async fn filters_by_entrants_and_goal() {
        let harness = harness();
        let all = harness.service.find_races(&query()).await.unwrap();
        assert_eq!(
            names(&all),
            [
                "ootr/calm-boo-1234",
                "ootr/tiny-fez-2222",
                "ootr/odd-cid-3333"
            ],
            "cancelled races are left out"
        );

        let big = RaceQuery {
            min_entrants: Some(5),
            ..query()
        };
        let found = harness.service.find_races(&big).await.unwrap();
        assert_eq!(names(&found), ["ootr/calm-boo-1234", "ootr/odd-cid-3333"]);

        let blitz = RaceQuery {
            goal: Some("Triforce Blitz".into()),
            ..query()
        };
        let found = harness.service.find_races(&blitz).await.unwrap();
        assert_eq!(names(&found), ["ootr/odd-cid-3333"]);
    }

    #[tokio::test(start_paused = true)]
    async fn filters_by_words_in_title_and_info() {
        let harness = harness();
        for (text, expected) in [
            ("triforce", vec!["ootr/odd-cid-3333"]),
            ("SEED/1234 blitz", vec!["ootr/odd-cid-3333"]),
            ("tiny-fez", vec!["ootr/tiny-fez-2222"]),
            ("triforce tiny-fez", vec![]),
        ] {
            let by_text = RaceQuery {
                text: Some(text.into()),
                ..query()
            };
            let found = harness.service.find_races(&by_text).await.unwrap();
            assert_eq!(names(&found), expected, "{text}");
        }
        let blank = RaceQuery {
            text: Some("  ".into()),
            ..query()
        };
        let found = harness.service.find_races(&blank).await.unwrap();
        assert_eq!(found.races.len(), 3);
    }

    #[tokio::test(start_paused = true)]
    async fn racer_search_keeps_only_the_chosen_category() {
        let harness = Harness::new();
        let body = include_str!("../../fixtures/races.json")
            .replace("ootr/tiny-fez", "sm64/tiny-fez")
            .replace(r#""num_pages": 2"#, r#""num_pages": 1"#);
        harness.serve("/user/ada1/races/data?per_page=100&page=1", &body);
        let by_racer = RaceQuery {
            racer_id: Some("ada1".into()),
            min_entrants: Some(5),
            ..query()
        };
        let found = harness.service.find_races(&by_racer).await.unwrap();
        assert_eq!(names(&found), ["ootr/calm-boo-1234", "ootr/odd-cid-3333"]);
        assert_eq!(found.next_page, None);
    }

    #[tokio::test(start_paused = true)]
    async fn repeated_search_uses_the_cache_until_it_is_stale() {
        let harness = harness();
        harness.service.find_races(&query()).await.unwrap();
        harness.service.find_races(&query()).await.unwrap();
        assert_eq!(harness.requests().len(), 2);

        harness.advance(LIST_TTL);
        harness.service.find_races(&query()).await.unwrap();
        assert_eq!(harness.requests().len(), 4);
    }

    #[tokio::test(start_paused = true)]
    async fn reads_a_limited_number_of_pages() {
        let harness = Harness::new();
        for page in 1..=9 {
            harness.serve(
                &format!("/ootr/races/data?per_page=100&page={page}"),
                r#"{"num_pages": 9, "races": []}"#,
            );
        }
        let found = harness.service.find_races(&query()).await.unwrap();
        assert_eq!(harness.requests().len(), MAX_PAGES as usize);
        assert_eq!(found.next_page, Some(6));

        let more = RaceQuery { page: 6, ..query() };
        let found = harness.service.find_races(&more).await.unwrap();
        assert_eq!(found.next_page, None);
    }

    #[tokio::test(start_paused = true)]
    async fn previews_contain_no_results() {
        let harness = harness();
        let found = harness.service.find_races(&query()).await.unwrap();
        assert_eq!(
            serde_json::to_value(&found.races[0]).unwrap(),
            json!({
                "name": "ootr/calm-boo-1234",
                "goal": "Standard Ruleset",
                "info": "Hash: Bow Saw Map\nhttps://example.com/seed/1234",
                "entrantsCount": 5,
                "startedAt": 1_797_645_842_161_i64,
                "done": false,
            })
        );
    }

    #[tokio::test(start_paused = true)]
    async fn old_categories_are_better_than_none() {
        let harness = Harness::new();
        harness.serve(
            "/categories/data",
            include_str!("../../fixtures/categories.json"),
        );
        assert_eq!(harness.service.categories().await.unwrap().len(), 2);
        harness.advance(CATEGORY_TTL);
        harness.stop_serving("/categories/data");
        assert_eq!(harness.service.categories().await.unwrap().len(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn categories_are_sorted_by_races_and_know_their_star() {
        let harness = Harness::new();
        harness.serve(
            "/categories/data",
            include_str!("../../fixtures/categories.json"),
        );
        harness.serve("/", include_str!("../../fixtures/home.html"));
        harness.service.star_category("ootr", true).unwrap();
        let categories = harness.service.categories().await.unwrap();
        let summary: Vec<_> = categories.iter().map(|c| (&*c.slug, c.starred)).collect();
        assert_eq!(summary, [("sm64", false), ("ootr", true)]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_failing_home_page_is_left_alone_for_a_day() {
        let harness = Harness::new();
        harness.serve(
            "/categories/data",
            include_str!("../../fixtures/categories.json"),
        );
        for _ in 0..3 {
            let categories = harness.service.categories().await.unwrap();
            assert_eq!(categories[0].slug, "ootr", "keeps the original order");
        }
        assert_eq!(harness.requests(), ["/categories/data", "/"]);
    }

    #[tokio::test(start_paused = true)]
    async fn empty_racer_search_sends_nothing() {
        let harness = Harness::new();
        assert!(
            harness
                .service
                .search_racers("  ")
                .await
                .unwrap()
                .is_empty()
        );
        assert!(harness.requests().is_empty());
    }
}
