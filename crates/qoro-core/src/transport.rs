//! Network transport loop: TLS WebSocket control plane, authenticated UDP 443 relay,
//! 15s adaptive keepalive, automatic WSS/TCP audio fallback, and exponential reconnect.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use qoro_protocol::{
    ClientControlMsg, Direction, PacketType, ReplayWindow, RoomPeer, ServerControlMsg,
    SessionCipher, FLAG_FEC, FLAG_PTT, FLAG_SPEAKING,
};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

use crate::cues::CueKind;
use crate::error::CoreError;

static TLS_PROVIDER_INIT: Once = Once::new();

/// Installs the `ring` rustls `CryptoProvider` once per process so `wss://`
/// connections never panic on Android, iOS, or desktop.
#[allow(deprecated)]
pub fn ensure_tls_provider() {
    TLS_PROVIDER_INIT.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

const KEEPALIVE_IDLE_SECS: u64 = 15;
const UDP_PROBE_TIMEOUT_MS: u64 = 1500;
const UDP_RECOVERY_PROBE_SECS: u64 = 10;

/// Active media transport path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TransportMode {
    Disconnected,
    Connecting,
    Udp,
    TcpFallback,
}

/// High-level session lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
}

/// Connection parameters for joining or creating a Qoro room.
#[derive(Debug, Clone)]
pub enum RoomAction {
    Create {
        display_name: String,
        pin: Option<String>,
        max_peers: Option<u8>,
    },
    Join {
        room_code: String,
        pin: Option<String>,
        display_name: String,
    },
}

/// Decoded inbound voice frame passed from network thread to mixer/audio thread.
#[derive(Debug, Clone)]
pub struct InboundAudioPacket {
    pub sender_peer_id: u16,
    pub seq_num: u32,
    pub send_ts_ms: u32,
    pub recv_ts_ms: u32,
    pub has_fec: bool,
    pub opus_payload: Vec<u8>,
}

/// Outbound Opus frame sent from audio thread to network thread.
#[derive(Debug, Clone)]
pub struct OutboundAudioPacket {
    pub opus_payload: Vec<u8>,
    pub has_fec: bool,
    pub is_ptt: bool,
    pub is_speaking: bool,
    pub timestamp_ms: u32,
}

/// Events emitted by the transport loop to `QoroEngine`.
#[derive(Debug, Clone)]
pub enum TransportEvent {
    ConnectionStateChanged(ConnectionState, String),
    TransportModeChanged(TransportMode),
    RoomJoined {
        room_code: String,
        self_peer_id: u16,
        peers: Vec<RoomPeer>,
    },
    PeerJoined(RoomPeer),
    PeerLeft(u16),
    PeerStateChanged {
        peer_id: u16,
        muted: bool,
        speaking: bool,
    },
    AudioCue(CueKind),
    Error(String),
}

/// Commands pushed from `QoroEngine` to the transport task.
#[derive(Debug, Clone)]
pub enum TransportCommand {
    UpdateSelfState { muted: bool, speaking: bool },
    Disconnect,
}

/// Thread-safe network metrics updated by transport task.
#[derive(Default)]
pub struct NetworkMetrics {
    pub rtt_ms: AtomicU32,
    pub tx_bytes_accum: AtomicU32,
    pub rx_bytes_accum: AtomicU32,
}

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

