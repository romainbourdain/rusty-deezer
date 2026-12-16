use std::collections::VecDeque;
use std::sync::Mutex;

use gateway::{Account, Gateway, GatewayError, Transport, TransportError};

/// Replays recorded gateway responses in order and remembers what was asked.
#[derive(Default)]
struct Replay {
    responses: Mutex<VecDeque<&'static str>>,
    requests: Mutex<Vec<String>>,
}

impl Replay {
    fn new(responses: &[&'static str]) -> Self {
        Self {
            responses: Mutex::new(responses.iter().copied().collect()),
            requests: Mutex::default(),
        }
    }

    fn requested_urls(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

impl Transport for Replay {
    async fn post(&self, url: &str, _body: &str) -> Result<String, TransportError> {
        self.requests.lock().unwrap().push(url.to_owned());
        let next = self.responses.lock().unwrap().pop_front();
        next.map(str::to_owned)
            .ok_or_else(|| TransportError::new("no recorded response left"))
    }
}

const SIGNED_OUT: &str = include_str!("fixtures/get_user_data_signed_out.json");
const SIGNED_IN: &str = include_str!("fixtures/get_user_data_signed_in.json");
const SEARCH: &str = include_str!("fixtures/page_search_tracks.json");
const INVALID_TOKEN: &str = include_str!("fixtures/error_invalid_token.json");

#[tokio::test]
async fn signed_out_session_has_no_account() {
    let gateway = Gateway::new(Replay::new(&[SIGNED_OUT]));

    assert_eq!(gateway.account().await.unwrap(), None);
}

#[tokio::test]
async fn signed_in_session_reports_its_account() {
    let gateway = Gateway::new(Replay::new(&[SIGNED_IN]));

    assert_eq!(
        gateway.account().await.unwrap(),
        Some(Account {
            user_id: "123456789".into(),
            name: "Fixture Listener".into(),
        })
    );
}

#[tokio::test]
async fn search_returns_tracks_with_isrc() {
    let gateway = Gateway::new(Replay::new(&[SIGNED_OUT, SEARCH]));

    let tracks = gateway.search_tracks("daft punk", 2).await.unwrap();

    assert_eq!(tracks.len(), 2);
    let first = &tracks[0];
    assert_eq!(first.id, "67238732");
    assert_eq!(first.title, "Instant Crush");
    assert_eq!(first.artist, "Daft Punk");
    assert_eq!(first.album, "Random Access Memories");
    assert_eq!(first.duration_secs, 337);
    assert_eq!(first.isrc.as_deref(), Some("USQX91300105"));
}

#[tokio::test]
async fn search_sends_the_token_from_user_data() {
    let replay = Replay::new(&[SIGNED_OUT, SEARCH]);
    let gateway = Gateway::new(replay);

    gateway.search_tracks("daft punk", 2).await.unwrap();

    let urls = gateway.transport().requested_urls();
    assert!(urls[0].contains("method=deezer.getUserData"));
    assert!(urls[1].contains("method=deezer.pageSearch"));
    assert!(urls[1].contains("api_token=fixture-anonymous-token"));
}

#[tokio::test]
async fn stale_token_is_refreshed_once() {
    let gateway = Gateway::new(Replay::new(&[
        SIGNED_OUT,
        INVALID_TOKEN,
        SIGNED_OUT,
        SEARCH,
    ]));

    let tracks = gateway.search_tracks("daft punk", 2).await.unwrap();

    assert_eq!(tracks.len(), 2);
}

#[tokio::test]
async fn token_still_rejected_after_refresh_is_an_error() {
    let gateway = Gateway::new(Replay::new(&[
        SIGNED_OUT,
        INVALID_TOKEN,
        SIGNED_OUT,
        INVALID_TOKEN,
    ]));

    let error = gateway.search_tracks("daft punk", 2).await.unwrap_err();

    assert!(
        matches!(&error, GatewayError::Rejected { code, .. } if code == "VALID_TOKEN_REQUIRED"),
        "{error:?}"
    );
}
