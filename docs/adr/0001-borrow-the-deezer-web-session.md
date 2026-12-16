# Borrow the deezer.com web session through a parked page

Deezer stopped accepting new apps on its public developer API, and that API never offered playback anyway. So the app does what Rusty Teams does for Microsoft Teams: it opens deezer.com in a local Chromium-based browser with its own profile, drives it over the DevTools protocol, and calls the private **Gateway** from inside that page. The listener signs in on deezer.com itself, in a window the app shows only when needed, so the app never handles the password.

## Considered Options

- **Official Deezer API**: new app registration is closed, and it has no full-length playback.
- **Reimplement the sign-in in Rust**: means handling the password and Deezer's captcha, and breaks whenever the login flow changes.
- **Copy the `arl` cookie out of the page and call the Gateway from Rust** (what Rusty Teams does with its tokens): faster and lets the page sleep, but puts a long-lived credential in our hands. Kept as a later option behind the `Transport` trait; it would need the OS keyring.

## Consequences

- The app needs a Chromium-based browser installed (Chrome, Chromium, Brave, Edge, Vivaldi).
- Using the Gateway is not something Deezer allows third parties to do. The app can break with any deezer.com release, and Deezer could restrict an account that uses it. The README says so.
