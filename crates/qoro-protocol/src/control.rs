//! JSON control-plane message types exchanged over the TLS WebSocket.

use serde::{Deserialize, Serialize};

/// Snapshot of a participant inside a Qoro voice room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomPeer {
    pub peer_id: u16,
    pub display_name: String,
    pub muted: bool,
    pub speaking: bool,
}

/// Messages sent from a client to `qoro-server` over WebSocket.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientControlMsg {
    /// First message required on every WebSocket connection.
    Authenticate { server_secret: String },
    /// Requests creation of a new room and joins as the first peer.
    CreateRoom {
        display_name: String,
        #[serde(default)]
        pin: Option<String>,
        #[serde(default)]
        max_peers: Option<u8>,
    },
    /// Requests joining an existing room by 6-char room code.
    JoinRoom {
        room_code: String,
        #[serde(default)]
        pin: Option<String>,
        display_name: String,
    },
    /// Gracefully leaves the current room.
    LeaveRoom,
    /// Broadcasts local mute or speaking state changes to room peers.
    UpdateSelfState { muted: bool, speaking: bool },
    /// Application-level ping over the control channel.
    ControlPing { ts_ms: u64 },
}

/// Messages sent from `qoro-server` to a client over WebSocket.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerControlMsg {
    /// Sent after `QORO_SERVER_SECRET` validation succeeds.
    Authenticated { server_version: String },
    /// Sent when a client creates or joins a room; delivers per-session keys.
    RoomJoined {
        room_code: String,
        peer_id: u16,
        session_id: u64,
        session_key_hex: String,
        session_salt_hex: String,
        udp_port: u16,
        peers: Vec<RoomPeer>,
    },
    /// Notifies existing peers that a new member joined.
    PeerJoined { peer: RoomPeer },
    /// Notifies remaining peers that a member left.
    PeerLeft { peer_id: u16 },
    /// Notifies room peers of a mute or speaking flag change.
    PeerStateChanged {
        peer_id: u16,
        muted: bool,
        speaking: bool,
    },
    /// Response to `ControlPing`.
    ControlPong { ts_ms: u64 },
    /// Structured error response.
    Error { code: String, message: String },
}
