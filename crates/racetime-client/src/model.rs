//! The parts of racetime.gg's responses we use. Unknown fields are ignored.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, de::DeserializeOwned, de::Error as _};

use crate::{Error, Result};

/// Parse a response body. `what` names it in the error message.
pub fn parse<T: DeserializeOwned>(what: &'static str, body: &str) -> Result<T> {
    // serde's own message can quote the offending value, so it is dropped.
    serde_json::from_str(body).map_err(|error| Error::Malformed {
        what,
        line: error.line(),
        column: error.column(),
    })
}

#[derive(Debug, Clone, Deserialize)]
pub struct Categories {
    pub categories: Vec<CategorySummary>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CategorySummary {
    pub name: String,
    pub short_name: String,
    pub slug: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CategoryDetail {
    pub goals: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UserSearch {
    pub results: Vec<User>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct User {
    pub id: String,
    /// Name with discriminator, as used in the race log.
    pub full_name: String,
    pub name: String,
    #[serde(default)]
    pub discriminator: Option<String>,
    #[serde(default)]
    pub pronouns: Option<String>,
    /// Image address.
    #[serde(default)]
    pub avatar: Option<String>,
    /// Address of their channel.
    #[serde(default)]
    pub twitch_channel: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RacePage {
    pub num_pages: u32,
    pub races: Vec<RaceSummary>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RaceSummary {
    /// `<category>/<race>`
    pub name: String,
    #[serde(deserialize_with = "status_value")]
    pub status: RaceStatus,
    pub goal: Goal,
    #[serde(default)]
    pub info: Option<String>,
    pub entrants_count: u32,
    pub started_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RaceDetail {
    pub name: String,
    pub category: CategorySummary,
    #[serde(deserialize_with = "status_value")]
    pub status: RaceStatus,
    pub goal: Goal,
    #[serde(default)]
    pub info: Option<String>,
    #[serde(default)]
    pub team_race: bool,
    #[serde(default, deserialize_with = "duration_ms")]
    pub start_delay: Option<i64>,
    pub started_at: Option<DateTime<Utc>>,
    /// Sorted by result, so the order itself is a spoiler.
    pub entrants: Vec<Entrant>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Goal {
    pub name: String,
    pub custom: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Entrant {
    /// Missing when the account was deleted.
    pub user: Option<User>,
    #[serde(deserialize_with = "status_value")]
    pub status: EntrantStatus,
    /// Milliseconds.
    #[serde(default, deserialize_with = "duration_ms")]
    pub finish_time: Option<i64>,
    /// Leaderboard score when entering the race.
    #[serde(default)]
    pub score: Option<i64>,
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RaceStatus {
    Open,
    Invitational,
    Pending,
    InProgress,
    Finished,
    Cancelled,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntrantStatus {
    Done,
    Dnf,
    Dq,
    /// Never took part, or the race is not over.
    #[serde(other)]
    Other,
}

/// Statuses arrive as `{"value": "...", "verbose_value": "...", ...}`.
fn status_value<'de, D, T>(deserializer: D) -> std::result::Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    #[derive(Deserialize)]
    struct Status<T> {
        value: T,
    }
    Ok(Status::deserialize(deserializer)?.value)
}

fn duration_ms<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<i64>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(|text| parse_duration(&text).ok_or_else(|| D::Error::custom("invalid duration")))
        .transpose()
}

/// Parse racetime's ISO 8601 durations, e.g. `P0DT02H36M02.918163S`, into
/// milliseconds.
fn parse_duration(text: &str) -> Option<i64> {
    let (days, time) = text.strip_prefix('P')?.split_once("DT")?;
    let (hours, time) = time.split_once('H')?;
    let (minutes, time) = time.split_once('M')?;
    let seconds = time.strip_suffix('S')?;
    let (seconds, fraction) = seconds.split_once('.').unwrap_or((seconds, "0"));

    let number = |digits: &str| -> Option<i64> {
        let valid = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
        valid.then(|| digits.parse().ok()).flatten()
    };
    number(fraction)?;
    let millis = number(&format!("{fraction:0<3}")[..3])?;
    number(days)?
        .checked_mul(24)?
        .checked_add(number(hours)?)?
        .checked_mul(60)?
        .checked_add(number(minutes)?)?
        .checked_mul(60)?
        .checked_add(number(seconds)?)?
        .checked_mul(1000)?
        .checked_add(millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_durations() {
        assert_eq!(parse_duration("P0DT02H36M02.918163S"), Some(9_362_918));
        assert_eq!(parse_duration("P1DT00H00M00S"), Some(86_400_000));
        assert_eq!(parse_duration("P0DT00H00M00.5S"), Some(500));
        for bad in [
            "",
            "P",
            "PT5S",
            "-P0DT00H00M05S",
            "P0DT00H00M-5S",
            "P0DT00H00M.S",
        ] {
            assert_eq!(parse_duration(bad), None, "{bad}");
        }
    }

    #[test]
    fn parses_race_with_dnf_and_deleted_user() {
        let race: RaceDetail = parse("race", include_str!("../../../fixtures/race.json")).unwrap();
        assert_eq!(race.name, "ootr/calm-boo-1234");
        assert_eq!(race.status, RaceStatus::Finished);
        assert_eq!(race.start_delay, Some(25_000));
        assert_eq!(race.entrants[0].finish_time, Some(6_984_836));
        let dnf = race
            .entrants
            .iter()
            .find(|e| e.status == EntrantStatus::Dnf);
        assert_eq!(dnf.unwrap().finish_time, None);
        assert!(race.entrants.iter().any(|e| e.user.is_none()));
    }

    #[test]
    fn parses_lists() {
        let page: RacePage =
            parse("race list", include_str!("../../../fixtures/races.json")).unwrap();
        assert_eq!((page.num_pages, page.races.len()), (2, 4));
        let found: UserSearch =
            parse("search", include_str!("../../../fixtures/users.json")).unwrap();
        assert_eq!(found.results[0].full_name, "Ada#0001");
        let all: Categories = parse(
            "categories",
            include_str!("../../../fixtures/categories.json"),
        )
        .unwrap();
        assert_eq!(all.categories[0].slug, "ootr");
        let category: CategoryDetail =
            parse("category", include_str!("../../../fixtures/category.json")).unwrap();
        assert_eq!(category.goals, ["Standard Ruleset", "Triforce Blitz"]);
    }

    #[test]
    fn unknown_statuses_are_tolerated() {
        let body = r#"{"user":null,"status":{"value":"brand_new"}}"#;
        let entrant: Entrant = parse("entrant", body).unwrap();
        assert_eq!(entrant.status, EntrantStatus::Other);
    }

    #[test]
    fn errors_do_not_quote_the_response() {
        let body = r#"{"user":null,"status":{"value":"done"},"finish_time":"SECRET"}"#;
        let error = parse::<Entrant>("entrant", body).unwrap_err();
        assert!(!format!("{error} {error:?}").contains("SECRET"));
    }
}
