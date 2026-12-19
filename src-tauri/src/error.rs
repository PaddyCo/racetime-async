use serde::Serialize;
use ts_rs::TS;

/// What the UI needs to react to; everything else is just a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ErrorKind {
    /// Requests are stopped until the user asks to try again.
    Blocked,
    /// The user has to connect to Twitch, again or for the first time.
    TwitchDisconnected,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct CommandError {
    pub kind: ErrorKind,
    pub message: String,
}

pub type Result<T> = std::result::Result<T, CommandError>;

impl CommandError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            kind: ErrorKind::Other,
            message: message.into(),
        }
    }
}

impl From<racetime_client::Error> for CommandError {
    fn from(error: racetime_client::Error) -> Self {
        Self {
            kind: match error {
                racetime_client::Error::Blocked => ErrorKind::Blocked,
                _ => ErrorKind::Other,
            },
            message: error.to_string(),
        }
    }
}

impl From<twitch_client::Error> for CommandError {
    fn from(error: twitch_client::Error) -> Self {
        Self {
            kind: match error {
                twitch_client::Error::NotConnected => ErrorKind::TwitchDisconnected,
                _ => ErrorKind::Other,
            },
            message: error.to_string(),
        }
    }
}

impl From<racetime_async_store::Error> for CommandError {
    fn from(error: racetime_async_store::Error) -> Self {
        Self::new(error.to_string())
    }
}
