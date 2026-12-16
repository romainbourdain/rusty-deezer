//! Finds a Chromium-based browser and runs it with the app's own profile.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::{Child, Command};

use crate::SessionError;

/// Set this to the path of a Chromium-based browser to skip discovery.
pub const BROWSER_ENV: &str = "RUSTY_DEEZER_BROWSER";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    /// No window: the normal state, the page stays parked in the background.
    Headless,
    /// A window the listener can sign in with.
    Window,
}

pub struct Browser {
    child: Child,
    /// `ws://127.0.0.1:<port>/devtools/browser/<id>`
    pub(crate) websocket_url: String,
}

impl Browser {
    pub async fn launch(
        profile: &Path,
        visibility: Visibility,
        start_url: &str,
    ) -> Result<Self, SessionError> {
        let executable = find_executable()?;
        std::fs::create_dir_all(profile).map_err(SessionError::Profile)?;
        let port_file = profile.join("DevToolsActivePort");
        let _ = std::fs::remove_file(&port_file);

        let mut command = Command::new(&executable);
        command
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg("--remote-debugging-port=0")
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--autoplay-policy=no-user-gesture-required")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if visibility == Visibility::Headless {
            command.arg("--headless=new");
        }
        command.arg(start_url);
        let child = command
            .spawn()
            .map_err(|e| SessionError::Launch(format!("{}: {e}", executable.display())))?;

        let websocket_url = wait_for_devtools(&port_file).await?;
        Ok(Self {
            child,
            websocket_url,
        })
    }

    pub async fn close(mut self) {
        let _ = self.child.kill().await;
    }
}

/// The browser writes its DevTools port and path to this file once it listens.
async fn wait_for_devtools(port_file: &Path) -> Result<String, SessionError> {
    for _ in 0..100 {
        if let Ok(contents) = std::fs::read_to_string(port_file) {
            let mut lines = contents.lines();
            if let (Some(port), Some(path)) = (lines.next(), lines.next()) {
                return Ok(format!("ws://127.0.0.1:{port}{path}"));
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Err(SessionError::Launch(
        "the browser did not open its DevTools port within 10 s".into(),
    ))
}

fn find_executable() -> Result<PathBuf, SessionError> {
    if let Some(path) = std::env::var_os(BROWSER_ENV) {
        return Ok(PathBuf::from(path));
    }
    candidates()
        .into_iter()
        .find(|path| path.is_file())
        .ok_or(SessionError::NoBrowser)
}

fn candidates() -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        [
            "Google Chrome",
            "Chromium",
            "Brave Browser",
            "Microsoft Edge",
            "Vivaldi",
        ]
        .iter()
        .map(|app| PathBuf::from(format!("/Applications/{app}.app/Contents/MacOS/{app}")))
        .collect()
    } else if cfg!(windows) {
        let roots = ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"]
            .iter()
            .filter_map(std::env::var_os)
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        let relative = [
            r"Google\Chrome\Application\chrome.exe",
            r"Microsoft\Edge\Application\msedge.exe",
            r"BraveSoftware\Brave-Browser\Application\brave.exe",
            r"Chromium\Application\chrome.exe",
        ];
        roots
            .iter()
            .flat_map(|root| relative.iter().map(move |rel| root.join(rel)))
            .collect()
    } else {
        let names = [
            "google-chrome",
            "google-chrome-stable",
            "chromium",
            "chromium-browser",
            "brave-browser",
            "microsoft-edge",
            "vivaldi",
        ];
        let dirs = std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
            .unwrap_or_default();
        dirs.iter()
            .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
            .collect()
    }
}
