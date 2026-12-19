//! Domain logic: feed, placement, rating and statistics. No I/O belongs here.

mod field;
mod rating;
mod session;
mod stats;

pub use field::{Entrant, FeedEvent, Field, Profile, RacerResult, Standing, Status};
pub use rating::Rating;
pub use session::{
    Completed, Outcome, Phase, RESUME_COUNTDOWN_MS, SavedSession, Session, SessionError,
    UNDO_WINDOW_MS, YourResult,
};
pub use stats::{PastRace, Placement, Rival, Summary, rivals};
