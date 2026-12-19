> [!WARNING]
> **AI SLOP AHEAD**
>
> This is a 100% vibe-coded application made for my own use. I made it a public repository just in case it is useful to someone. I make zero guarantees about quality and maintenance

# racetime-async

Desktop app for running finished [racetime.gg](https://racetime.gg) races on your own time, as if you were in the race. Early development: see [PLAN.md](PLAN.md).

## Setup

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
| `npm run build` | Build a release package |

Development builds use `RACETIME_ASYNC_URL` instead of racetime.gg when it is set, so you can try things against a local stand-in.
