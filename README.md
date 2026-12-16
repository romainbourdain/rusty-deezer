# Rusty Deezer

**A native Deezer client written in Rust, for Linux, macOS and Windows. Sign in with your own Deezer account.**

> [!WARNING]
> Early stage: today there is a command-line probe, not an app yet. See the [issues](https://github.com/romainbourdain/rusty-deezer/issues) for what comes next.

> [!NOTE]
> Unofficial, not affiliated with Deezer. It uses the same private web API as deezer.com, which can change at any time, and Deezer does not allow third-party apps to use it: use it at your own risk. Playback stays in Deezer's own web player. This project never downloads or decrypts audio.

Inspired by [Rusty Teams](https://github.com/danieldaeschle/rusty-teams), which does the same for Microsoft Teams.

## How it works

Rusty Deezer opens deezer.com in a hidden page of a browser you already have, with its own profile, and sends requests from inside that page.

```text
┌─ Rusty Deezer (Rust) ──────────────────────────────────────┐
│                                                            │
│  cli       deezer-probe, a read-only end-to-end check      │
│  session   browser, DevTools connection, in-page fetch     │
│  gateway   typed client for Deezer's private web API       │
│                                                            │
└──────────────────────────────┬─────────────────────────────┘
                               │  DevTools protocol (CDP)
                               ▼
┌─ Parked page on www.deezer.com, own browser profile ───────┐
│  Chrome, Chromium, Brave, Edge or Vivaldi, headless        │
│  Holds the session cookies and plays the music             │
└──────────────────────────────┬─────────────────────────────┘
                               │  fetch, with the page's cookies
                               ▼
                  www.deezer.com/ajax/gw-light.php
```

1. The browser starts headless with the profile in the app data folder (`~/Library/Application Support/rusty-deezer` on macOS, `~/.local/share/rusty-deezer` on Linux, `%APPDATA%\rusty-deezer` on Windows).
2. If the session is signed out, the same profile opens as a normal window on the Deezer login page. You sign in on deezer.com itself, so the app never sees your password. Then the window closes and the page goes back to the background.
3. Each request runs as a `fetch` inside the page. Rust gets the response, never the cookies.

The [decision records](docs/adr) explain why, and [GLOSSARY.md](GLOSSARY.md) defines the words used in the code.

## Try it

You need Rust 1.88+ and a Chromium-based browser. Set `RUSTY_DEEZER_BROWSER` to the browser's executable if it is not found.

```sh
cargo run -p cli -- search daft punk   # works signed out
cargo run -p cli                       # signs in if needed, lists your loved tracks
```

## Contributing

[AGENTS.md](AGENTS.md) has the feedback loop and the working rules, for people and coding agents alike.

## License

[MIT](LICENSE)
