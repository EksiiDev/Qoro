//! Authenticated encryption (ChaCha20-Poly1305) and sliding-window replay protection.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};

use crate::packet::{PacketHeader, PacketType, AEAD_TAG_SIZE, HEADER_SIZE, MAX_PACKET_SIZE};
use crate::ProtocolError;

/// Direction domain separator for AEAD nonces so C2S and S2C never collide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Direction {
    ClientToServer = 0x00,
    ServerToClient = 0x01,
}

/// Per-session ChaCha20-Poly1305 cipher with direction-separated deterministic 96-bit nonces.
///
/// Nonce format (12 bytes):
/// - `[0]`     direction (`0x00` C2S, `0x01` S2C)
/// - `[1..5]`  4-byte session salt
/// - `[5..7]`  `sender_peer_id` (big-endian)
/// - `[7]`     `packet_type`
/// - `[8..12]` `seq_num` (big-endian)
///
/// Because `peer_id` is never reused within a room and `seq_num` is monotonic per `(peer, type)`,
/// each encryption produces a globally unique nonce under the session key.
#[derive(Clone)]
pub struct SessionCipher {
    cipher: ChaCha20Poly1305,
    salt: [u8; 4],
}

impl SessionCipher {
    /// Creates a new `SessionCipher` from a 256-bit key and 32-bit random salt.
    pub fn new(key: [u8; 32], salt: [u8; 4]) -> Self {
        let key = Key::from(key);
        Self {
            cipher: ChaCha20Poly1305::new(&key),
            salt,
        }
    }

    /// Builds the 96-bit AEAD nonce for a packet header and traffic direction.
    #[inline]
    pub fn build_nonce(&self, direction: Direction, header: &PacketHeader) -> [u8; 12] {
        let mut nonce = [0u8; 12];
        nonce[0] = direction as u8;
        nonce[1..5].copy_from_slice(&self.salt);
        nonce[5..7].copy_from_slice(&header.sender_peer_id.to_be_bytes());
        nonce[7] = header.packet_type as u8;
        nonce[8..12].copy_from_slice(&header.seq_num.to_be_bytes());
        nonce
    }

    /// Seals `plaintext` into a complete Qoro wire packet (22B header + ciphertext + 16B tag).
    #[allow(clippy::too_many_arguments)]
    pub fn seal_packet(
        &self,
        direction: Direction,
        flags: u8,
        packet_type: PacketType,
        session_id: u64,
        sender_peer_id: u16,
        seq_num: u32,
        timestamp_ms: u32,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        let ciphertext_len = plaintext
            .len()
            .checked_add(AEAD_TAG_SIZE)
            .ok_or(ProtocolError::CryptoFailure)?;
        if HEADER_SIZE + ciphertext_len > MAX_PACKET_SIZE {
            return Err(ProtocolError::InvalidPayloadLength(u16::MAX));
        }

        let header = PacketHeader::new(
            flags,
            packet_type,
            session_id,
            sender_peer_id,
            seq_num,
            timestamp_ms,
            ciphertext_len as u16,
        );
        let header_bytes = header.encode();
        let nonce_bytes = self.build_nonce(direction, &header);
        let nonce = Nonce::from(nonce_bytes);

        let ciphertext = self
            .cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: plaintext,
                    aad: &header_bytes,
                },
            )
            .map_err(|_| ProtocolError::CryptoFailure)?;

        let mut out = Vec::with_capacity(HEADER_SIZE + ciphertext.len());
        out.extend_from_slice(&header_bytes);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    /// Parses and authenticates a wire packet, returning the decoded header and plaintext.
    pub fn open_packet(
        &self,
        direction: Direction,
        wire_packet: &[u8],
    ) -> Result<(PacketHeader, Vec<u8>), ProtocolError> {
        let header = PacketHeader::decode(wire_packet)?;
        let expected_total = HEADER_SIZE + usize::from(header.payload_len);
        if wire_packet.len() != expected_total {
            return Err(ProtocolError::PacketTooShort {
                expected: expected_total,
                actual: wire_packet.len(),
            });
        }

        let aad = &wire_packet[..HEADER_SIZE];
        let ciphertext = &wire_packet[HEADER_SIZE..expected_total];
        let nonce_bytes = self.build_nonce(direction, &header);
        let nonce = Nonce::from(nonce_bytes);

        let plaintext = self
            .cipher
            .decrypt(
                &nonce,
                Payload {
                    msg: ciphertext,
                    aad,
                },
            )
            .map_err(|_| ProtocolError::AuthenticationFailed)?;

        Ok((header, plaintext))
    }
}

/// 64-packet sliding replay-protection window.
///
/// Always verify AEAD authentication BEFORE calling [`ReplayWindow::accept`] so
/// spoofed packets cannot shift the window forward.
#[derive(Debug, Clone, Default)]
pub struct ReplayWindow {
    highest_seq: u32,
    bitmap: u64,
    initialized: bool,
}

impl ReplayWindow {
    /// Creates an empty replay window.
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks whether `seq` would be accepted without mutating state.
    pub fn would_accept(&self, seq: u32) -> bool {
        if !self.initialized {
            return true;
        }
        if seq > self.highest_seq {
            return true;
        }
        let diff = self.highest_seq - seq;
        if diff >= 64 {
            return false;
        }
        (self.bitmap & (1u64 << diff)) == 0
    }

    /// Marks `seq` as seen and returns `false` if it is a replay or too old.
    pub fn accept(&mut self, seq: u32) -> bool {
        if !self.initialized {
            self.initialized = true;
            self.highest_seq = seq;
            self.bitmap = 1;
            return true;
        }
        if seq > self.highest_seq {
            let shift = seq - self.highest_seq;
            if shift >= 64 {
                self.bitmap = 1;
            } else {
                self.bitmap = (self.bitmap << shift) | 1;
            }
            self.highest_seq = seq;
            return true;
        }
        let diff = self.highest_seq - seq;
        if diff >= 64 {
            return false;
        }
        let mask = 1u64 << diff;
        if (self.bitmap & mask) != 0 {
            return false;
        }
        self.bitmap |= mask;
        true
    }
}
