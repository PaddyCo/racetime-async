use std::time::Duration;

pub type Result<T> = std::result::Result<T, Error>;

/// Messages are shown to the user, so they never quote response content: it
/// could reveal race results.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("racetime.gg is refusing requests from this app, so it has stopped sending them")]
    Blocked,
    #[error("racetime.gg asked us to slow down; try again in {} seconds", retry_after.as_secs().max(1))]
    RateLimited { retry_after: Duration },
    #[error("could not reach racetime.gg")]
    Network,
    #[error("not found on racetime.gg")]
    NotFound,
    #[error("racetime.gg answered with unexpected status {0}")]
    Status(u16),
    #[error("could not understand racetime.gg's {what} (line {line}, column {column})")]
    Malformed {
        what: &'static str,
        line: usize,
        column: usize,
    },
    #[error("that is not a valid racetime.gg name")]
    InvalidName,
}
