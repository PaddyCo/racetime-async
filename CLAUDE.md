# racetime-async

Read `PLAN.md` for design and milestones. `BRIEF.md`, if present, is the owner's local brief: never commit it.

- **Run `npm run check` at the end of every task. It must pass before any commit.** `npm run format` fixes formatting.
- Never send the frontend a result the user should not see yet. Hiding it in the UI is not enough (see "Spoiler boundary" in `PLAN.md`).
- All racetime.gg requests go through `crates/racetime-client`. The one exception is avatars, which the webview loads itself. Twitch requests go through `crates/twitch-client`. Automated tests never contact either.
- `crates/core` does no I/O.
- `ui/src/lib/bindings` is generated from Rust types by `cargo test`. Do not edit it; commit the result.
