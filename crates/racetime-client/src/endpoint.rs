use url::form_urlencoded::byte_serialize;

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Endpoint {
    /// The HTML home page, see [`crate::parse_popularity`].
    Home,
    /// Undocumented.
    Categories,
    Category(String),
    CategoryRaces {
        category: String,
        page: u32,
    },
    UserRaces {
        user: String,
        page: u32,
    },
    UserSearch(String),
    /// `name` is `<category>/<race>`.
    Race(String),
    /// Undocumented. Plain text.
    RaceLog(String),
}

impl Endpoint {
    /// Path and query, relative to the site root. Also a stable cache key.
    pub fn path(&self) -> Result<String> {
        Ok(match self {
            Self::Home => "/".into(),
            Self::Categories => "/categories/data".into(),
            Self::Category(slug) => format!("/{}/data", segment(slug)?),
            Self::CategoryRaces { category, page } => {
                format!(
                    "/{}/races/data?per_page=100&page={page}",
                    segment(category)?
                )
            }
            Self::UserRaces { user, page } => {
                format!(
                    "/user/{}/races/data?per_page=100&page={page}",
                    segment(user)?
                )
            }
            Self::UserSearch(term) => {
                let term: String = byte_serialize(term.as_bytes()).collect();
                format!("/user/search?term={term}")
            }
            Self::Race(name) => format!("/{}/data", race_path(name)?),
            Self::RaceLog(name) => format!("/{}/log", race_path(name)?),
        })
    }
}

fn segment(value: &str) -> Result<&str> {
    let valid = !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    valid.then_some(value).ok_or(Error::InvalidName)
}

fn race_path(name: &str) -> Result<&str> {
    let (category, race) = name.split_once('/').ok_or(Error::InvalidName)?;
    segment(category)?;
    segment(race)?;
    Ok(name)
}

/// Get `<category>/<race>` from a race room's address, however much of it was
/// pasted.
pub fn race_name_from_link(link: &str) -> Option<String> {
    let link = link.trim();
    let link = link
        .strip_prefix("https://")
        .or_else(|| link.strip_prefix("http://"))
        .unwrap_or(link);
    let link = link.strip_prefix("www.").unwrap_or(link);
    let path = link.strip_prefix("racetime.gg/").unwrap_or(link);
    let path = path.split(['?', '#']).next()?;

    let mut parts = path.split('/');
    let name = format!("{}/{}", parts.next()?, parts.next()?);
    // A room has subpages such as /data and /log.
    let is_site_page = ["account", "media", "o", "static", "team", "user", "ws"]
        .iter()
        .any(|page| name.starts_with(&format!("{page}/")));
    let is_category_page = ["data", "leaderboards", "races"]
        .iter()
        .any(|page| name.ends_with(&format!("/{page}")));
    (!is_site_page && !is_category_page && race_path(&name).is_ok()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_paths() {
        let path = |endpoint: Endpoint| endpoint.path().unwrap();
        assert_eq!(path(Endpoint::Category("ootr".into())), "/ootr/data");
        assert_eq!(
            path(Endpoint::CategoryRaces {
                category: "ootr".into(),
                page: 2
            }),
            "/ootr/races/data?per_page=100&page=2"
        );
        assert_eq!(
            path(Endpoint::UserSearch("Ada L#0001".into())),
            "/user/search?term=Ada+L%230001"
        );
        assert_eq!(
            path(Endpoint::RaceLog("ootr/calm-boo-1234".into())),
            "/ootr/calm-boo-1234/log"
        );
    }

    #[test]
    fn reads_race_links() {
        for link in [
            "https://racetime.gg/ootr/calm-boo-1234",
            "  http://www.racetime.gg/ootr/calm-boo-1234/\n",
            "racetime.gg/ootr/calm-boo-1234?x=1#chat",
            "https://racetime.gg/ootr/calm-boo-1234/log",
            "ootr/calm-boo-1234",
        ] {
            let name = race_name_from_link(link);
            assert_eq!(name.as_deref(), Some("ootr/calm-boo-1234"), "{link}");
        }
        for link in [
            "",
            "calm-boo-1234",
            "https://racetime.gg/ootr",
            "https://racetime.gg/ootr/races/data",
            "https://racetime.gg/user/abc123/ada",
            "https://example.com/ootr/calm-boo-1234",
            "https://racetime.gg/",
        ] {
            assert_eq!(race_name_from_link(link), None, "{link}");
        }
    }

    #[test]
    fn rejects_names_that_would_change_the_path() {
        for name in ["", "ootr", "ootr/", "../x", "ootr/a/b", "ootr/a?b", "a b/c"] {
            assert_eq!(
                Endpoint::Race(name.into()).path(),
                Err(Error::InvalidName),
                "{name}"
            );
        }
    }
}