fn validate_authority(authority: &str) -> Result<String, CoreError> {
    if authority.is_empty()
        || !authority.is_ascii()
        || authority
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '@' | '?' | '#' | '\\'))
    {
        return Err(CoreError::InvalidConfig(
            "Gecersiz sunucu adresi: ornek 'ses.domain.com'".into(),
        ));
    }

    let (host, port_str) = if let Some(rest) = authority.strip_prefix('[') {
        let Some(end) = rest.find(']') else {
            return Err(CoreError::InvalidConfig(
                "Gecersiz IPv6 sunucu adresi".into(),
            ));
        };
        let ipv6 = &rest[..end];
        let after = &rest[end + 1..];
        let port = if after.is_empty() {
            None
        } else if let Some(p) = after.strip_prefix(':') {
            Some(p)
        } else {
            return Err(CoreError::InvalidConfig("Gecersiz IPv6 port bicimi".into()));
        };
        (ipv6.to_string(), port)
    } else if let Some((h, p)) = authority.split_once(':') {
        if p.contains(':') {
            return Err(CoreError::InvalidConfig(
                "IPv6 adresleri koseli parantez icinde yazilmalidir".into(),
            ));
        }
        (h.to_string(), Some(p))
    } else {
        (authority.to_string(), None)
    };

    if let Some(p) = port_str {
        let port: u16 = p
            .parse()
            .map_err(|_| CoreError::InvalidConfig("Gecersiz port numarasi".into()))?;
        if port == 0 {
            return Err(CoreError::InvalidConfig(
                "Port numarasi 1-65535 arasinda olmalidir".into(),
            ));
        }
    }

    if host.is_empty() || host.len() > 253 {
        return Err(CoreError::InvalidConfig("Gecersiz sunucu alan adi".into()));
    }

    if host.parse::<IpAddr>().is_err() {
        let valid_dns = host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        });
        if !valid_dns {
            return Err(CoreError::InvalidConfig(
                "Gecersiz sunucu adresi: alan adi veya IP girin (ornek: ses.domain.com)".into(),
            ));
        }
    }

    Ok(host)
}

/// Parses server input (`"voice.example.com"`, `"127.0.0.1:18080"`, `"wss://host/ws"`)
/// into `(ws_url, udp_host)`. Rejects plaintext WebSocket for non-loopback hosts.
pub fn resolve_endpoints(server_input: &str) -> Result<(String, String), CoreError> {
    let trimmed = server_input.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidConfig("Sunucu adresi bos olamaz".into()));
    }
    if !trimmed.is_ascii() || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(CoreError::InvalidConfig(
            "Gecersiz sunucu adresi: bosluk veya gecersiz karakter iceremez".into(),
        ));
    }

    if let Some(no_scheme) = trimmed
        .strip_prefix("wss://")
        .or_else(|| trimmed.strip_prefix("https://"))
    {
        let authority = no_scheme.split('/').next().unwrap_or(no_scheme);
        let host = validate_authority(authority)?;
        let ws_url = if no_scheme.contains('/') {
            format!("wss://{no_scheme}")
        } else {
            format!("wss://{no_scheme}/ws")
        };
        return Ok((ws_url, host));
    }

    if let Some(no_scheme) = trimmed
        .strip_prefix("ws")
        .and_then(|s| s.strip_prefix("://"))
        .or_else(|| trimmed.strip_prefix("http://"))
    {
        let authority = no_scheme.split('/').next().unwrap_or(no_scheme);
        let host = validate_authority(authority)?;
        if !is_loopback_host(&host) {
            return Err(CoreError::InvalidConfig(
                "Uzak sunucular icin guvenli baglanti (wss://) zorunludur".into(),
            ));
        }
        let local_scheme = "ws";
        let ws_url = if no_scheme.contains('/') {
            format!("{local_scheme}://{no_scheme}")
        } else {
            format!("{local_scheme}://{no_scheme}/ws")
        };
        return Ok((ws_url, host));
    }

    if trimmed.contains("://") {
        return Err(CoreError::InvalidConfig(
            "Desteklenmeyen adres protokolu (ornek: ses.domain.com)".into(),
        ));
    }

    let authority = trimmed.split('/').next().unwrap_or(trimmed);
    let host = validate_authority(authority)?;
    let scheme = if is_loopback_host(&host) { "ws" } else { "wss" };
    let ws_url = if trimmed.contains('/') {
        format!("{scheme}://{trimmed}")
    } else {
        format!("{scheme}://{trimmed}/ws")
    };
    Ok((ws_url, host))
}

