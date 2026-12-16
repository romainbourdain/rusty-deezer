//! `deezer-probe`: read-only end-to-end check of the session and the gateway.
//!
//! ```text
//! deezer-probe                 sign in if needed, show the account and its loved tracks
//! deezer-probe search <query>  search tracks, also works signed out
//! deezer-probe --no-sign-in    stay signed out instead of opening a sign-in window
//! ```

use anyhow::{Context, Result};
use gateway::Track;
use session::{Session, SignIn, default_profile_dir};

#[tokio::main]
async fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let no_sign_in = args
        .iter()
        .position(|a| a == "--no-sign-in")
        .map(|i| args.remove(i));
    let search = args.first().map(String::as_str) == Some("search");
    let sign_in = if no_sign_in.is_some() || search {
        SignIn::Skip
    } else {
        SignIn::ShowWindow
    };

    let profile = default_profile_dir();
    eprintln!("browser profile: {}", profile.display());
    let session = Session::start(&profile, sign_in).await?;
    let result = run(&session, &args).await;
    session.close().await;
    result
}

async fn run(session: &Session, args: &[String]) -> Result<()> {
    match session.account() {
        Some(account) => println!("signed in as {} (user {})", account.name, account.user_id),
        None => println!("signed out"),
    }

    if args.first().map(String::as_str) == Some("search") {
        let query = args[1..].join(" ");
        anyhow::ensure!(!query.is_empty(), "usage: deezer-probe search <query>");
        print_tracks(&session.gateway().search_tracks(&query, 10).await?);
        return Ok(());
    }

    let account = session.account().context("sign in to list loved tracks")?;
    println!("\nloved tracks:");
    print_tracks(&session.gateway().loved_tracks(&account.user_id, 10).await?);
    Ok(())
}

fn print_tracks(tracks: &[Track]) {
    for track in tracks {
        let (minutes, seconds) = (track.duration_secs / 60, track.duration_secs % 60);
        let isrc = track.isrc.as_deref().unwrap_or("-");
        println!(
            "  {} — {} ({minutes}:{seconds:02})  isrc {isrc}  deezer {}",
            track.artist, track.title, track.id
        );
    }
}
