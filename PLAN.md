# racetime-async: Plan

Implementation plan for racetime-async, a desktop app for running finished racetime.gg races on your own time. Each milestone ends in something that runs and is tested.

## 1. Decisions

| Topic | Decision |
|---|---|
| App shell | Tauri 2, Linux desktop first |
| Frontend | Svelte 5 + TypeScript + Vite |
| Database | SQLite through `rusqlite` (bundled), with versioned migrations |
| Feed | Finishes and forfeits replay at their real times. Chat replay is a toggle, off by default |
| Spoilers | Entrants and their scores are visible. Times, places, finish/forfeit counts, duration and comments are hidden until you are done |
| Your score | Fresh rating at racetime's new-player default (833), changed only by your asyncs. No profile link |

Defaults I chose, easy to change:

- **Stats are per category, with a breakdown per goal.** Goals within a category can be entirely different games, so one PB or average across them can mislead. racetime also rates per goal.
- **The final leaderboard is revealed as soon as you finish**, even if other racers were still running at that point.
- **Finish and Forfeit have a 5-second undo** before the reveal. The time is recorded at the click, so a misclick does not spoil the race.
- **Only finished, non-team races are supported in v1.**

## 2. What the API gives us

Checked on 2026-12-19 against the wiki, the racetime-app source, and a few live requests.

| Need | Endpoint | Notes |
|---|---|---|
| Category list | `/categories/data` | Undocumented, works. About 185 KB, so cache it |
| Category popularity | `/` (HTML) | The API has no race counts. The home page shows them for the top 100; read once a day, optional |
| Goals | `/<category>/data` | Active goals |
| Races in a category | `/<category>/races/data` | `per_page` 10 to 100, newest first, optional `show_entrants` |
| Races by racer | `/user/<id>/races/data` | Covers all categories, so filter by category locally |
| Find a racer | `/user/search?term=` | Matches `Name` or `Name#1234` |
| Race detail | `/<category>/<race>/data` | Info/seed, entrants, finish times, `start_delay` |
| Event and chat log | `/<category>/<race>/log` | Undocumented plain text, one-second precision |

Consequences for the design:

1. **There is no server-side filter for entrant count.** We page through results and filter locally.
2. **Forfeit times exist only in the log.** The JSON gives `finish_time: null` for a DNF. If the log is missing or a line cannot be matched, the forfeit is revealed at the end.
3. **The JSON is authoritative for results; the log only supplies timing.** Entrants can undo a finish or forfeit, so the last matching log event that agrees with the JSON wins.
4. **Log parsing must be defensive.** Messages can span lines, names can change, and chat can imitate system messages. Match only exact system phrases for known entrants.
5. **`user` can be null** for an entrant (deleted account), as can most optional fields.

## 3. Architecture

```
crates/
  racetime-client/   HTTP client: typed models, rate limiting, caching, log parser
  twitch-client/     Twitch sign-in and VOD lookup
  core/              Domain logic, no I/O: feed, placement, rating, stats
  store/             SQLite: migrations and repositories
src-tauri/           Commands, session state, wiring
ui/                  Svelte frontend
fixtures/            Recorded API responses used by tests
```

The current single-package `Cargo.toml` becomes a workspace. TypeScript types are generated from the Rust types (`ts-rs`) so the two sides cannot drift.

### Spoiler boundary

Hiding results is a backend responsibility, not a UI one. The frontend never receives a result it should not show yet.

- `RacePreview` (list and room) has no field for times, places, finish/forfeit counts, end time or comments.
- During a race, the backend sends only events that have already happened at the current elapsed time.
- `FinalResults` can only be built from a completed session.
- racetime.gg lists entrants by result, so the backend re-sorts them by score.
- Racers' Twitch channels and VODs are only looked up and sent once your race is complete.
- Raw race data is never logged or included in error messages.

The race's info text is shown as is, since it holds the seed. If someone edited a spoiler into it, we cannot detect that.

### Race session