/// Runs the transport loop with automatic reconnection until `Disconnect` is received.
#[allow(clippy::too_many_arguments)]
pub async fn run_transport_loop(
    server_addr: String,
    server_secret: String,
    initial_action: RoomAction,
    ui_visible: Arc<AtomicBool>,
    metrics: Arc<NetworkMetrics>,
    inbound_audio_tx: Arc<Mutex<Vec<InboundAudioPacket>>>,
    mut outbound_audio_rx: mpsc::Receiver<OutboundAudioPacket>,
    mut cmd_rx: mpsc::Receiver<TransportCommand>,
    event_tx: mpsc::UnboundedSender<TransportEvent>,
) {
    ensure_tls_provider();

    let (ws_url, udp_host) = match resolve_endpoints(&server_addr) {
        Ok(pair) => pair,
        Err(e) => {
            let _ = event_tx.send(TransportEvent::Error(e.to_string()));
            let _ = event_tx.send(TransportEvent::TransportModeChanged(
                TransportMode::Disconnected,
            ));
            let _ = event_tx.send(TransportEvent::ConnectionStateChanged(
                ConnectionState::Disconnected,
                e.to_string(),
            ));
            return;
        }
    };

    let mut current_action = initial_action;
    let mut backoff_secs = 1u64;
    let mut ever_connected = false;
    let start_instant = Instant::now();

    loop {
        let state = if ever_connected {
            ConnectionState::Reconnecting
        } else {
            ConnectionState::Connecting
        };
        let _ = event_tx.send(TransportEvent::ConnectionStateChanged(
            state,
            if ever_connected {
                "Yeniden baglaniliyor...".to_string()
            } else {
                "Sunucuya baglaniliyor...".to_string()
            },
        ));
        let _ = event_tx.send(TransportEvent::TransportModeChanged(
            TransportMode::Connecting,
        ));

        match run_single_session(
            &ws_url,
            &udp_host,
            &server_secret,
            &mut current_action,
            &mut ever_connected,
            start_instant,
            &ui_visible,
            &metrics,
            &inbound_audio_tx,
            &mut outbound_audio_rx,
            &mut cmd_rx,
            &event_tx,
        )
        .await
        {
            SessionExit::UserDisconnected => {
                let _ = event_tx.send(TransportEvent::TransportModeChanged(
                    TransportMode::Disconnected,
                ));
                let _ = event_tx.send(TransportEvent::ConnectionStateChanged(
                    ConnectionState::Disconnected,
                    "Baglanti kesildi".to_string(),
                ));
                return;
            }
            SessionExit::FatalAuthError(msg) => {
                let _ = event_tx.send(TransportEvent::Error(msg.clone()));
                let _ = event_tx.send(TransportEvent::TransportModeChanged(
                    TransportMode::Disconnected,
                ));
                let _ = event_tx.send(TransportEvent::ConnectionStateChanged(
                    ConnectionState::Disconnected,
                    msg,
                ));
                return;
            }
            SessionExit::TransientDrop(reason) => {
                // If initial connection never succeeded (wrong address, server offline, DNS failure),
                // report the error cleanly instead of looping forever.
                if !ever_connected {
                    let _ = event_tx.send(TransportEvent::Error(reason.clone()));
                    let _ = event_tx.send(TransportEvent::TransportModeChanged(
                        TransportMode::Disconnected,
                    ));
                    let _ = event_tx.send(TransportEvent::ConnectionStateChanged(
                        ConnectionState::Disconnected,
                        reason,
                    ));
                    return;
                }

                tracing::warn!("transport dropped: {reason}; retrying in {backoff_secs}s");
                // Drain stale outbound audio while disconnected
                while outbound_audio_rx.try_recv().is_ok() {}
                let sleep = tokio::time::sleep(Duration::from_secs(backoff_secs));
                tokio::pin!(sleep);
                loop {
                    tokio::select! {
                        _ = &mut sleep => break,
                        cmd = cmd_rx.recv() => {
                            if matches!(cmd, Some(TransportCommand::Disconnect) | None) {
                                let _ = event_tx.send(TransportEvent::TransportModeChanged(TransportMode::Disconnected));
                                let _ = event_tx.send(TransportEvent::ConnectionStateChanged(ConnectionState::Disconnected, "Baglanti kesildi".to_string()));
                                return;
                            }
                        }
                    }
                }
                backoff_secs = (backoff_secs * 2).min(10);
            }
        }
    }
}

enum SessionExit {
    UserDisconnected,
    FatalAuthError(String),
    TransientDrop(String),
}

struct SessionCryptoState {
    session_id: u64,
    peer_id: u16,
    cipher: SessionCipher,
    replay_windows: HashMap<(u16, u8), ReplayWindow>,
    audio_seq: u32,
    ping_seq: u32,
    keepalive_seq: u32,
}

