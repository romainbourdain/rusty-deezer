# Sonora, studied on 2026-12-16

[sonorahq/sonora](https://github.com/sonorahq/sonora): a native multi-service music client in Rust, GPL-3.0, about 3,900 stars, created in August 2026 and pushed to daily. It is the closest existing project to what Rusty Deezer wants to become, so this note records how it works and what we take from it. All paths below are in Sonora's repository.

## What it does

- One app for Spotify, YouTube Music, Apple Music, TIDAL, Deezer, SoundCloud, Subsonic, Jellyfin, Plex and local files, with GPUI (Zed's UI framework) for the window.
- Sharing across services, the goal Rusty Deezer has: a song shared from one service is found on the listener's own service by ISRC, then by name, artist and length (`crates/logic/src/matching.rs`). Universal links on its own site, `sono.rs/t/<ISRC>`, open the song on whatever service the person who clicks uses (`crates/music/src/universal.rs`).

## Architecture

- One crate per service (`crates/deezer`, `crates/spotify`, …) behind the traits of `crates/music` (`MusicApi`, `MusicProvider`, optional features such as `IsrcLookup`). A service never depends on another one, and the UI only sees the traits. `AGENTS.md` writes the dependency direction down and forbids back edges.
- `logic` holds the decisions about listening (queue, stations, matching) without any UI, so an Android app can reuse it.
- One playback engine (`crates/engine`) and one sound path (`crates/sound`) for every service: each service only hands over a stream.

## How it talks to Deezer

1. **Sign-in**: a native browser window (`crates/webview`) opens deezer.com/login. Once signed in, Sonora reads the `arl` session cookie and closes the window. Family plans ask which profile to use.
2. **Storage**: the `arl` is kept in a `credentials.json` file in the app's accounts folder (`crates/deezer/src/auth.rs`, `crates/music/src/credentials.rs`), not in the OS keyring.
3. **Requests**: plain Rust HTTP with that cookie, to the public REST API for the catalog and to the `gw-light.php` gateway for the account and stream URLs (`crates/deezer/src/client.rs`).
4. **Playback**: Sonora downloads the encrypted stream and decrypts it while it plays (`crates/deezer/src/decrypt.rs`). The per-track key comes from the track id and a master secret that Sonora extracts at runtime from Deezer's web player bundle. Played tracks are kept, still encrypted, in a local "vault" for offline playback.

Sonora's README says it will never export decrypted streams or keys. Still, step 4 is the mechanism Deezer's 2021 DMCA notice was about (keys pulled from Deezer's player to get around its protection), which is why Rusty Deezer leaves playback to the page instead (ADR 0002).

## Sonora compared with Rusty Deezer

| | Sonora | Rusty Deezer |
|---|---|---|
| Sign-in | Native webview, then copies the `arl` cookie | Parked page in a Chromium browser, the cookie never leaves it |
| Requests | Rust HTTP with the cookie | `fetch` inside the page |
| Playback | Decrypts Deezer streams, own audio engine | Deezer's web player in the page |
| What it can do in return | EQ, gapless, offline vault, no browser needed | Nothing on the audio side, but no DRM bypass |
| Services | About ten | Deezer only, for now |
| License | GPL-3.0 | MIT |

## What we take, written in our own code

- A provider seam from the start: our `gateway` crate becomes the Deezer implementation of a small `Service` trait in a shared crate, so another service is a new crate, not a rewrite.
- Matching by ISRC first, then by name with a length tolerance and words that mark another version (live, remix, acoustic…), as `logic/src/matching.rs` does.
- ISRC-based universal links for sharing. Using sono.rs directly is an option to evaluate (its terms and availability), since the Odesli API closed in 2026.
- Writing the dependency direction into `AGENTS.md`.
- Family profiles: the gateway sign-in has to handle them.

The GPL means we read Sonora's code to understand it and write ours from that understanding, without copying it.
