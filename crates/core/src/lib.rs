//! Domain logic: feed, placement, rating and statistics. No I/O belongs here.

mod field;
mod session;

pub use field::{Entrant, FeedEvent, Field, RacerResult, Standing, Status};
pub use session::{Completed, Outcome, Phase, Session, SessionError, UNDO_WINDOW_MS, YourResult};