#[allow(clippy::too_many_arguments)]
async fn run_single_session(
    ws_url: &str,
    udp_host: &str,
    server_secret: &str,
    current_action: &mut RoomAction,
    ever_connected: &mut bool,
    start_instant: Instant,
    ui_visible: &Arc<AtomicBool>,
    metrics: &Arc<NetworkMetrics>,
    inbound_audio_tx: &Arc<Mutex<Vec<InboundAudioPacket>>>,
    outbound_audio_rx: &mut mpsc::Receiver<OutboundAudioPacket>,
    cmd_rx: &mut mpsc::Receiver<TransportCommand>,
    event_tx: &mpsc::UnboundedSender<TransportEvent>,
) -> SessionExit {
    let is_reconnect = *ever_connected;
    let ws_stream = tokio::select! {
        res = tokio::time::timeout(Duration::from_secs(8), connect_async(ws_url)) => {
            match res {
                Ok(Ok((stream, _))) => stream,
                Ok(Err(e)) => {
                    return SessionExit::TransientDrop(format!("Sunucuya baglanilamadi: {e}"));
                }
                Err(_) => {
                    return SessionExit::TransientDrop("Sunucu yanit vermedi (zaman asimi)".into());
                }
            }
        }
        cmd = cmd_rx.recv() => {
            if matches!(cmd, Some(TransportCommand::Disconnect) | None) {
                return SessionExit::UserDisconnected;
            }
            return SessionExit::TransientDrop("Baglanti iptal edildi".into());
        }
    };
    let (mut ws_sink, mut ws_stream) = ws_stream.split();

    // 1. Authenticate
    let auth_json = serde_json::to_string(&ClientControlMsg::Authenticate {
        server_secret: server_secret.to_string(),
    })
    .unwrap_or_default();
    if ws_sink.send(Message::Text(auth_json.into())).await.is_err() {
        return SessionExit::TransientDrop("Kimlik dogrulama gonderilemedi".into());
    }

    let auth_reply = tokio::select! {
        reply = read_ws_control(&mut ws_stream) => reply,
        cmd = cmd_rx.recv() => {
            if matches!(cmd, Some(TransportCommand::Disconnect) | None) {
                let _ = ws_sink.close().await;
                return SessionExit::UserDisconnected;
            }
            Err("Baglanti iptal edildi".into())
        }
    };
    match auth_reply {
        Ok(ServerControlMsg::Authenticated { .. }) => {}
        Ok(ServerControlMsg::Error { code, message }) => {
            if code == "unauthorized" || code == "unauthenticated" {
                return SessionExit::FatalAuthError(message);
            }
            return SessionExit::TransientDrop(message);
        }
        Ok(other) => {
            return SessionExit::TransientDrop(format!("Beklenmeyen sunucu yaniti: {other:?}"));
        }
        Err(e) => return SessionExit::TransientDrop(e),
    }

    // 2. Create or Join room
    let room_cmd = match current_action {
        RoomAction::Create {
            display_name,
            pin,
            max_peers,
        } => ClientControlMsg::CreateRoom {
            display_name: display_name.clone(),
            pin: pin.clone(),
            max_peers: *max_peers,
        },
        RoomAction::Join {
            room_code,
            pin,
            display_name,
        } => ClientControlMsg::JoinRoom {
            room_code: room_code.clone(),
            pin: pin.clone(),
            display_name: display_name.clone(),
        },
    };
    let room_json = serde_json::to_string(&room_cmd).unwrap_or_default();
    if ws_sink.send(Message::Text(room_json.into())).await.is_err() {
        return SessionExit::TransientDrop("Oda istegi gonderilemedi".into());
    }

    let join_reply = tokio::select! {
        reply = read_ws_control(&mut ws_stream) => reply,
        cmd = cmd_rx.recv() => {
            if matches!(cmd, Some(TransportCommand::Disconnect) | None) {
                let _ = ws_sink.close().await;
                return SessionExit::UserDisconnected;
            }
            Err("Baglanti iptal edildi".into())
        }
    };
    let (room_code, self_peer_id, session_id, key, salt, udp_port, peers) = match join_reply {
        Ok(ServerControlMsg::RoomJoined {
            room_code,
            peer_id,
            session_id,
            session_key_hex,
            session_salt_hex,
            udp_port,
            peers,
        }) => {
            let Ok(key_vec) = hex::decode(&session_key_hex) else {
                return SessionExit::TransientDrop("invalid session key hex".into());
            };
            let Ok(salt_vec) = hex::decode(&session_salt_hex) else {
                return SessionExit::TransientDrop("invalid session salt hex".into());
            };
            let (Ok(key), Ok(salt)) = (key_vec.try_into(), salt_vec.try_into()) else {
                return SessionExit::TransientDrop("invalid session key length".into());
            };
            (room_code, peer_id, session_id, key, salt, udp_port, peers)
        }
        Ok(ServerControlMsg::Error { code, message }) => {
            if code == "invalid_pin" || code == "room_not_found" || code == "room_full" {
                return SessionExit::FatalAuthError(message);
            }
            return SessionExit::TransientDrop(message);
        }
        Ok(other) => {
            return SessionExit::TransientDrop(format!("Beklenmeyen oda yaniti: {other:?}"));
        }
        Err(e) => return SessionExit::TransientDrop(e),
    };

    *ever_connected = true;

    // If we created a room and later reconnect, re-join the created room code automatically
    if let RoomAction::Create {
        display_name, pin, ..
    } = current_action
    {
        *current_action = RoomAction::Join {
            room_code: room_code.clone(),
            pin: pin.clone(),
            display_name: display_name.clone(),
        };
    }

    let _ = event_tx.send(TransportEvent::ConnectionStateChanged(
        ConnectionState::Connected,
        format!("Room {room_code}"),
    ));
    let _ = event_tx.send(TransportEvent::RoomJoined {
        room_code: room_code.clone(),
        self_peer_id,
        peers,
    });
    if is_reconnect {
        let _ = event_tx.send(TransportEvent::AudioCue(CueKind::Reconnected));
    }

    let mut crypto = SessionCryptoState {
        session_id,
        peer_id: self_peer_id,
        cipher: SessionCipher::new(key, salt),
        replay_windows: HashMap::new(),
        audio_seq: 0,
        ping_seq: 0,
        keepalive_seq: 0,
    };

    // 3. Resolve UDP remote target and bind local UDP socket matching address family
    let udp_target: Option<SocketAddr> = tokio::net::lookup_host((udp_host, udp_port))
        .await
        .ok()
        .and_then(|mut addrs| addrs.next());

    let udp_socket: Option<UdpSocket> = match udp_target {
        Some(target) => {
            let bind_addr = if target.is_ipv6() {
                "[::]:0"
            } else {
                "0.0.0.0:0"
            };
            UdpSocket::bind(bind_addr).await.ok()
        }
        None => None,
    };

    // Initial UDP reachability probe
    let mut mode = TransportMode::TcpFallback;
    if let (Some(sock), Some(target)) = (&udp_socket, udp_target) {
        if send_udp_ping(sock, target, &mut crypto, start_instant).await {
            let mut probe_buf = [0u8; 256];
            if let Ok(Ok((n, _))) = tokio::time::timeout(
                Duration::from_millis(UDP_PROBE_TIMEOUT_MS),
                sock.recv_from(&mut probe_buf),
            )
            .await
            {
                if handle_inbound_wire(
                    &probe_buf[..n],
                    &mut crypto,
                    start_instant,
                    metrics,
                    inbound_audio_tx,
                )
                .is_pong()
                {
                    mode = TransportMode::Udp;
                }
            }
        }
    }

    let _ = event_tx.send(TransportEvent::TransportModeChanged(mode));
    if mode == TransportMode::TcpFallback {
        let _ = send_ws_keepalive(&mut ws_sink, &mut crypto, start_instant).await;
    }

    let mut keepalive_tick = tokio::time::interval(Duration::from_secs(KEEPALIVE_IDLE_SECS));
    keepalive_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let mut ping_tick = tokio::time::interval(Duration::from_secs(4));
    ping_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let mut udp_probe_tick = tokio::time::interval(Duration::from_secs(UDP_RECOVERY_PROBE_SECS));
    udp_probe_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let mut udp_buf = [0u8; qoro_protocol::MAX_PACKET_SIZE + 64];
    let mut last_tx_at = Instant::now();
    let mut last_udp_pong_at = Instant::now();

    loop {
        tokio::select! {
            // 1. Outbound audio from DSP thread
            maybe_pkt = outbound_audio_rx.recv() => {
                let Some(pkt) = maybe_pkt else {
                    return SessionExit::UserDisconnected;
                };
                crypto.audio_seq = crypto.audio_seq.wrapping_add(1);
                let mut flags = 0u8;
                if pkt.has_fec { flags |= FLAG_FEC; }
                if pkt.is_ptt { flags |= FLAG_PTT; }
                if pkt.is_speaking { flags |= FLAG_SPEAKING; }

                if let Ok(wire) = crypto.cipher.seal_packet(
                    Direction::ClientToServer,
                    flags,
                    PacketType::Audio,
                    crypto.session_id,
                    crypto.peer_id,
                    crypto.audio_seq,
                    pkt.timestamp_ms,
                    &pkt.opus_payload,
                ) {
                    metrics.tx_bytes_accum.fetch_add(wire.len() as u32, Ordering::Relaxed);
                    last_tx_at = Instant::now();
                    if mode == TransportMode::Udp {
                        if let (Some(sock), Some(target)) = (&udp_socket, udp_target) {
                            let _ = sock.send_to(&wire, target).await;
                        }
                    } else if ws_sink.send(Message::Binary(wire.into())).await.is_err() {
                        return SessionExit::TransientDrop("WS send error".into());
                    }
                }
            }

            // 2. Inbound UDP packets
            res = async {
                match &udp_socket {
                    Some(sock) => sock.recv_from(&mut udp_buf).await,
                    None => std::future::pending().await,
                }
            } => {
                if let Ok((n, _)) = res {
                    let outcome = handle_inbound_wire(
                        &udp_buf[..n],
                        &mut crypto,
                        start_instant,
                        metrics,
                        inbound_audio_tx,
                    );
                    if outcome.is_pong() {
                        last_udp_pong_at = Instant::now();
                        if mode == TransportMode::TcpFallback {
                            mode = TransportMode::Udp;
                            let _ = event_tx.send(TransportEvent::TransportModeChanged(mode));
                            if let (Some(sock), Some(target)) = (&udp_socket, udp_target) {
                                let _ = send_udp_keepalive(sock, target, &mut crypto, start_instant).await;
                            }
                        }
                    }
                }
            }

            // 3. Inbound WebSocket messages (control & TCP fallback audio)
            ws_item = ws_stream.next() => {
                match ws_item {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(msg) = serde_json::from_str::<ServerControlMsg>(&text) {
                            match msg {
                                ServerControlMsg::PeerJoined { peer } => {
                                    let _ = event_tx.send(TransportEvent::AudioCue(CueKind::PeerJoin));
                                    let _ = event_tx.send(TransportEvent::PeerJoined(peer));
                                }
                                ServerControlMsg::PeerLeft { peer_id } => {
                                    let _ = event_tx.send(TransportEvent::AudioCue(CueKind::PeerLeave));
                                    let _ = event_tx.send(TransportEvent::PeerLeft(peer_id));
                                }
                                ServerControlMsg::PeerStateChanged { peer_id, muted, speaking } => {
                                    let _ = event_tx.send(TransportEvent::PeerStateChanged { peer_id, muted, speaking });
                                }
                                ServerControlMsg::Error { message, .. } => {
                                    let _ = event_tx.send(TransportEvent::Error(message));
                                }
                                ServerControlMsg::ControlPong { .. }
                                | ServerControlMsg::Authenticated { .. }
                                | ServerControlMsg::RoomJoined { .. } => {}
                            }
                        }
                    }
                    Some(Ok(Message::Binary(bin))) => {
                        let outcome = handle_inbound_wire(
                            &bin,
                            &mut crypto,
                            start_instant,
                            metrics,
                            inbound_audio_tx,
                        );
                        if outcome.is_pong() {
                            // Keepalive/RTT updated over WS fallback
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        return SessionExit::TransientDrop("WebSocket closed".into());
                    }
                    Some(Err(e)) => {
                        return SessionExit::TransientDrop(format!("WebSocket error: {e}"));
                    }
                    Some(Ok(_)) => {}
                }
            }

            // 4. Commands from QoroEngine
            cmd = cmd_rx.recv() => {
                match cmd {
                    Some(TransportCommand::UpdateSelfState { muted, speaking }) => {
                        let json = serde_json::to_string(&ClientControlMsg::UpdateSelfState { muted, speaking })
                            .unwrap_or_default();
                        let _ = ws_sink.send(Message::Text(json.into())).await;
                    }
                    Some(TransportCommand::Disconnect) | None => {
                        let json = serde_json::to_string(&ClientControlMsg::LeaveRoom).unwrap_or_default();
                        let _ = ws_sink.send(Message::Text(json.into())).await;
                        let _ = ws_sink.close().await;
                        return SessionExit::UserDisconnected;
                    }
                }
            }

            // 5. 15-second idle NAT keepalive
            _ = keepalive_tick.tick() => {
                if last_tx_at.elapsed() >= Duration::from_secs(KEEPALIVE_IDLE_SECS) {
                    last_tx_at = Instant::now();
                    if mode == TransportMode::Udp {
                        if let (Some(sock), Some(target)) = (&udp_socket, udp_target) {
                            let _ = send_udp_keepalive(sock, target, &mut crypto, start_instant).await;
                        }
                    } else if send_ws_keepalive(&mut ws_sink, &mut crypto, start_instant).await.is_err() {
                        return SessionExit::TransientDrop("WS keepalive failed".into());
                    }
                }
            }

            // 6. Lightweight RTT Ping (4s when UI visible, 15s when backgrounded)
            _ = ping_tick.tick() => {
                let ui_up = ui_visible.load(Ordering::Relaxed);
                let interval = if ui_up { Duration::from_secs(4) } else { Duration::from_secs(15) };
                if last_udp_pong_at.elapsed() >= interval {
                    if mode == TransportMode::Udp {
                        if let (Some(sock), Some(target)) = (&udp_socket, udp_target) {
                            let _ = send_udp_ping(sock, target, &mut crypto, start_instant).await;
                            // If UDP stops answering for > 12s while probing, fall back seamlessly
                            if last_udp_pong_at.elapsed() >= Duration::from_secs(12) {
                                mode = TransportMode::TcpFallback;
                                let _ = event_tx.send(TransportEvent::TransportModeChanged(mode));
                                let _ = send_ws_keepalive(&mut ws_sink, &mut crypto, start_instant).await;
                            }
                        }
                    } else {
                        let _ = send_ws_ping(&mut ws_sink, &mut crypto, start_instant).await;
                    }
                }
            }

            // 7. Periodic UDP recovery probe when running in TCP fallback
            _ = udp_probe_tick.tick() => {
                if mode == TransportMode::TcpFallback {
                    if let (Some(sock), Some(target)) = (&udp_socket, udp_target) {
                        let _ = send_udp_ping(sock, target, &mut crypto, start_instant).await;
                    }
                }
            }
        }
    }
}

