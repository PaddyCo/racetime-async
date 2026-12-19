/// How long Finish and Forfeit can be taken back.
pub const UNDO_WINDOW_MS: i64 = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Finished,
    Forfeited,
}

/// Your result, with the race time at which you clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YourResult {
    pub outcome: Outcome,
    pub ms: i64,
}

/// Proof that your race is over, which is what unlocks the other results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Completed(YourResult);

impl Completed {
    pub fn result(self) -> YourResult {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Counting down or racing, depending on the clock.
    Running,
    /// You clicked Finish or Forfeit and can still undo it.
    Pending(YourResult),
    Complete(Completed),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SessionError {
    #[error("the race has not started yet")]
    NotStarted,
    #[error("the race has already started")]
    AlreadyStarted,
    #[error("you are no longer racing")]
    NotRacing,
    #[error("it is too late to undo")]
    TooLate,
}

/// Your run of one race. All times come from outside, so a session can be
/// saved and picked up again at any moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session {
    started_at: i64,
    phase: Phase,
}

impl Session {
    pub fn start(now: i64, countdown_ms: i64) -> Self {
        Self {
            started_at: now + countdown_ms,
            phase: Phase::Running,
        }
    }

    /// Rebuild a saved session. `result` pairs your result with whether it is
    /// final.
    pub fn restore(started_at: i64, result: Option<(YourResult, bool)>) -> Self {
        Self {
            started_at,
            phase: match result {
                None => Phase::Running,
                Some((result, false)) => Phase::Pending(result),
                Some((result, true)) => Phase::Complete(Completed(result)),
            },
        }
    }

    /// When the countdown reaches zero.
    pub fn started_at(&self) -> i64 {
        self.started_at
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Negative during the countdown.
    pub fn elapsed(&self, now: i64) -> i64 {
        now - self.started_at
    }

    /// Time left to undo; zero when there is nothing to undo.
    pub fn undo_left(&self, now: i64) -> i64 {
        match self.phase {
            Phase::Pending(result) => (result.ms + UNDO_WINDOW_MS - self.elapsed(now)).max(0),
            _ => 0,
        }
    }

    /// Make a pending result final once it can no longer be undone. Returns
    /// whether anything changed.
    pub fn settle(&mut self, now: i64) -> bool {
        match self.phase {
            Phase::Pending(result) if self.undo_left(now) == 0 => {
                self.phase = Phase::Complete(Completed(result));
                true
            }
            _ => false,
        }
    }

    pub fn end(&mut self, outcome: Outcome, now: i64) -> Result<(), SessionError> {
        if self.phase != Phase::Running {
            return Err(SessionError::NotRacing);
        }
        let ms = self.elapsed(now);
        if ms < 0 {
            return Err(SessionError::NotStarted);
        }
        self.phase = Phase::Pending(YourResult { outcome, ms });
        Ok(())
    }

    pub fn undo(&mut self, now: i64) -> Result<(), SessionError> {
        if self.undo_left(now) == 0 {
            return Err(SessionError::TooLate);
        }
        self.phase = Phase::Running;
        Ok(())
    }

    /// Whether the session may be dropped without leaving a result.
    pub fn check_cancel(&self, now: i64) -> Result<(), SessionError> {
        if self.elapsed(now) >= 0 {
            return Err(SessionError::AlreadyStarted);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: i64 = 15_000;

    fn running() -> Session {
        Session::start(0, START)
    }

    #[test]
    fn counts_down_then_up() {
        let session = running();
        assert_eq!(session.elapsed(0), -15_000);
        assert_eq!(session.elapsed(START + 1), 1);
    }

    #[test]
    fn only_the_countdown_can_be_cancelled() {
        let mut session = running();
        assert_eq!(session.check_cancel(START - 1), Ok(()));
        assert_eq!(
            session.end(Outcome::Finished, START - 1),
            Err(SessionError::NotStarted)
        );
        assert_eq!(
            session.check_cancel(START),
            Err(SessionError::AlreadyStarted)
        );
    }

    #[test]
    fn the_click_decides_the_time() {
        let mut session = running();
        session.end(Outcome::Finished, START + 1000).unwrap();
        assert!(!session.settle(START + 1000 + UNDO_WINDOW_MS - 1));
        assert!(session.settle(START + 1000 + UNDO_WINDOW_MS));
        let Phase::Complete(completed) = session.phase() else {
            panic!("not complete");
        };
        assert_eq!(
            completed.result(),
            YourResult {
                outcome: Outcome::Finished,
                ms: 1000
            }
        );
        assert_eq!(
            session.end(Outcome::Forfeited, START + 9000),
            Err(SessionError::NotRacing)
        );
    }

    #[test]
    fn undo_works_only_inside_its_window() {
        let mut session = running();
        assert_eq!(session.undo(START), Err(SessionError::TooLate));
        session.end(Outcome::Forfeited, START).unwrap();
        session.undo(START + UNDO_WINDOW_MS - 1).unwrap();
        assert_eq!(session.phase(), Phase::Running);

        session.end(Outcome::Forfeited, START).unwrap();
        assert_eq!(
            session.undo(START + UNDO_WINDOW_MS),
            Err(SessionError::TooLate)
        );
    }
}
