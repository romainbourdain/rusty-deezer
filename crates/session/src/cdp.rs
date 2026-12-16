//! The few Chrome DevTools Protocol calls the session needs, over one websocket.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::sync::{Mutex, oneshot};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::SessionError;

type Sink = SplitSink<WebSocketStream<MaybeTlsStream<TcpStream>>, Message>;
type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

pub struct Cdp {
    sink: Mutex<Sink>,
    pending: Pending,
    next_id: AtomicU64,
}

impl Cdp {
    pub async fn connect(websocket_url: &str) -> Result<Self, SessionError> {
        let (socket, _) = connect_async(websocket_url)
            .await
            .map_err(|e| SessionError::Cdp(format!("connect: {e}")))?;
        let (sink, mut stream) = socket.split();
        let pending: Pending = Arc::default();

        let reader = pending.clone();
        tokio::spawn(async move {
            while let Some(Ok(message)) = stream.next().await {
                let Message::Text(text) = message else {
                    continue;
                };
                let Ok(reply) = serde_json::from_str::<Value>(&text) else {
                    continue;
                };
                // Events carry no id; this session does not listen to any yet.
                let Some(id) = reply.get("id").and_then(Value::as_u64) else {
                    continue;
                };
                let result = match reply.get("error") {
                    Some(error) => Err(error.to_string()),
                    None => Ok(reply.get("result").cloned().unwrap_or(Value::Null)),
                };
                if let Some(waiter) = reader.lock().await.remove(&id) {
                    let _ = waiter.send(result);
                }
            }
            // Socket closed: fail every call still waiting.
            reader.lock().await.clear();
        });

        Ok(Self {
            sink: Mutex::new(sink),
            pending,
            next_id: AtomicU64::new(1),
        })
    }

    /// Sends one command, to the browser (`session_id: None`) or to an attached page.
    pub async fn call(
        &self,
        method: &str,
        params: Value,
        session_id: Option<&str>,
    ) -> Result<Value, SessionError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut command = json!({ "id": id, "method": method, "params": params });
        if let Some(session_id) = session_id {
            command["sessionId"] = json!(session_id);
        }
        let (sender, receiver) = oneshot::channel();
        self.pending.lock().await.insert(id, sender);
        self.sink
            .lock()
            .await
            .send(Message::Text(command.to_string().into()))
            .await
            .map_err(|e| SessionError::Cdp(format!("{method}: {e}")))?;
        receiver
            .await
            .map_err(|_| SessionError::Cdp(format!("{method}: the browser closed the connection")))?
            .map_err(|e| SessionError::Cdp(format!("{method}: {e}")))
    }
}