enum WireOutcome {
    Ignored,
    Audio,
    Pong,
}

impl WireOutcome {
    fn is_pong(&self) -> bool {
        matches!(self, Self::Pong)
    }
}

fn handle_inbound_wire(
    raw: &[u8],
    crypto: &mut SessionCryptoState,
    start_instant: Instant,
    metrics: &NetworkMetrics,
    inbound_audio_tx: &Arc<Mutex<Vec<InboundAudioPacket>>>,
) -> WireOutcome {
    let Ok(header) = qoro_protocol::PacketHeader::decode(raw) else {
        return WireOutcome::Ignored;
    };
    if header.session_id != crypto.session_id {
        return WireOutcome::Ignored;
    }

    let replay_key = (header.sender_peer_id, header.packet_type as u8);
    let replay_ok = crypto
        .replay_windows
        .get(&replay_key)
        .map(|rw| rw.would_accept(header.seq_num))
        .unwrap_or(true);
    if !replay_ok {
        return WireOutcome::Ignored;
    }

    let Ok((verified_hdr, plaintext)) = crypto.cipher.open_packet(Direction::ServerToClient, raw)
    else {
        return WireOutcome::Ignored;
    };

    let rw = crypto
        .replay_windows
        .entry((verified_hdr.sender_peer_id, verified_hdr.packet_type as u8))
        .or_default();
    if !rw.accept(verified_hdr.seq_num) {
        return WireOutcome::Ignored;
    }

    let now_ms = start_instant.elapsed().as_millis() as u32;
    metrics
        .rx_bytes_accum
        .fetch_add(raw.len() as u32, Ordering::Relaxed);

    match verified_hdr.packet_type {
        PacketType::Pong => {
            let rtt = now_ms.saturating_sub(verified_hdr.timestamp_ms);
            metrics.rtt_ms.store(rtt, Ordering::Relaxed);
            WireOutcome::Pong
        }
        PacketType::Audio => {
            if let Ok(mut queue) = inbound_audio_tx.lock() {
                if queue.len() < 128 {
                    queue.push(InboundAudioPacket {
                        sender_peer_id: verified_hdr.sender_peer_id,
                        seq_num: verified_hdr.seq_num,
                        send_ts_ms: verified_hdr.timestamp_ms,
                        recv_ts_ms: now_ms,
                        has_fec: (verified_hdr.flags() & FLAG_FEC) != 0,
                        opus_payload: plaintext,
                    });
                }
            }
            WireOutcome::Audio
        }
        PacketType::Ping | PacketType::Keepalive => WireOutcome::Ignored,
    }
}

