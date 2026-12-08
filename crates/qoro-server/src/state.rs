//! Concurrent room registry, per-session ciphers, PIN verification, and rate limiting.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use axum::extract::ws::Message;
use qoro_protocol::{
    Direction, PacketHeader, PacketType, ReplayWindow, RoomPeer, ServerControlMsg, SessionCipher,
};
use rand::rngs::OsRng;
use rand::RngCore;
use subtle::ConstantTimeEq;
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, RwLock};

use crate::config::ServerConfig;

/// Bounded per-client control/fallback queue capacity.
const WS_QUEUE_CAPACITY: usize = 128;

/// Maximum concurrent active rooms per server instance (prevents memory exhaustion).
const MAX_ROOMS: usize = 512;

/// Maximum accepted room PIN length before Argon2id hashing (prevents CPU DoS).
const MAX_PIN_LEN: usize = 64;

/// Unambiguous alphabet for 6-character room codes.
const ROOM_CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Debug)]
struct RateBucket {
    tokens: f64,
    last_refill: Instant,
}

/// Simple token-bucket rate limiter keyed by client IP address.
#[derive(Debug, Default)]
pub struct RateLimiter {
    buckets: HashMap<IpAddr, RateBucket>,
}

impl RateLimiter {
    /// Checks and consumes one request token for `ip`.
    pub fn allow(&mut self, ip: IpAddr) -> bool {
        const MAX_TOKENS: f64 = 20.0;
        const REFILL_PER_SEC: f64 = 0.5;

        let now = Instant::now();
        let entry = self.buckets.entry(ip).or_insert(RateBucket {
            tokens: MAX_TOKENS,
            last_refill: now,
        });
        let elapsed = now.duration_since(entry.last_refill).as_secs_f64();
        entry.tokens = (entry.tokens + elapsed * REFILL_PER_SEC).min(MAX_TOKENS);
        entry.last_refill = now;

        if entry.tokens >= 1.0 {
            entry.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// Removes stale buckets older than 10 minutes.
    pub fn prune(&mut self) {
        let now = Instant::now();
        self.buckets
            .retain(|_, b| now.duration_since(b.last_refill) < Duration::from_secs(600));
    }
}

/// Active authenticated voice session inside a room.
pub struct SessionEntry {
    pub session_id: u64,
    pub peer_id: u16,
    pub room_code: String,
    pub display_name: String,
    pub muted: bool,
    pub speaking: bool,
    pub cipher: SessionCipher,
    pub rx_replay: [ReplayWindow; 4],
    pub pong_seq: u32,
    pub current_udp_addr: Option<SocketAddr>,
    pub prefer_tcp_fallback: bool,
    pub last_seen: Instant,
    pub ws_tx: mpsc::Sender<Message>,
}

/// Room state holding active peer session IDs and optional PIN hash.
pub struct Room {
    pub code: String,
    pub pin_hash: Option<String>,
    pub max_peers: u8,
    pub next_peer_id: u16,
    pub session_ids: Vec<u64>,
}

struct Registry {
    rooms: HashMap<String, Room>,
    sessions: HashMap<u64, SessionEntry>,
}

/// Thread-safe shared state for both the WebSocket control server and UDP relay.
pub struct AppState {
    pub config: ServerConfig,
    secret_digest: [u8; 32],
    registry: RwLock<Registry>,
    rate_limiter: RwLock<RateLimiter>,
    udp_socket: RwLock<Option<Arc<UdpSocket>>>,
    actual_udp_port: RwLock<u16>,
}

impl AppState {
    /// Initializes shared server state from `config`.
    pub fn new(config: ServerConfig) -> Arc<Self> {
        let secret_digest = *blake3::hash(config.server_secret.as_bytes()).as_bytes();
        let default_port = config
            .public_udp_port
            .unwrap_or_else(|| config.udp_bind.port());
        Arc::new(Self {
            config,
            secret_digest,
            registry: RwLock::new(Registry {
                rooms: HashMap::new(),
                sessions: HashMap::new(),
            }),
            rate_limiter: RwLock::new(RateLimiter::default()),
            udp_socket: RwLock::new(None),
            actual_udp_port: RwLock::new(default_port),
        })
    }

    /// Registers the bound UDP socket used for relaying and probing.
    pub async fn set_udp_socket(&self, socket: Arc<UdpSocket>) {
        if self.config.public_udp_port.is_none() {
            if let Ok(addr) = socket.local_addr() {
                *self.actual_udp_port.write().await = addr.port();
            }
        }
        *self.udp_socket.write().await = Some(socket);
    }

    /// Returns the UDP port advertised to clients upon room join.
    pub async fn advertised_udp_port(&self) -> u16 {
        *self.actual_udp_port.read().await
    }

    /// Checks IP-based rate limiting.
    pub async fn check_rate_limit(&self, ip: IpAddr) -> bool {
        self.rate_limiter.write().await.allow(ip)
    }

    /// Constant-time verification of `QORO_SERVER_SECRET`.
    pub fn verify_server_secret(&self, candidate: &str) -> bool {
        let digest = *blake3::hash(candidate.as_bytes()).as_bytes();
        bool::from(digest.ct_eq(&self.secret_digest))
    }

    /// Creates a new room and immediately joins the creator as peer #1.
    pub async fn create_room(
        &self,
        display_name: String,
        pin: Option<String>,
        max_peers: Option<u8>,
        ws_tx: mpsc::Sender<Message>,
    ) -> Result<(ServerControlMsg, u64), (&'static str, String)> {
        let display_name = sanitize_display_name(&display_name);
        let pin_hash = match pin.filter(|p| !p.trim().is_empty()) {
            Some(raw_pin) => {
                if raw_pin.len() > MAX_PIN_LEN {
                    return Err(("invalid_pin", "room PIN exceeds maximum length".to_string()));
                }
                Some(
                    hash_pin_async(raw_pin)
                        .await
                        .map_err(|_| ("internal", "failed to hash room pin".to_string()))?,
                )
            }
            None => None,
        };

        let room_limit = max_peers
            .unwrap_or(self.config.max_peers_per_room)
            .clamp(2, self.config.max_peers_per_room);

        let mut reg = self.registry.write().await;
        if reg.rooms.len() >= MAX_ROOMS {
            return Err(("server_full", "server room capacity reached".to_string()));
        }
        let room_code = generate_unique_room_code(&reg.rooms);
        let (session_id, key, salt) = generate_session_secrets(&reg.sessions);

        let peer_id = 1u16;
        let peer_snapshot = RoomPeer {
            peer_id,
            display_name: display_name.clone(),
            muted: false,
            speaking: false,
        };

        reg.rooms.insert(
            room_code.clone(),
            Room {
                code: room_code.clone(),
                pin_hash,
                max_peers: room_limit,
                next_peer_id: 2,
                session_ids: vec![session_id],
            },
        );

        reg.sessions.insert(
            session_id,
            SessionEntry {
                session_id,
                peer_id,
                room_code: room_code.clone(),
                display_name,
                muted: false,
                speaking: false,
                cipher: SessionCipher::new(key, salt),
                rx_replay: Default::default(),
                pong_seq: 0,
                current_udp_addr: None,
                prefer_tcp_fallback: false,
                last_seen: Instant::now(),
                ws_tx,
            },
        );

        let udp_port = *self.actual_udp_port.read().await;
        Ok((
            ServerControlMsg::RoomJoined {
                room_code,
                peer_id,
                session_id,
                session_key_hex: hex::encode(key),
                session_salt_hex: hex::encode(salt),
                udp_port,
                peers: vec![peer_snapshot],
            },
            session_id,
        ))
    }

    /// Joins an existing room after verifying room code, capacity, and optional PIN.
    pub async fn join_room(
        &self,
        room_code: &str,
        pin: Option<String>,
        display_name: String,
        ws_tx: mpsc::Sender<Message>,
    ) -> Result<(ServerControlMsg, u64), (&'static str, String)> {
        let code = room_code.trim().to_uppercase();
        let display_name = sanitize_display_name(&display_name);

        let stored_hash = {
            let reg = self.registry.read().await;
            let room = reg
                .rooms
                .get(&code)
                .ok_or(("room_not_found", "room does not exist".to_string()))?;
            if room.session_ids.len() >= usize::from(room.max_peers) {
                return Err(("room_full", "room has reached maximum capacity".to_string()));
            }
            room.pin_hash.clone()
        };

        if let Some(expected_hash) = stored_hash {
            let candidate = pin.unwrap_or_default();
            if candidate.len() > MAX_PIN_LEN {
                return Err(("invalid_pin", "incorrect room PIN".to_string()));
            }
            let valid = verify_pin_async(candidate, expected_hash)
                .await
                .unwrap_or(false);
            if !valid {
                return Err(("invalid_pin", "incorrect room PIN".to_string()));
            }
        }

        let mut reg = self.registry.write().await;
        let (peer_id, session_id, key, salt, existing_sids) = {
            let room = reg
                .rooms
                .get(&code)
                .ok_or(("room_not_found", "room no longer exists".to_string()))?;
            if room.session_ids.len() >= usize::from(room.max_peers) {
                return Err(("room_full", "room has reached maximum capacity".to_string()));
            }
            let pid = room.next_peer_id;
            if pid == u16::MAX {
                return Err(("room_exhausted", "room peer ID space exhausted".to_string()));
            }
            (pid, 0u64, [0u8; 32], [0u8; 4], room.session_ids.clone())
        };

        let _ = (session_id, key, salt);
        let (session_id, key, salt) = generate_session_secrets(&reg.sessions);

        let room = reg.rooms.get_mut(&code).expect("room checked");
        room.next_peer_id = peer_id.saturating_add(1);
        room.session_ids.push(session_id);

        let mut peers = Vec::with_capacity(existing_sids.len() + 1);
        let mut notify_targets = Vec::with_capacity(existing_sids.len());
        for sid in existing_sids {
            if let Some(s) = reg.sessions.get(&sid) {
                peers.push(RoomPeer {
                    peer_id: s.peer_id,
                    display_name: s.display_name.clone(),
                    muted: s.muted,
                    speaking: s.speaking,
                });
                notify_targets.push(s.ws_tx.clone());
            }
        }

        let new_peer = RoomPeer {
            peer_id,
            display_name: display_name.clone(),
            muted: false,
            speaking: false,
        };
        peers.push(new_peer.clone());

        reg.sessions.insert(
            session_id,
            SessionEntry {
                session_id,
                peer_id,
                room_code: code.clone(),
                display_name,
                muted: false,
                speaking: false,
                cipher: SessionCipher::new(key, salt),
                rx_replay: Default::default(),
                pong_seq: 0,
                current_udp_addr: None,
                prefer_tcp_fallback: false,
                last_seen: Instant::now(),
                ws_tx,
            },
        );
        drop(reg);

        if let Ok(json) = serde_json::to_string(&ServerControlMsg::PeerJoined { peer: new_peer }) {
            for tx in notify_targets {
                let _ = tx.try_send(Message::Text(json.clone().into()));
            }
        }

        let udp_port = *self.actual_udp_port.read().await;
        Ok((
            ServerControlMsg::RoomJoined {
                room_code: code,
                peer_id,
                session_id,
                session_key_hex: hex::encode(key),
                session_salt_hex: hex::encode(salt),
                udp_port,
                peers,
            },
            session_id,
        ))
    }

    /// Removes a session from its room and broadcasts `PeerLeft`.
    pub async fn leave_session(&self, session_id: u64) {
        let (peer_id, notify_targets) = {
            let mut reg = self.registry.write().await;
            let Some(session) = reg.sessions.remove(&session_id) else {
                return;
            };
            let mut remaining_sids = Vec::new();
            let mut is_empty = false;
            if let Some(room) = reg.rooms.get_mut(&session.room_code) {
                room.session_ids.retain(|&id| id != session_id);
                remaining_sids = room.session_ids.clone();
                is_empty = room.session_ids.is_empty();
            }
            if is_empty {
                reg.rooms.remove(&session.room_code);
            }
            let mut targets = Vec::with_capacity(remaining_sids.len());
            for other_sid in remaining_sids {
                if let Some(other) = reg.sessions.get(&other_sid) {
                    targets.push(other.ws_tx.clone());
                }
            }
            (session.peer_id, targets)
        };

        if let Ok(json) = serde_json::to_string(&ServerControlMsg::PeerLeft { peer_id }) {
            for tx in notify_targets {
                let _ = tx.try_send(Message::Text(json.clone().into()));
            }
        }
    }

    /// Updates a peer's mute/speaking state and broadcasts it to other room members.
    pub async fn update_peer_state(&self, session_id: u64, muted: bool, speaking: bool) {
        let (peer_id, notify_targets) = {
            let mut reg = self.registry.write().await;
            let Some(session) = reg.sessions.get_mut(&session_id) else {
                return;
            };
            session.muted = muted;
            session.speaking = speaking;
            session.last_seen = Instant::now();
            let room_code = session.room_code.clone();
            let peer_id = session.peer_id;

            let mut targets = Vec::new();
            if let Some(room) = reg.rooms.get(&room_code) {
                for &sid in &room.session_ids {
                    if sid != session_id {
                        if let Some(other) = reg.sessions.get(&sid) {
                            targets.push(other.ws_tx.clone());
                        }
                    }
                }
            }
            (peer_id, targets)
        };

        if let Ok(json) = serde_json::to_string(&ServerControlMsg::PeerStateChanged {
            peer_id,
            muted,
            speaking,
        }) {
            for tx in notify_targets {
                let _ = tx.try_send(Message::Text(json.clone().into()));
            }
        }
    }

    /// Authenticates and processes an incoming binary wire packet from either UDP or WebSocket fallback.
    pub async fn handle_wire_packet(
        &self,
        raw_packet: &[u8],
        udp_src: Option<SocketAddr>,
        ws_session_id: Option<u64>,
    ) {
        let Ok(header) = PacketHeader::decode(raw_packet) else {
            return;
        };

        // Step 1: Authenticate packet BEFORE modifying roaming address or replay state.
        let auth_result = {
            let mut reg = self.registry.write().await;
            let Some(session) = reg.sessions.get_mut(&header.session_id) else {
                return;
            };
            // On WebSocket fallback, ensure the sender owns this session_id.
            if let Some(expected_sid) = ws_session_id {
                if expected_sid != header.session_id {
                    return;
                }
            }
            if header.sender_peer_id != session.peer_id {
                return;
            }
            let replay_idx = replay_slot(header.packet_type);
            if !session.rx_replay[replay_idx].would_accept(header.seq_num) {
                return;
            }
            let Ok((verified_hdr, plaintext)) = session
                .cipher
                .open_packet(Direction::ClientToServer, raw_packet)
            else {
                return;
            };
            // Commit replay acceptance & update roaming / transport preference ONLY after AEAD passes.
            if !session.rx_replay[replay_slot(verified_hdr.packet_type)]
                .accept(verified_hdr.seq_num)
            {
                return;
            }
            session.last_seen = Instant::now();
            if let Some(addr) = udp_src {
                session.current_udp_addr = Some(addr);
                session.prefer_tcp_fallback = false;
            } else {
                session.prefer_tcp_fallback = true;
            }

            let pong_wire = if verified_hdr.packet_type == PacketType::Ping {
                session.pong_seq = session.pong_seq.wrapping_add(1);
                let seq = session.pong_seq;
                session
                    .cipher
                    .seal_packet(
                        Direction::ServerToClient,
                        0,
                        PacketType::Pong,
                        session.session_id,
                        0,
                        seq,
                        verified_hdr.timestamp_ms,
                        &[],
                    )
                    .ok()
            } else {
                None
            };

            (
                verified_hdr,
                plaintext,
                session.room_code.clone(),
                session.peer_id,
                session.ws_tx.clone(),
                pong_wire,
            )
        };

        let (verified_hdr, plaintext, room_code, sender_peer_id, sender_ws_tx, pong_wire) =
            auth_result;

        match verified_hdr.packet_type {
            PacketType::Keepalive => {}
            PacketType::Ping => {
                if let Some(wire) = pong_wire {
                    if let Some(addr) = udp_src {
                        if let Some(sock) = self.udp_socket.read().await.as_ref() {
                            let _ = sock.send_to(&wire, addr).await;
                        }
                    } else {
                        let _ = sender_ws_tx.try_send(Message::Binary(wire.into()));
                    }
                }
            }
            PacketType::Audio => {
                self.relay_audio(&room_code, sender_peer_id, verified_hdr, &plaintext)
                    .await;
            }
            PacketType::Pong => {}
        }
    }

    async fn relay_audio(
        &self,
        room_code: &str,
        sender_peer_id: u16,
        hdr: PacketHeader,
        plaintext: &[u8],
    ) {
        enum DeliveryTarget {
            Udp(SocketAddr, Vec<u8>),
            Ws(mpsc::Sender<Message>, Vec<u8>),
        }

        let targets = {
            let reg = self.registry.read().await;
            let Some(room) = reg.rooms.get(room_code) else {
                return;
            };
            let mut out = Vec::with_capacity(room.session_ids.len());
            for &sid in &room.session_ids {
                let Some(peer) = reg.sessions.get(&sid) else {
                    continue;
                };
                if peer.peer_id == sender_peer_id {
                    continue;
                }
                let Ok(sealed) = peer.cipher.seal_packet(
                    Direction::ServerToClient,
                    hdr.flags(),
                    PacketType::Audio,
                    peer.session_id,
                    sender_peer_id,
                    hdr.seq_num,
                    hdr.timestamp_ms,
                    plaintext,
                ) else {
                    continue;
                };

                if !peer.prefer_tcp_fallback {
                    if let Some(addr) = peer.current_udp_addr {
                        out.push(DeliveryTarget::Udp(addr, sealed));
                        continue;
                    }
                }
                out.push(DeliveryTarget::Ws(peer.ws_tx.clone(), sealed));
            }
            out
        };

        let sock_guard = self.udp_socket.read().await;
        for target in targets {
            match target {
                DeliveryTarget::Udp(addr, wire) => {
                    if let Some(sock) = sock_guard.as_ref() {
                        let _ = sock.send_to(&wire, addr).await;
                    }
                }
                DeliveryTarget::Ws(ws_tx, wire) => {
                    let _ = ws_tx.try_send(Message::Binary(wire.into()));
                }
            }
        }
    }

    /// Background sweeper removing expired sessions and empty rooms.
    pub async fn cleanup_expired(&self) {
        let timeout = Duration::from_secs(self.config.session_timeout_secs);
        let now = Instant::now();
        let expired: Vec<u64> = {
            let reg = self.registry.read().await;
            reg.sessions
                .iter()
                .filter(|(_, s)| now.duration_since(s.last_seen) > timeout)
                .map(|(&sid, _)| sid)
                .collect()
        };
        for sid in expired {
            self.leave_session(sid).await;
        }
        self.rate_limiter.write().await.prune();
    }

    /// Helper exposing current UDP address stored for a session (for tests & diagnostics).
    pub async fn session_udp_addr(&self, session_id: u64) -> Option<SocketAddr> {
        self.registry
            .read()
            .await
            .sessions
            .get(&session_id)
            .and_then(|s| s.current_udp_addr)
    }

    /// Channel capacity constant exported for WebSocket handler.
    pub fn ws_queue_capacity() -> usize {
        WS_QUEUE_CAPACITY
    }
}

const fn replay_slot(packet_type: PacketType) -> usize {
    match packet_type {
        PacketType::Audio => 0,
        PacketType::Ping => 1,
        PacketType::Pong => 2,
        PacketType::Keepalive => 3,
    }
}

fn sanitize_display_name(raw: &str) -> String {
    let trimmed: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(24)
        .collect();
    if trimmed.is_empty() {
        "Player".to_string()
    } else {
        trimmed
    }
}

fn generate_unique_room_code(existing: &HashMap<String, Room>) -> String {
    let mut rng = OsRng;
    loop {
        let mut code = String::with_capacity(6);
        for _ in 0..6 {
            let idx = (rng.next_u32() as usize) % ROOM_CODE_ALPHABET.len();
            code.push(ROOM_CODE_ALPHABET[idx] as char);
        }
        if !existing.contains_key(&code) {
            return code;
        }
    }
}

fn generate_session_secrets(existing: &HashMap<u64, SessionEntry>) -> (u64, [u8; 32], [u8; 4]) {
    let mut rng = OsRng;
    let session_id = loop {
        let candidate = rng.next_u64();
        if candidate != 0 && !existing.contains_key(&candidate) {
            break candidate;
        }
    };
    let mut key = [0u8; 32];
    let mut salt = [0u8; 4];
    rng.fill_bytes(&mut key);
    rng.fill_bytes(&mut salt);
    (session_id, key, salt)
}

async fn hash_pin_async(pin: String) -> anyhow::Result<String> {
    tokio::task::spawn_blocking(move || {
        let mut salt_bytes = [0u8; 16];
        OsRng.fill_bytes(&mut salt_bytes);
        let salt = SaltString::encode_b64(&salt_bytes)
            .map_err(|e| anyhow::anyhow!("salt encode error: {e}"))?;
        let params = Params::new(19_456, 2, 1, None)
            .map_err(|e| anyhow::anyhow!("argon2 params error: {e}"))?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let hash = argon2
            .hash_password(pin.as_bytes(), &salt)
            .map_err(|e| anyhow::anyhow!("argon2 hash error: {e}"))?
            .to_string();
        Ok(hash)
    })
    .await?
}

async fn verify_pin_async(pin: String, stored_hash: String) -> anyhow::Result<bool> {
    tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&stored_hash)
            .map_err(|e| anyhow::anyhow!("password hash parse error: {e}"))?;
        Ok(Argon2::default()
            .verify_password(pin.as_bytes(), &parsed)
            .is_ok())
    })
    .await?
}
