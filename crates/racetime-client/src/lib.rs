//! Client for the racetime.gg public API.
//!
//! [`Client`] is the only way to reach racetime.gg, and it paces every request.

mod client;
mod endpoint;
mod error;
mod log;
mod model;
mod popularity;
mod transport;

pub use client::{Client, MAX_ATTEMPTS, MIN_INTERVAL};
pub use endpoint::{Endpoint, race_name_from_link};
pub use error::{Error, Result};
pub use log::{LogEvent, LogEventKind, parse_log};
pub use model::{
    Categories, CategoryDetail, CategorySummary, Entrant, EntrantStatus, Goal, RaceDetail,
    RacePage, RaceStatus, RaceSummary, User, UserSearch, parse,
};
pub use popularity::parse_popularity;
pub use transport::{HttpTransport, Response, Transport, TransportError};

/// Sent with every request so racetime.gg's admins can see what is calling
/// them and where to report problems.
pub const USER_AGENT: &str = concat!(
    "racetime-async/",
    env!("CARGO_PKG_VERSION"),
    " (+",
    env!("CARGO_PKG_REPOSITORY"),
    ")"
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_agent_names_app_version_and_repository() {
        assert_eq!(
            USER_AGENT,
            format!(
                "racetime-async/{} (+https://github.com/PaddyCo/racetime-async)",
                env!("CARGO_PKG_VERSION")
            )
        );
    }
}