```
Room -> Countdown -> Running -> PendingFinish / PendingForfeit -> Complete
             |           ^                 |
             v           +----- undo ------+
            Room (cancel)
```

- Race detail and log are fetched before the countdown, so **a running race needs no network**.
- The countdown uses the race's own `start_delay`.
- The feed is a pure function of (race data, elapsed time), so it can be tested without waiting.
- A pause stops the clock for everyone. Continuing starts with a 3-second countdown.
- A time can be typed in instead. It is marked as such and reveals nothing until it can no longer be undone.
- The start timestamp is saved to SQLite. Elapsed time is `now - started_at`, which moves with every pause, so the timer survives a crash, restart or suspend. The UI only animates between updates.

### API politeness

All requests go through one client. The one exception is avatars: static images that the webview loads as needed and caches itself.

- One request at a time, at most one per second.
- `429` and `503` honour `Retry-After`; other `5xx` and network errors use exponential backoff with jitter, at most 3 attempts.
- A Cloudflare challenge or `403` stops all requests and tells the user. No automatic retry.
- Identical requests in flight are merged.
- Finished races are cached permanently in SQLite; categories for 24 hours; race lists for a few minutes.
- A search reads at most 5 pages, then offers "Load more". No background crawling.
- User-Agent: `racetime-async/<version> (+https://github.com/PaddyCo/racetime-async)`.

### Twitch VODs

racetime.gg sends each entrant's Twitch channel with the race. Once your race is complete, the app asks Twitch's official API for a past broadcast that was running when the race started, and links to that moment. Broadcasts that began after the start are left out.

- The API only answers signed-in apps. The user confirms a code in the browser (device code flow); the app has a public client ID, no secret, and requests no permissions.
- The sign-in is in `twitch.json`, not in the database, so it is not in backups.
- Channel IDs are cached for 30 days and the VODs of a race for a day, both in `response_cache`.
- Twitch deletes most broadcasts after some weeks, so older races often have none.

### Data model

| Table | Content | Added in |
|---|---|---|
| `response_cache` | Raw responses that go stale: categories, race lists, searches, Twitch lookups | M2 |
| `races` | Raw race JSON and log, kept forever | M2 |
| `starred_categories` | Categories shown first in the search | After M3 |
| `asyncs` | Race, state, start time, outcome, your time | M2 |

Places, statistics and your score are not stored. They are calculated from `races` and `asyncs` when needed, so they cannot go stale and a better calculation applies to old races too.

Times are integer milliseconds.

### Score estimate

racetime uses TrueSkill with default parameters and displays `max(0, round((mu - 2 * sigma) * 100))`, rated per goal. DNF and DQ entrants all tie for last.

We run the same calculation with you added to the field. The gap: the API exposes opponents' displayed scores but not their sigma. We assume a typical sigma of 0.8 and recover `mu = score / 100 + 2 * sigma`; [docs/score.md](docs/score.md) has the measured error. Recorded races publish real `score_change` values, which lets us calibrate that assumption and measure the error. The UI labels the score as an estimate. Opponents' ratings are never changed, and races with a custom goal are unrated.

racetime-app is GPL-3.0, so we implement the published algorithm ourselves and do not copy its code.

## 4. Milestones

Status: all milestones are done. Released as version 0.1.0.

### M0: Foundation

- Workspace layout, Tauri 2 + Svelte skeleton, `.gitignore`, README with setup steps
- `npm run check` runs everything: `cargo fmt --check`, `clippy -D warnings`, `cargo test`, ESLint, Prettier, `svelte-check`, Vitest
- `CLAUDE.md` with the rule: `npm run check` passes before every commit
- CI running the same command

**Done when:** the window opens on this machine, a typed command round-trips between UI and Rust, and `npm run check` is green.

### M1: API client

- Typed models and methods for every endpoint in section 2, including ISO 8601 durations such as `P0DT02H36M02.918163S`
- Rate limiter, retries, request merging, block detection
- Log parser producing finish, forfeit, undo, disqualify and chat events
- Small set of recorded fixtures: normal race, DNFs, undo, null user, missing log

