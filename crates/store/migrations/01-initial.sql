-- Every time is in milliseconds; points in time are since the Unix epoch.

-- racetime.gg responses that go stale.
CREATE TABLE response_cache (
    key        TEXT PRIMARY KEY,
    body       TEXT NOT NULL,
    fetched_at INTEGER NOT NULL
) STRICT;

-- Finished races, kept forever exactly as racetime.gg sent them.
CREATE TABLE races (
    name       TEXT PRIMARY KEY, -- <category>/<race>
    detail     TEXT NOT NULL,    -- JSON
    log        TEXT,             -- NULL when racetime.gg had none
    fetched_at INTEGER NOT NULL
) STRICT;

CREATE TABLE asyncs (
    id         INTEGER PRIMARY KEY,
    race       TEXT NOT NULL UNIQUE REFERENCES races (name),
    -- When the countdown reaches zero.
    started_at INTEGER NOT NULL,
    state      TEXT NOT NULL CHECK (state IN ('running', 'pending', 'complete')),
    outcome    TEXT CHECK (outcome IN ('finished', 'forfeited')),
    -- Race time at the click on Finish or Forfeit.
    result_ms  INTEGER CHECK (result_ms >= 0),
    CHECK ((state = 'running') = (outcome IS NULL)),
    CHECK ((outcome IS NULL) = (result_ms IS NULL))
) STRICT;

-- Only one async can be active at a time.
CREATE UNIQUE INDEX one_active_async ON asyncs ((1)) WHERE state <> 'complete';