async fn send_udp_ping(
    sock: &UdpSocket,
    target: SocketAddr,
    crypto: &mut SessionCryptoState,
    start_instant: Instant,
) -> bool {
    crypto.ping_seq = crypto.ping_seq.wrapping_add(1);
    let ts_ms = start_instant.elapsed().as_millis() as u32;
    if let Ok(wire) = crypto.cipher.seal_packet(
        Direction::ClientToServer,
        0,
        PacketType::Ping,
        crypto.session_id,
        crypto.peer_id,
        crypto.ping_seq,
        ts_ms,
        &[],
    ) {
        sock.send_to(&wire, target).await.is_ok()
    } else {
        false
    }
}

async fn send_udp_keepalive(
    sock: &UdpSocket,
    target: SocketAddr,
    crypto: &mut SessionCryptoState,
    start_instant: Instant,
) -> bool {
    crypto.keepalive_seq = crypto.keepalive_seq.wrapping_add(1);
    let ts_ms = start_instant.elapsed().as_millis() as u32;
    if let Ok(wire) = crypto.cipher.seal_packet(
        Direction::ClientToServer,
        0,
        PacketType::Keepalive,
        crypto.session_id,
        crypto.peer_id,
        crypto.keepalive_seq,
        ts_ms,
        &[],
    ) {
        sock.send_to(&wire, target).await.is_ok()
    } else {
        false
    }
}

