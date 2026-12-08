//! Fixed 22-byte binary header for Qoro UDP and TCP-fallback voice packets.

use crate::ProtocolError;

/// Protocol version supported by this implementation.
pub const PROTOCOL_VERSION: u8 = 1;

/// Fixed size of the Qoro binary packet header in bytes.
pub const HEADER_SIZE: usize = 22;

/// Poly1305 authentication tag length in bytes.
pub const AEAD_TAG_SIZE: usize = 16;

/// Maximum Opus payload size we accept in a single frame.
pub const MAX_PAYLOAD_SIZE: usize = 1400;

/// Maximum total packet size (header + payload + AEAD tag).
pub const MAX_PACKET_SIZE: usize = HEADER_SIZE + MAX_PAYLOAD_SIZE + AEAD_TAG_SIZE;

/// Flag bit: frame marks DTX comfort/silence transition.
pub const FLAG_DTX: u8 = 0x01;
/// Flag bit: frame carries Opus in-band FEC data.
pub const FLAG_FEC: u8 = 0x02;
/// Flag bit: sender is transmitting in Push-to-Talk mode.
pub const FLAG_PTT: u8 = 0x04;
/// Flag bit: sender voice activity is active.
pub const FLAG_SPEAKING: u8 = 0x08;

/// Packet types multiplexed over the Qoro transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PacketType {
    /// Encrypted Opus voice frame.
    Audio = 0x01,
    /// Client-to-server RTT / path reachability probe.
    Ping = 0x02,
    /// Server-to-client echo reply for RTT measurement.
    Pong = 0x03,
    /// Authenticated NAT keepalive with empty ciphertext payload.
    Keepalive = 0x04,
}

impl PacketType {
    /// Converts a raw wire byte into a `PacketType`.
    pub fn from_u8(val: u8) -> Result<Self, ProtocolError> {
        match val {
            0x01 => Ok(Self::Audio),
            0x02 => Ok(Self::Ping),
            0x03 => Ok(Self::Pong),
            0x04 => Ok(Self::Keepalive),
            other => Err(ProtocolError::InvalidPacketType(other)),
        }
    }
}

/// Fixed 22-byte big-endian Qoro transport header.
///
/// Layout:
/// - `[0]`      `version_flags` (4-bit version | 4-bit flags)
/// - `[1]`      `packet_type`
/// - `[2..10]`  `session_id`
/// - `[10..12]` `sender_peer_id`
/// - `[12..16]` `seq_num`
/// - `[16..20]` `timestamp_ms`
/// - `[20..22]` `payload_len` (ciphertext + 16B AEAD tag)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketHeader {
    pub version_flags: u8,
    pub packet_type: PacketType,
    pub session_id: u64,
    pub sender_peer_id: u16,
    pub seq_num: u32,
    pub timestamp_ms: u32,
    pub payload_len: u16,
}

impl PacketHeader {
    /// Creates a new version-1 header with the given flags and metadata.
    pub fn new(
        flags: u8,
        packet_type: PacketType,
        session_id: u64,
        sender_peer_id: u16,
        seq_num: u32,
        timestamp_ms: u32,
        payload_len: u16,
    ) -> Self {
        let version_flags = (PROTOCOL_VERSION << 4) | (flags & 0x0F);
        Self {
            version_flags,
            packet_type,
            session_id,
            sender_peer_id,
            seq_num,
            timestamp_ms,
            payload_len,
        }
    }

    /// Returns the 4-bit protocol version.
    #[inline]
    pub fn version(&self) -> u8 {
        self.version_flags >> 4
    }

    /// Returns the 4-bit header flags.
    #[inline]
    pub fn flags(&self) -> u8 {
        self.version_flags & 0x0F
    }

    /// Serializes the header into a 22-byte big-endian buffer.
    #[inline]
    pub fn encode(&self) -> [u8; HEADER_SIZE] {
        let mut buf = [0u8; HEADER_SIZE];
        self.encode_into(&mut buf);
        buf
    }

    /// Serializes the header directly into the first 22 bytes of `dst`.
    #[inline]
    pub fn encode_into(&self, dst: &mut [u8; HEADER_SIZE]) {
        dst[0] = self.version_flags;
        dst[1] = self.packet_type as u8;
        dst[2..10].copy_from_slice(&self.session_id.to_be_bytes());
        dst[10..12].copy_from_slice(&self.sender_peer_id.to_be_bytes());
        dst[12..16].copy_from_slice(&self.seq_num.to_be_bytes());
        dst[16..20].copy_from_slice(&self.timestamp_ms.to_be_bytes());
        dst[20..22].copy_from_slice(&self.payload_len.to_be_bytes());
    }

    /// Parses and validates a 22-byte header from a slice.
    pub fn decode(src: &[u8]) -> Result<Self, ProtocolError> {
        if src.len() < HEADER_SIZE {
            return Err(ProtocolError::PacketTooShort {
                expected: HEADER_SIZE,
                actual: src.len(),
            });
        }
        let version_flags = src[0];
        let version = version_flags >> 4;
        if version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion(version));
        }
        let packet_type = PacketType::from_u8(src[1])?;
        let session_id = u64::from_be_bytes(src[2..10].try_into().expect("8 bytes"));
        let sender_peer_id = u16::from_be_bytes(src[10..12].try_into().expect("2 bytes"));
        let seq_num = u32::from_be_bytes(src[12..16].try_into().expect("4 bytes"));
        let timestamp_ms = u32::from_be_bytes(src[16..20].try_into().expect("4 bytes"));
        let payload_len = u16::from_be_bytes(src[20..22].try_into().expect("2 bytes"));

        if usize::from(payload_len) < AEAD_TAG_SIZE {
            return Err(ProtocolError::InvalidPayloadLength(payload_len));
        }
        if HEADER_SIZE + usize::from(payload_len) > MAX_PACKET_SIZE {
            return Err(ProtocolError::InvalidPayloadLength(payload_len));
        }

        Ok(Self {
            version_flags,
            packet_type,
            session_id,
            sender_peer_id,
            seq_num,
            timestamp_ms,
            payload_len,
        })
    }
}
