> [!WARNING]
> **AI SLOP AHEAD**
>
> This is a 100% vibe-coded application made for my own use. I made it a public repository just in case it is useful to someone. I make zero guarantees about quality and maintenance

# racetime-async

Desktop app for running finished [racetime.gg](https://racetime.gg) races on your own time, as if you were in the race. See [PLAN.md](PLAN.md) for how it works and [CHANGELOG.md](CHANGELOG.md) for what it can do.

## Install

Linux only for now.

- **Arch Linux:** run `makepkg -si` in [`packaging/arch`](packaging/arch). It builds the version tagged in the repository.
- **AppImage:** run `npm run build` after the setup below. The file ends up in `target/release/bundle/appimage`. If bundling fails while stripping libraries, as it can on Arch, run `NO_STRIP=true npm run build`. An AppImage only runs on systems at least as new as the one it was built on.

## Development setup

You need Rust 1.92+, Node.js 24+ and Tauri's Linux libraries.

```sh
# Arch
sudo pacman -S --needed base-devel webkit2gtk-4.1 librsvg

# Debian / Ubuntu
sudo apt install build-essential libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev libssl-dev
```

Then:

```sh
npm ci
npm run dev
```

## Commands

| Command | Purpose |
|---|---|
| `npm run dev` | Run the app with live reload |
| `npm run check` | Formatting, linting, type checks and all tests |
| `npm run format` | Format all code |
| `npm run build` | Build the AppImage |

Development builds use `RACETIME_ASYNC_URL` instead of racetime.gg when it is set, so you can try things against a local stand-in.

### Twitch

Links to racers' Twitch VODs need a Twitch client ID, which is public. The one in the code belongs to this app. For a fork, [register your own application](https://dev.twitch.tv/console/apps) with client type **Public** and redirect URL `http://localhost`, then put its ID in `CLIENT_ID` in [`crates/twitch-client/src/lib.rs`](crates/twitch-client/src/lib.rs). Without one, the app hides everything about Twitch. Development builds also take it from `RACETIME_ASYNC_TWITCH_CLIENT_ID`, and `RACETIME_ASYNC_TWITCH_URL` points them at a stand-in.

## Your data

Everything is in one file: `~/.local/share/io.github.paddyco.racetime-async/racetime-async.sqlite`. “Save a backup…” on the History page writes a copy. To restore one, close the app and put the copy in place of that file, removing any `-wal` and `-shm` files next to it.

Your Twitch sign-in, if you connected it, is in `twitch.json` in the same folder. Backups do not contain it.

Your score is an estimate, see [docs/score.md](docs/score.md).
