//! Authenticated zero-decode-media UDP relay loop.

use std::sync::Arc;

use qoro_protocol::MAX_PACKET_SIZE;
use tokio::net::UdpSocket;

use crate::state::AppState;

/// Runs the UDP receive loop, delegating packet authentication and relay to `AppState`.
pub async fn run_udp_relay(socket: Arc<UdpSocket>, state: Arc<AppState>) {
    let mut buf = [0u8; MAX_PACKET_SIZE + 64];
    loop {
        let Ok((len, src_addr)) = socket.recv_from(&mut buf).await else {
            continue;
        };
        if !(qoro_protocol::HEADER_SIZE..=MAX_PACKET_SIZE).contains(&len) {
            continue;
        }
        state
            .handle_wire_packet(&buf[..len], Some(src_addr), None)
            .await;
    }
}
