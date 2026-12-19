//! Client for the racetime.gg public API.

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
