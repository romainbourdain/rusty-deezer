//! Keeps a deezer.com page parked in a local browser with the app's own
//! profile, and sends gateway requests from inside it (see ADR 0001).
//!
//! The page holds the session cookies. Rust never reads, stores or logs them:
//! each request runs as a `fetch` in the page and only the response comes back.

mod browser;
mod cdp;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gateway::{Account, Gateway, GatewayError, Transport, TransportError};
use serde_json::{Value, json};

use browser::Browser;
pub use browser::{BROWSER_ENV, Visibility};
use cdp::Cdp;

const HOME_URL: &str = "https://www.deezer.com/";
const LOGIN_URL: &str = "https://www.deezer.com/login";
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error(
        "no Chromium-based browser found (Chrome, Chromium, Brave, Edge or Vivaldi); set {} to one",
        BROWSER_ENV
    )]
    NoBrowser,
    #[error("could not start the browser: {0}")]
    Launch(String),
    #[error("could not create the browser profile: {0}")]
    Profile(std::io::Error),
    #[error("DevTools: {0}")]
    Cdp(String),
    #[error("deezer.com did not finish loading within 30 s")]
    PageLoad,
    #[error("Deezer did not report an account after sign-in")]
    SignedOut,
    #[error("sign-in did not finish within 10 minutes")]
    SignInTimeout,
    #[error(transparent)]
    Gateway(#[from] GatewayError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignIn {
    /// Open a browser window on the Deezer login page when the session is signed out.
    ShowWindow,
    /// Keep a signed-out session: search and the catalog still work.
    Skip,
}

/// Where the app keeps its own browser profile, apart from the listener's browser.
pub fn default_profile_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("rusty-deezer")
        .join("browser-profile")
}

/// A deezer.com page parked in a headless browser.
pub struct Session {
    browser: Browser,
    gateway: Gateway<PageTransport>,
    account: Option<Account>,
}

impl Session {
    pub async fn start(profile: &Path, sign_in: SignIn) -> Result<Self, SessionError> {
        let (browser, gateway) = open(profile, Visibility::Headless, HOME_URL).await?;
        let account = gateway.account().await?;
        if account.is_some() || sign_in == SignIn::Skip {
            return Ok(Self {
                browser,
                gateway,
                account,
            });
        }
        browser.close().await;

        // Same profile, now with a window: the listener signs in on deezer.com
        // itself, so the app never sees the password.
        let (window, gateway) = open(profile, Visibility::Window, LOGIN_URL).await?;
        let signed_in = wait_for_account(&gateway).await;
        window.close().await;
        signed_in?;

        let (browser, gateway) = open(profile, Visibility::Headless, HOME_URL).await?;
        let account = Some(gateway.account().await?.ok_or(SessionError::SignedOut)?);
        Ok(Self {
            browser,
            gateway,
            account,
        })
    }

    /// `None` when the session is signed out.
    pub fn account(&self) -> Option<&Account> {
        self.account.as_ref()
    }

    pub fn gateway(&self) -> &Gateway<PageTransport> {
        &self.gateway
    }

    pub async fn close(self) {
        self.browser.close().await;
    }
}

async fn wait_for_account(gateway: &Gateway<PageTransport>) -> Result<Account, SessionError> {
    let started = Instant::now();
    while started.elapsed() < SIGN_IN_TIMEOUT {
        tokio::time::sleep(Duration::from_secs(2)).await;
        // The page reloads during sign-in; a failed request just means "not yet".
        if let Ok(Some(account)) = gateway.account().await {
            return Ok(account);
        }
    }
    Err(SessionError::SignInTimeout)
}

async fn open(
    profile: &Path,
    visibility: Visibility,
    url: &str,
) -> Result<(Browser, Gateway<PageTransport>), SessionError> {
    let browser = Browser::launch(profile, visibility, url).await?;
    let cdp = Arc::new(Cdp::connect(&browser.websocket_url).await?);
    let page = attach_to_page(&cdp).await?;
    let transport = PageTransport { cdp, page };
    transport.wait_until_loaded().await?;
    Ok((browser, Gateway::new(transport)))
}

/// Attaches to the tab the browser opened at start.
async fn attach_to_page(cdp: &Cdp) -> Result<String, SessionError> {
    let targets = cdp.call("Target.getTargets", json!({}), None).await?;
    let target_id = targets["targetInfos"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|target| target["type"] == "page")
        .and_then(|target| target["targetId"].as_str())
        .ok_or_else(|| SessionError::Cdp("the browser opened no page".into()))?
        .to_owned();
    let attached = cdp
        .call(
            "Target.attachToTarget",
            json!({ "targetId": target_id, "flatten": true }),
            None,
        )
        .await?;
    attached["sessionId"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| SessionError::Cdp("Target.attachToTarget returned no sessionId".into()))
}

/// Sends gateway requests as `fetch` calls inside the parked deezer.com page.
pub struct PageTransport {
    cdp: Arc<Cdp>,
    page: String,
}

impl PageTransport {
    async fn evaluate(&self, expression: &str) -> Result<Value, SessionError> {
        let reply = self
            .cdp
            .call(
                "Runtime.evaluate",
                json!({ "expression": expression, "awaitPromise": true, "returnByValue": true }),
                Some(&self.page),
            )
            .await?;
        if let Some(exception) = reply.get("exceptionDetails") {
            let text = exception["exception"]["description"]
                .as_str()
                .or_else(|| exception["text"].as_str())
                .unwrap_or("unknown error");
            return Err(SessionError::Cdp(format!("in page: {text}")));
        }
        Ok(reply["result"]["value"].clone())
    }

    async fn wait_until_loaded(&self) -> Result<(), SessionError> {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(30) {
            let state = self
                .evaluate("location.host + ' ' + document.readyState")
                .await
                .unwrap_or_default();
            if state == "www.deezer.com complete" {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        Err(SessionError::PageLoad)
    }
}

impl Transport for PageTransport {
    async fn post(&self, url: &str, body: &str) -> Result<String, TransportError> {
        let expression = format!(
            "fetch({url}, {{ method: 'POST', credentials: 'include', body: {body} }}).then(r => r.text())",
            url = Value::from(url),
            body = Value::from(body),
        );
        match self.evaluate(&expression).await {
            Ok(Value::String(text)) => Ok(text),
            Ok(other) => Err(TransportError::new(format!("fetch returned {other}"))),
            Err(e) => Err(TransportError::new(e.to_string())),
        }
    }
}