**Done when:** tests against a local mock server prove spacing, backoff and blocking using a fake clock, and all fixtures parse. Automated tests never contact racetime.gg; one manual, ignored smoke test may.

### M2: Storage and race finder

- Migrations, repositories, persistent cache
- Category picker with search
- Filters: minimum entrants, specific racer, or both, plus an optional goal
- Spoiler-free race list with "Load more" and a marker on races you have already done

**Done when:** you can find races by either criterion, a repeated search uses the cache, and a test proves that serialized previews contain no result data.

### M3: The race (first usable version)

- Race room: goal, info with clickable seed links, entrants and scores
- Countdown, timer, live feed, Finish and Forfeit with undo
- Leaderboard placing you in the field, then your saved result
- Resume after restart; only one active async at a time

**Done when:** a whole async works from search to saved result. Tests cover ties, finishing first or last, forfeiting, all entrants DNF, undo, restart mid-race, and losing the network mid-race. Another test proves no future event reaches the frontend.

### M4: History and statistics

- History list and detail view with the full leaderboard and notes
- Average placement, shown both raw and as a percentile since field sizes differ
- Average time and PB per category, with goal breakdown
- Head-to-head record against each racer
- Delete an async, with confirmation; statistics update accordingly

Rules: DNFs do not count towards average time or PB, but do count as a placement behind all finishers. Beating a racer who DNFed is a win; if both DNF, it is not counted.

**Done when:** every statistic matches hand-calculated values on a seeded database, including empty and DNF-only cases.

### M5: Score

- TrueSkill update, checked against reference values from Python `trueskill` 0.4.5, the version racetime uses. Try the `skillratings` crate first; write our own only if it does not match
- Sigma calibration against published `score_change` values, with the error recorded in the docs
- Score and change on the results screen, history graph, and rebuild command

**Done when:** reference values match within a small tolerance, rebuilding gives the same result as incremental updates, and the calibration error is documented.

### M6: Chat replay and polish

- Chat toggle, off by default, with a warning that racers may discuss the seed
- Chat appears only once its timestamp has passed
- Keyboard shortcuts, clear error and empty states, accessible timer and feed
- Database backup/export

**Done when:** chat follows the same no-future-events test as the feed, and each error state can be triggered and reads clearly.

### M7: Release

- Linux packages (AppImage, plus an Arch `PKGBUILD`), icon, version and changelog
- Migration test from an M3-era database
- One full real async on the packaged build

**Done when:** the packaged app runs outside the development setup and keeps existing data across an upgrade.

Order: M0 to M3 are sequential. M4, M5 and the chat part of M6 each depend only on M3 and can be reordered.

## 5. Testing

| Layer | Approach |
|---|---|
| `core` | Unit and property tests, e.g. the feed only ever grows as time advances |
| `racetime-client` | Fixtures and mock server with fake time |
| `store` | Real SQLite in memory, every migration tested |
| Commands | Integration tests with mock client and temporary database |
| UI | Vitest component tests with mocked commands |
| End to end | One happy path through `tauri-driver`, not set up yet: it needs `WebKitWebDriver`, which is not installed here |

## 6. Risks

| Risk | Response |
|---|---|
| Undocumented endpoints change or vanish | Without the log, forfeits show at the end and chat is unavailable. Without the category list, fall back to the cached list or a typed slug |
| Cloudflare blocks the app | Conservative limits, stop on challenge, work from cache |
| Seed links have expired | Show the race's age in the list and allow leaving the room without recording an async |
| Score differs from the real one | Label it as an estimate, publish the measured error, keep ratings rebuildable |
| WebKitGTK rendering problems on Linux | Test on the target machine from M0 |

## 7. Not in v1

Team races, joining live races, racetime.gg login, LiveSplit integration, global hotkeys, automatic ROM download or patching, Windows and macOS builds.
