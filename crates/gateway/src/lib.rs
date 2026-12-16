//! Typed client for the private web gateway that deezer.com itself calls
//! (`/ajax/gw-light.php`).
//!
//! The gateway authenticates with the session cookies of a signed-in deezer.com
//! page plus a per-session CSRF token (`checkForm`). This crate never holds the
//! cookies: a [`Transport`] sends each request from wherever the session lives.

use std::future::Future;
use std::sync::Mutex;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

const GATEWAY_URL: &str = "https://www.deezer.com/ajax/gw-light.php";
const TOKEN_REJECTED: &str = "VALID_TOKEN_REQUIRED";

/// Sends one gateway request with the session's cookies and returns the raw body.
pub trait Transport {
    fn post(
        &self,
        url: &str,
        body: &str,
    ) -> impl Future<Output = Result<String, TransportError>> + Send;
}

#[derive(Debug, thiserror::Error)]
#[error("transport: {0}")]
pub struct TransportError(String);

impl TransportError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum GatewayError {
    #[error(transparent)]
    Transport(#[from] TransportError),
    #[error("gateway rejected {method}: {code}: {message}")]
    Rejected {
        method: String,
        code: String,
        message: String,
    },
    #[error("unexpected response to {method}: {source}")]
    Decode {
        method: String,
        source: serde_json::Error,
    },
}

/// The Deezer account a session is signed in to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub user_id: String,
    pub name: String,
}

/// One recording in the Deezer catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: u32,
    /// International Standard Recording Code: the key that finds the same
    /// recording on other streaming services.
    pub isrc: Option<String>,
}

pub struct Gateway<T> {
    transport: T,
    token: Mutex<Option<String>>,
}

impl<T: Transport + Sync> Gateway<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            token: Mutex::new(None),
        }
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// The signed-in account, or `None` when the session is signed out.
    pub async fn account(&self) -> Result<Option<Account>, GatewayError> {
        let data = self.user_data().await?;
        Ok(data.account())
    }

    pub async fn search_tracks(&self, query: &str, limit: u32) -> Result<Vec<Track>, GatewayError> {
        #[derive(Deserialize)]
        struct Results {
            #[serde(rename = "TRACK")]
            track: Page,
        }
        let params = json!({
            "query": query,
            "start": 0,
            "nb": limit,
            "suggest": false,
            "artist_suggest": false,
            "top_tracks": false,
        });
        let results: Results = self.call("deezer.pageSearch", &params).await?;
        Ok(results.track.into_tracks())
    }

    /// The tracks an account marked as loved ("Coups de cœur"), newest first.
    pub async fn loved_tracks(
        &self,
        user_id: &str,
        limit: u32,
    ) -> Result<Vec<Track>, GatewayError> {
        #[derive(Deserialize)]
        struct Results {
            #[serde(rename = "TAB")]
            tab: Tab,
        }
        #[derive(Deserialize)]
        struct Tab {
            loved: Page,
        }
        let params = json!({ "USER_ID": user_id, "tab": "loved", "nb": limit });
        let results: Results = self.call("deezer.pageProfile", &params).await?;
        Ok(results.tab.loved.into_tracks())
    }

    async fn user_data(&self) -> Result<UserData, GatewayError> {
        let method = "deezer.getUserData";
        let body = self.transport.post(&url(method, ""), "{}").await?;
        let data: UserData = decode(method, &body)?;
        *self.token.lock().expect("token lock") = Some(data.check_form.clone());
        Ok(data)
    }

    async fn call<R: DeserializeOwned>(
        &self,
        method: &str,
        params: &Value,
    ) -> Result<R, GatewayError> {
        match self.call_once(method, params).await {
            Err(GatewayError::Rejected { code, .. }) if code == TOKEN_REJECTED => {
                self.user_data().await?;
                self.call_once(method, params).await
            }
            other => other,
        }
    }

    async fn call_once<R: DeserializeOwned>(
        &self,
        method: &str,
        params: &Value,
    ) -> Result<R, GatewayError> {
        let token = self.token.lock().expect("token lock").clone();
        let token = match token {
            Some(token) => token,
            None => self.user_data().await?.check_form,
        };
        let body = self
            .transport
            .post(&url(method, &token), &params.to_string())
            .await?;
        decode(method, &body)
    }
}

fn url(method: &str, token: &str) -> String {
    format!("{GATEWAY_URL}?method={method}&input=3&api_version=1.0&api_token={token}")
}

/// Every gateway response is `{"error": [] | {CODE: message}, "results": …}`.
fn decode<R: DeserializeOwned>(method: &str, body: &str) -> Result<R, GatewayError> {
    #[derive(Deserialize)]
    struct Envelope {
        #[serde(default)]
        error: Value,
        #[serde(default)]
        results: Value,
    }
    let decode_error = |source| GatewayError::Decode {
        method: method.to_owned(),
        source,
    };
    let envelope: Envelope = serde_json::from_str(body).map_err(decode_error)?;
    if let Value::Object(errors) = &envelope.error
        && let Some((code, message)) = errors.iter().next()
    {
        return Err(GatewayError::Rejected {
            method: method.to_owned(),
            code: code.clone(),
            message: message
                .as_str()
                .map_or_else(|| message.to_string(), str::to_owned),
        });
    }
    serde_json::from_value(envelope.results).map_err(decode_error)
}

#[derive(Deserialize)]
struct UserData {
    #[serde(rename = "USER")]
    user: User,
    #[serde(rename = "checkForm")]
    check_form: String,
}

#[derive(Deserialize)]
struct User {
    /// `0` (a number) when signed out, the id as a string when signed in.
    #[serde(rename = "USER_ID")]
    user_id: Value,
    #[serde(rename = "BLOG_NAME", default)]
    name: String,
}

impl UserData {
    fn account(self) -> Option<Account> {
        let user_id = match self.user.user_id {
            Value::String(id) if id != "0" && !id.is_empty() => id,
            Value::Number(n) if n.as_u64().is_some_and(|n| n != 0) => n.to_string(),
            _ => return None,
        };
        Some(Account {
            user_id,
            name: self.user.name,
        })
    }
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    data: Vec<RawTrack>,
}

impl Page {
    fn into_tracks(self) -> Vec<Track> {
        self.data.into_iter().map(Track::from).collect()
    }
}

#[derive(Deserialize)]
struct RawTrack {
    #[serde(rename = "SNG_ID")]
    id: Value,
    #[serde(rename = "SNG_TITLE")]
    title: String,
    #[serde(rename = "ART_NAME", default)]
    artist: String,
    #[serde(rename = "ALB_TITLE", default)]
    album: String,
    #[serde(rename = "DURATION", default)]
    duration: Value,
    #[serde(rename = "ISRC", default)]
    isrc: Option<String>,
}

impl From<RawTrack> for Track {
    fn from(raw: RawTrack) -> Self {
        Self {
            id: text(&raw.id),
            title: raw.title,
            artist: raw.artist,
            album: raw.album,
            duration_secs: text(&raw.duration).parse().unwrap_or(0),
            isrc: raw.isrc.filter(|isrc| !isrc.is_empty()),
        }
    }
}

/// The gateway sends ids and numbers as strings or numbers depending on the method.
fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}
