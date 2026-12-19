/// How long Finish and Forfeit can be taken back.
pub const UNDO_WINDOW_MS: i64 = 5_000;
/// Countdown before the race continues after a pause.
pub const RESUME_COUNTDOWN_MS: i64 = 3_000;
/// Longest time that can be typed in: 1000 hours.
const MAX_ENTERED_MS: i64 = 1_000 * 60 * 60 * 1_000;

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
    #[error("the race is paused")]
    Paused,
    #[error("the race is not paused")]
    NotPaused,
    #[error("that is not a possible time")]
    InvalidTime,
    #[error("it is too late to undo")]
    TooLate,
}

/// Everything there is to save about a [`Session`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedSession {
    pub started_at: i64,
    pub result: Option<YourResult>,
    pub complete: bool,
    pub paused_ms: Option<i64>,
    pub resumed_ms: Option<i64>,
    pub entered: bool,
}

/// Your run of one race. All times come from outside, so a session can be
/// saved and picked up again at any moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session {
    /// When the race clock was, or will be, at zero. Moves with every pause.
    started_at: i64,
    phase: Phase,
    paused_ms: Option<i64>,
    /// Where the clock waits during the countdown after a pause.
    resumed_ms: Option<i64>,
    entered: bool,
}

impl Session {
    pub fn start(now: i64, countdown_ms: i64) -> Self {
        Self {
            started_at: now + countdown_ms,
            phase: Phase::Running,
            paused_ms: None,
            resumed_ms: None,
            entered: false,
        }
    }

    /// A race you timed yourself. Can be undone like any other result.
    pub fn enter(now: i64, ms: i64) -> Result<Self, SessionError> {
        if !(1..=MAX_ENTERED_MS).contains(&ms) {
            return Err(SessionError::InvalidTime);
        }
        Ok(Self {
            phase: Phase::Pending(YourResult {
                outcome: Outcome::Finished,
                ms,
            }),
            entered: true,
            ..Self::start(now, -ms)
        })
    }

    pub fn restore(saved: SavedSession) -> Self {
        Self {
            started_at: saved.started_at,
            phase: match saved.result {
                None => Phase::Running,
                Some(result) if saved.complete => Phase::Complete(Completed(result)),
                Some(result) => Phase::Pending(result),
            },
            paused_ms: saved.paused_ms,
            resumed_ms: saved.resumed_ms,
            entered: saved.entered,
        }
    }