async fn send_ws_ping<S>(
    ws_sink: &mut S,
    crypto: &mut SessionCryptoState,
    start_instant: Instant,
) -> Result<(), ()>
where
    S: SinkExt<Message> + Unpin,
{
    crypto.ping_seq = crypto.ping_seq.wrapping_add(1);
    let ts_ms = start_instant.elapsed().as_millis() as u32;
    let wire = crypto
        .cipher
        .seal_packet(
            Direction::ClientToServer,
            0,
            PacketType::Ping,
            crypto.session_id,
            crypto.peer_id,
            crypto.ping_seq,
            ts_ms,
            &[],
        )
        .map_err(|_| ())?;
    ws_sink
        .send(Message::Binary(wire.into()))
        .await
        .map_err(|_| ())
}

async fn send_ws_keepalive<S>(
    ws_sink: &mut S,
    crypto: &mut SessionCryptoState,
    start_instant: Instant,
) -> Result<(), ()>
where
    S: SinkExt<Message> + Unpin,
{
    crypto.keepalive_seq = crypto.keepalive_seq.wrapping_add(1);
    let ts_ms = start_instant.elapsed().as_millis() as u32;
    let wire = crypto
        .cipher
        .seal_packet(
            Direction::ClientToServer,
            0,
            PacketType::Keepalive,
            crypto.session_id,
            crypto.peer_id,
            crypto.keepalive_seq,
            ts_ms,
            &[],
        )
        .map_err(|_| ())?;
    ws_sink
        .send(Message::Binary(wire.into()))
        .await
        .map_err(|_| ())
}

async fn read_ws_control<S>(ws_stream: &mut S) -> Result<ServerControlMsg, String>
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    loop {
        let item = tokio::time::timeout(Duration::from_secs(6), ws_stream.next())
            .await
            .map_err(|_| "control response timeout".to_string())?;
        match item {
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str::<ServerControlMsg>(&text)
                    .map_err(|e| format!("invalid control JSON: {e}"));
            }
            Some(Ok(Message::Close(_))) | None => {
                return Err("WebSocket closed during handshake".into());
            }
            Some(Err(e)) => return Err(format!("WebSocket error: {e}")),
            Some(Ok(_)) => {}
        }
    }
}
