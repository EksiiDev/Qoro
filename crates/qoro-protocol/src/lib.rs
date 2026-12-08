//! Shared wire protocol, AEAD cryptography, control messages, and invite URI parsing for Qoro.

pub mod control;
pub mod crypto;
pub mod invite;
pub mod packet;

use thiserror::Error;

pub use control::{ClientControlMsg, RoomPeer, ServerControlMsg};
pub use crypto::{Direction, ReplayWindow, SessionCipher};
pub use invite::InviteUri;
pub use packet::{
    PacketHeader, PacketType, AEAD_TAG_SIZE, FLAG_DTX, FLAG_FEC, FLAG_PTT, FLAG_SPEAKING,
    HEADER_SIZE, MAX_PACKET_SIZE, MAX_PAYLOAD_SIZE, PROTOCOL_VERSION,
};

/// Errors produced while parsing, sealing, or opening Qoro protocol packets.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProtocolError {
    #[error("packet too short: expected at least {expected} bytes, got {actual}")]
    PacketTooShort { expected: usize, actual: usize },

    #[error("unsupported protocol version: {0}")]
    UnsupportedVersion(u8),

    #[error("invalid packet type: {0:#04x}")]
    InvalidPacketType(u8),

    #[error("invalid payload length: {0}")]
    InvalidPayloadLength(u16),

    #[error("AEAD encryption failed")]
    CryptoFailure,

    #[error("AEAD authentication failed")]
    AuthenticationFailed,

    #[error("invalid invite URI: {0}")]
    InvalidInviteUri(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_roundtrip() {
        let hdr = PacketHeader::new(
            FLAG_FEC | FLAG_SPEAKING,
            PacketType::Audio,
            0x0102_0304_0506_0708,
            42,
            1337,
            987_654,
            96,
        );
        let wire = hdr.encode();
        assert_eq!(wire.len(), HEADER_SIZE);
        let decoded = PacketHeader::decode(&wire).expect("decode should succeed");
        assert_eq!(decoded, hdr);
        assert_eq!(decoded.version(), PROTOCOL_VERSION);
        assert_eq!(decoded.flags(), FLAG_FEC | FLAG_SPEAKING);
    }

    #[test]
    fn cipher_seal_open_and_tamper_rejection() {
        let key = [0xAB; 32];
        let salt = [0x11, 0x22, 0x33, 0x44];
        let cipher = SessionCipher::new(key, salt);

        let mut pkt = cipher
            .seal_packet(
                Direction::ClientToServer,
                FLAG_SPEAKING,
                PacketType::Audio,
                0xCAFE_BABE_1234_5678,
                7,
                10,
                5000,
                b"opus-frame-bytes",
            )
            .expect("seal");

        let (hdr, pt) = cipher
            .open_packet(Direction::ClientToServer, &pkt)
            .expect("open");
        assert_eq!(hdr.sender_peer_id, 7);
        assert_eq!(hdr.seq_num, 10);
        assert_eq!(pt, b"opus-frame-bytes");

        // Wrong direction must fail authentication
        assert_eq!(
            cipher.open_packet(Direction::ServerToClient, &pkt),
            Err(ProtocolError::AuthenticationFailed)
        );

        // Tampering with header byte (AAD) must fail authentication
        pkt[11] ^= 0x01;
        assert_eq!(
            cipher.open_packet(Direction::ClientToServer, &pkt),
            Err(ProtocolError::AuthenticationFailed)
        );

        // Wrong key must fail authentication
        let wrong_cipher = SessionCipher::new([0xCD; 32], salt);
        pkt[11] ^= 0x01;
        assert_eq!(
            wrong_cipher.open_packet(Direction::ClientToServer, &pkt),
            Err(ProtocolError::AuthenticationFailed)
        );
    }

    #[test]
    fn replay_window_rejects_duplicates_and_old_packets() {
        let mut rw = ReplayWindow::new();
        assert!(rw.accept(1));
        assert!(!rw.accept(1));
        assert!(rw.accept(5));
        assert!(rw.accept(3));
        assert!(!rw.accept(3));
        assert!(rw.accept(100));
        // Packet 10 is now 90 behind 100 (> 64 window)
        assert!(!rw.accept(10));
        assert!(rw.accept(99));
        assert!(!rw.accept(99));
    }

    #[test]
    fn invite_uri_roundtrip() {
        let invite = InviteUri {
            host: "voice.example.com:443".into(),
            secret: "my+secret/key=".into(),
            room: "ABC123".into(),
            pin: Some("90 90".into()),
        };
        let uri = invite.to_uri();
        let parsed = InviteUri::parse(&uri).expect("parse invite");
        assert_eq!(parsed, invite);
    }

    #[test]
    fn rejects_trailing_bytes_and_malicious_invite_uris() {
        let cipher = SessionCipher::new([0x22; 32], [0x33; 4]);
        let mut pkt = cipher
            .seal_packet(
                Direction::ClientToServer,
                0,
                PacketType::Audio,
                1,
                1,
                1,
                1,
                b"ok",
            )
            .expect("seal");
        pkt.push(0xFF);
        assert!(matches!(
            cipher.open_packet(Direction::ClientToServer, &pkt),
            Err(ProtocolError::PacketTooShort { .. })
        ));

        // Control characters in invite URI must be rejected
        assert!(
            InviteUri::parse("qoro://join?host=voice.example.com%0A&secret=abc&room=R1").is_err()
        );
        // Overly long URI must be rejected
        let long_secret = "a".repeat(1030);
        assert!(InviteUri::parse(&format!(
            "qoro://join?host=a.com&secret={long_secret}&room=R1"
        ))
        .is_err());
    }
}