    pub fn save(&self) -> SavedSession {
        let (result, complete) = match self.phase {
            Phase::Running => (None, false),
            Phase::Pending(result) => (Some(result), false),
            Phase::Complete(completed) => (Some(completed.result()), true),
        };
        SavedSession {
            started_at: self.started_at,
            result,
            complete,
            paused_ms: self.paused_ms,
            resumed_ms: self.resumed_ms,
            entered: self.entered,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn is_paused(&self) -> bool {
        self.paused_ms.is_some()
    }

    /// Whether the time was typed in.
    pub fn is_entered(&self) -> bool {
        self.entered
    }

    /// The race clock. Negative during the countdown; stands still during a
    /// pause and the countdown after it, and never runs backwards.
    pub fn elapsed(&self, now: i64) -> i64 {
        let running = self.clock(now);
        self.paused_ms
            .unwrap_or_else(|| self.resumed_ms.map_or(running, |ms| running.max(ms)))
    }

    /// Like [`Self::elapsed`], but never stands still.
    fn clock(&self, now: i64) -> i64 {
        now - self.started_at
    }

    /// What is left of the countdown after a pause.
    pub fn resume_left(&self, now: i64) -> i64 {
        match (self.paused_ms, self.resumed_ms) {
            (None, Some(ms)) => (ms - self.clock(now)).max(0),
            _ => 0,
        }
    }

    pub fn pause(&mut self, now: i64) -> Result<(), SessionError> {
        self.check_racing(now)?;
        if self.is_paused() {
            return Err(SessionError::Paused);
        }
        self.paused_ms = Some(self.elapsed(now));
        Ok(())
    }

    /// Continue after a countdown of [`RESUME_COUNTDOWN_MS`].
    pub fn resume(&mut self, now: i64) -> Result<(), SessionError> {
        self.check_racing(now)?;
        let ms = self.paused_ms.take().ok_or(SessionError::NotPaused)?;
        self.started_at = now + RESUME_COUNTDOWN_MS - ms;
        self.resumed_ms = Some(ms);
        Ok(())
    }

    /// Time left to undo; zero when there is nothing to undo.
    pub fn undo_left(&self, now: i64) -> i64 {
        match self.phase {
            Phase::Pending(result) => (result.ms + UNDO_WINDOW_MS - self.clock(now)).max(0),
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

    /// A paused race can be forfeited, but not finished.
    pub fn end(&mut self, outcome: Outcome, now: i64) -> Result<(), SessionError> {
        self.check_racing(now)?;
        if self.is_paused() && outcome == Outcome::Finished {
            return Err(SessionError::Paused);
        }
        let ms = self.elapsed(now);
        // Line the clock up with the result, so the time to undo is right even
        // if the race clock was standing still.
        self.started_at = now - ms;
        self.phase = Phase::Pending(YourResult { outcome, ms });
        Ok(())
    }

    /// Go back to racing, or to the pause you were in. An entered time has
    /// nothing to go back to: drop the session instead.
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

    fn check_racing(&self, now: i64) -> Result<(), SessionError> {
        if self.phase != Phase::Running {
            return Err(SessionError::NotRacing);
        }
        if self.elapsed(now) < 0 {
            return Err(SessionError::NotStarted);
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

    #[test]
    fn a_pause_stops_the_clock() {
        let mut session = running();
        assert_eq!(session.pause(0), Err(SessionError::NotStarted));
        assert_eq!(session.resume(START), Err(SessionError::NotPaused));

        session.pause(START + 1000).unwrap();
        assert_eq!(session.pause(START + 1001), Err(SessionError::Paused));
        assert_eq!(session.elapsed(START + 500_000), 1000);
        assert_eq!(
            session.end(Outcome::Finished, START + 500_000),
            Err(SessionError::Paused)
        );

        let resumed = START + 500_000;
        session.resume(resumed).unwrap();
        assert_eq!(session.resume_left(resumed), RESUME_COUNTDOWN_MS);
        for wait in 0..=RESUME_COUNTDOWN_MS {
            assert_eq!(session.elapsed(resumed + wait), 1000);
        }
        let running = resumed + RESUME_COUNTDOWN_MS;
        assert_eq!(session.resume_left(running), 0);
        assert_eq!(session.elapsed(running + 1), 1001);

        session.pause(running + 1000).unwrap();
        assert_eq!(session.elapsed(i64::MAX / 2), 2000);
    }

    #[test]
    fn pausing_during_the_countdown_gains_no_time() {
        let mut session = running();
        session.pause(START + 1000).unwrap();
        session.resume(START + 2000).unwrap();
        session.pause(START + 2500).unwrap();
        assert_eq!(session.elapsed(START + 9000), 1000);
    }

    #[test]
    fn forfeiting_a_paused_race_can_be_undone() {
        let mut session = running();
        session.pause(START + 1000).unwrap();
        let click = START + 60_000;
        session.end(Outcome::Forfeited, click).unwrap();
        assert_eq!(session.undo_left(click), UNDO_WINDOW_MS);

        let mut undone = session;
        undone.undo(click + 1).unwrap();
        assert!(undone.is_paused());
        assert_eq!(undone.elapsed(click + 2), 1000);

        assert!(session.settle(click + UNDO_WINDOW_MS));
    }

    #[test]
    fn times_can_be_entered() {
        let mut session = Session::enter(0, 7_000_000).unwrap();
        assert_eq!(session.undo_left(0), UNDO_WINDOW_MS);
        assert!(session.settle(UNDO_WINDOW_MS));
        let result = session.save().result.unwrap();
        assert_eq!((result.outcome, result.ms), (Outcome::Finished, 7_000_000));
        for bad in [i64::MIN, -1, 0, i64::MAX] {
            assert_eq!(Session::enter(0, bad), Err(SessionError::InvalidTime));
        }
    }

    #[test]
    fn saving_keeps_everything() {
        let mut session = running();
        session.pause(START + 10).unwrap();
        assert_eq!(Session::restore(session.save()), session);
        session.resume(START + 20).unwrap();
        assert_eq!(Session::restore(session.save()), session);
        let entered = Session::enter(5, 10).unwrap();
        assert_eq!(Session::restore(entered.save()), entered);
    }
}
