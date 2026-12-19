//! Client for Twitch's official API: sign in, and find past broadcasts (VODs).

mod client;
mod tokens;
mod transport;
mod video;

pub use client::{Client, Login, MAX_LOGINS};
pub use transport::{HttpTransport, Request, Response, Service, Transport, TransportError};
pub use video::{VodLink, login_from_channel};

/// Identifies this app to Twitch. Public by design, there is no secret. If it
/// is empty, the app works as if there were no Twitch support.
pub const CLIENT_ID: &str = "lu5c7hn1i9g33mxha0fat8p5d8wbt4";

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// Never signed in, or Twitch no longer accepts the sign-in.
    #[error("not connected to Twitch")]
    NotConnected,
    #[error("the code was declined or has expired")]
    LoginFailed,
    #[error("Twitch asked us to slow down; try again in a minute")]
    RateLimited,
    #[error("could not reach Twitch")]
    Network,
    #[error("Twitch answered with unexpected status {0}")]
    Status(u16),
    #[error("could not understand Twitch's answer")]
    Malformed,
    #[error("the Twitch sign-in could not be saved: {0}")]
    File(String),
}
