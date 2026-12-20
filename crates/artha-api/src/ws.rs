//! The WebSocket at `/ws` (docs/04 §9): client frames `subscribe`, `unsubscribe`, `ping`; server frames
//! from the hub through a bounded per-client queue, plus a heartbeat every 15 seconds.

use crate::hub::channel::notice;
use crate::hub::{FrameText, HubMsg};
use crate::state::AppState;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::sync::mpsc;

/// A frame from the client.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ClientFrame {
    /// Subscribe to channels; each answers with its current state.
    Subscribe {
        /// Channel names.
        channels: Vec<String>,
    },
    /// Unsubscribe from channels.
    Unsubscribe {
        /// Channel names.
        channels: Vec<String>,
    },
    /// Answered with `{ "type": "pong" }`.
    Ping,
}

/// Upgrades `GET /ws`.
pub async fn handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(move |socket| client(socket, state))
}

async fn client(socket: WebSocket, state: AppState) {
    let id = state.0.client_seq.fetch_add(1, Ordering::Relaxed);
    let (tx, mut rx) = mpsc::channel::<FrameText>(state.options().ws_client_queue.max(1));
    let hub = state.0.hub.clone();
    if hub.send(HubMsg::Connect { id, tx }).is_err() {
        return;
    }
    let (mut sink, mut stream) = socket.split();
    let beat = Duration::from_secs(state.options().heartbeat_secs.max(1));
    let mut writer = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(beat);
        ticker.tick().await;
        loop {
            tokio::select! {
                frame = rx.recv() => match frame {
                    Some(t) => {
                        if sink.send(Message::Text(t.as_ref().into())).await.is_err() {
                            break;
                        }
                    }
                    None => {
                        // Dropped by the hub (queue full) or shutting down.
                        let _ = sink.send(Message::Close(None)).await;
                        break;
                    }
                },
                _ = ticker.tick() => {
                    let hb = notice("heartbeat", Some(serde_json::json!({ "t": crate::envelope::wall_now() })));
                    if sink.send(Message::Text(hb.into())).await.is_err() {
                        break;
                    }
                }
            }
        }
    });
    let hub_r = hub.clone();
    let reader = async move {
        while let Some(Ok(msg)) = stream.next().await {
            let text = match msg {
                Message::Text(t) => t,
                Message::Close(_) => break,
                _ => continue,
            };
            match serde_json::from_str::<ClientFrame>(&text) {
                Ok(ClientFrame::Subscribe { channels }) => {
                    let _ = hub_r.send(HubMsg::Subscribe { id, channels });
                }
                Ok(ClientFrame::Unsubscribe { channels }) => {
                    let _ = hub_r.send(HubMsg::Unsubscribe { id, channels });
                }
                Ok(ClientFrame::Ping) => {
                    let _ = hub_r.send(HubMsg::Direct {
                        id,
                        frame: notice("pong", None).into(),
                    });
                }
                Err(e) => {
                    let frame = notice(
                        "error",
                        Some(serde_json::json!({ "code": "bad_frame", "message": e.to_string() })),
                    );
                    let _ = hub_r.send(HubMsg::Direct {
                        id,
                        frame: frame.into(),
                    });
                }
            }
        }
    };
    tokio::select! {
        () = reader => {}
        _ = &mut writer => {}
    }
    writer.abort();
    let _ = hub.send(HubMsg::Disconnect { id });
}
