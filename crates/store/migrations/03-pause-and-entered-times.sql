-- Race time at which the race was paused; NULL when it is not.
ALTER TABLE asyncs ADD COLUMN paused_ms INTEGER;
-- Race time the last pause ended at. The clock stands still there until the
-- countdown after the pause is over.
ALTER TABLE asyncs ADD COLUMN resumed_ms INTEGER;
-- The time was typed in instead of raced against the clock.
ALTER TABLE asyncs ADD COLUMN entered INTEGER NOT NULL DEFAULT 0 CHECK (entered IN (0, 1));
