use url::form_urlencoded::byte_serialize;

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Endpoint {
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
