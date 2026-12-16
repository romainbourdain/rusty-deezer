# Rusty Deezer

A native desktop client for Deezer that works through a deezer.com page parked in the background, so the listener keeps using their own Deezer account and subscription.

## Language

**Listener**:
The person using the app, signed in with their own Deezer **Account**.
_Avoid_: User (Deezer's word for any account, including other people's)

**Account**:
The Deezer account a **Session** is signed in to.
_Avoid_: Profile, login

**Session**:
The deezer.com web session the app borrows: either signed in to an **Account** or signed out.
_Avoid_: Connection, login

**Parked page**:
The deezer.com page that holds the **Session**, kept open in a browser without a window.
_Avoid_: Hidden tab, webview

**Sign-in**:
The moment the **Parked page** shows itself as a window so the **Listener** can sign in on deezer.com.
_Avoid_: Login, auth

**Gateway**:
Deezer's private web API, the one deezer.com itself calls.
_Avoid_: Deezer API (that name belongs to Deezer's public API at api.deezer.com)

### Music

**Track**:
One recording in the Deezer catalog.
_Avoid_: Song, title

**ISRC**:
The international code of a recording, the same on every streaming service; it is how a **Track** is found on another service.
_Avoid_: Track id (that is Deezer-specific)

**Loved tracks**:
The **Tracks** an **Account** marked with a heart ("Coups de cœur").
_Avoid_: Favorites, likes, liked songs
