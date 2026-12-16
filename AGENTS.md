# Rusty Deezer

Native Deezer client in Rust that drives a deezer.com page parked in a local browser. Start with `README.md` (how it works), `GLOSSARY.md` (use its words in code, tests and issues) and `docs/adr/` (decisions not to undo by accident).

## Feedback loop

Run before every commit, CI runs the same on Linux, macOS and Windows:

```sh
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

`cargo run -p cli -- search <query>` checks the whole chain against the real deezer.com without signing in. `cargo run -p cli` signs in (a browser window opens) and lists loved tracks.

## Working rules

- Work test-first in vertical slices at the seams below. Fixtures are real Gateway responses trimmed to the fields we read, with tokens replaced; note the source of each in `crates/gateway/tests/fixtures/README.md`.
  - `gateway::Gateway`, with a fake `Transport` that replays fixtures.
  - `deezer-probe` for the browser and the page, run by hand.
- Playback goes through the Deezer player in the page (ADR 0002): add player commands, never stream URLs or decryption.
- Session cookies and tokens stay in the page or in memory, and never appear in logs, errors or fixtures.
- The project is MIT. Read GPL projects (Sonora, deemix) for understanding only and write our own code. `docs/research/` holds what we learned from them.
- Tasks live in GitHub Issues (`gh issue list`). One issue is one vertical slice that ends in something a listener can see or run.
