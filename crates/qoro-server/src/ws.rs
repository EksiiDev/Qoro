//! Axum HTTP/WebSocket control plane and WSS/TCP media fallback endpoint.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use qoro_protocol::{ClientControlMsg, ServerControlMsg};
use serde_json::json;
use tokio::sync::mpsc;

use crate::state::AppState;

/// Builds the Axum router with `/health` and `/ws`.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/ws", get(ws_upgrade_handler))
        .with_state(state)
}

async fn health_handler() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(json!({ "status": "ok", "service": "qoro-server" })),
    )
}

async fn ws_upgrade_handler(
    ws: WebSocketUpgrade,
    ConnectInfo(peer_addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    // Only trust X-Forwarded-For from a local reverse proxy (Caddy on loopback),
    // and read the rightmost proxy-appended IP so clients cannot spoof rate-limit keys.
    let client_ip = if peer_addr.ip().is_loopback() {
        headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.rsplit(',').next())
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or_else(|| peer_addr.ip())
    } else {
        peer_addr.ip()
    };

    if !state.check_rate_limit(client_ip).await {
        return (StatusCode::TOO_MANY_REQUESTS, "rate limit exceeded").into_response();
    }

    ws.max_message_size(64 * 1024)
        .on_upgrade(move |socket| handle_ws_connection(socket, state))
}

async fn handle_ws_connection(socket: WebSocket, state: Arc<AppState>) {
    let (mut ws_sender, mut ws_receiver) = socket.split();
    let (tx, mut rx) = mpsc::channel::<Message>(AppState::ws_queue_capacity());

    let writer_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if ws_sender.send(msg).await.is_err() {
                break;
            }
        }
    });

    let mut authenticated = false;
    let mut active_session_id: Option<u64> = None;
    let auth_deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);

    loop {
        let next_msg = if authenticated {
            ws_receiver.next().await
        } else {
            match tokio::time::timeout_at(auth_deadline, ws_receiver.next()).await {
                Ok(item) => item,
                Err(_) => {
                    send_error(&tx, "auth_timeout", "authentication timeout").await;
                    break;
                }
            }
        };

        let Some(Ok(msg)) = next_msg else {
            break;
        };
        match msg {
            Message::Text(text) => {
                let parsed: Result<ClientControlMsg, _> = serde_json::from_str(&text);
                let Ok(cmd) = parsed else {
                    send_error(&tx, "bad_json", "malformed control message").await;
                    continue;
                };

                if !authenticated {
                    match cmd {
                        ClientControlMsg::Authenticate { server_secret } => {
                            if state.verify_server_secret(&server_secret) {
                                authenticated = true;
                                send_msg(
                                    &tx,
                                    &ServerControlMsg::Authenticated {
                                        server_version: env!("CARGO_PKG_VERSION").to_string(),
                                    },
                                )
                                .await;
                            } else {
                                send_error(&tx, "unauthorized", "invalid server secret").await;
                                break;
                            }
                        }
                        _ => {
                            send_error(&tx, "unauthenticated", "authenticate first").await;
                            break;
                        }
                    }
                    continue;
                }

                match cmd {
                    ClientControlMsg::Authenticate { .. } => {
                        send_msg(
                            &tx,
                            &ServerControlMsg::Authenticated {
                                server_version: env!("CARGO_PKG_VERSION").to_string(),
                            },
                        )
                        .await;
                    }
                    ClientControlMsg::CreateRoom {
                        display_name,
                        pin,
                        max_peers,
                    } => {
                        if let Some(old_sid) = active_session_id.take() {
                            state.leave_session(old_sid).await;
                        }
                        match state
                            .create_room(display_name, pin, max_peers, tx.clone())
                            .await
                        {
                            Ok((joined_msg, sid)) => {
                                active_session_id = Some(sid);
                                send_msg(&tx, &joined_msg).await;
                            }
                            Err((code, msg)) => send_error(&tx, code, &msg).await,
                        }
                    }
                    ClientControlMsg::JoinRoom {
                        room_code,
                        pin,
                        display_name,
                    } => {
                        if let Some(old_sid) = active_session_id.take() {
                            state.leave_session(old_sid).await;
                        }
                        match state
                            .join_room(&room_code, pin, display_name, tx.clone())
                            .await
                        {
                            Ok((joined_msg, sid)) => {
                                active_session_id = Some(sid);
                                send_msg(&tx, &joined_msg).await;
                            }
                            Err((code, msg)) => send_error(&tx, code, &msg).await,
                        }
                    }
                    ClientControlMsg::LeaveRoom => {
                        if let Some(sid) = active_session_id.take() {
                            state.leave_session(sid).await;
                        }
                    }
                    ClientControlMsg::UpdateSelfState { muted, speaking } => {
                        if let Some(sid) = active_session_id {
                            state.update_peer_state(sid, muted, speaking).await;
                        }
                    }
                    ClientControlMsg::ControlPing { ts_ms } => {
                        send_msg(&tx, &ServerControlMsg::ControlPong { ts_ms }).await;
                    }
                }
            }
            Message::Binary(bytes) => {
                if !authenticated {
                    break;
                }
                if let Some(sid) = active_session_id {
                    state.handle_wire_packet(&bytes, None, Some(sid)).await;
                }
            }
            Message::Close(_) => break,
            Message::Ping(_) | Message::Pong(_) => {}
        }
    }

    if let Some(sid) = active_session_id {
        state.leave_session(sid).await;
    }
    drop(tx);
    let _ = writer_task.await;
}

async fn send_msg(tx: &mpsc::Sender<Message>, msg: &ServerControlMsg) {
    if let Ok(json) = serde_json::to_string(msg) {
        let _ = tx.send(Message::Text(json.into())).await;
    }
}

async fn send_error(tx: &mpsc::Sender<Message>, code: &str, message: &str) {
    send_msg(
        tx,
        &ServerControlMsg::Error {
            code: code.to_string(),
            message: message.to_string(),
        },
    )
    .await;
}
