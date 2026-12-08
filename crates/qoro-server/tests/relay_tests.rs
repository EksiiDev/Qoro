//! Integration tests for `qoro-server`: auth, PIN, authenticated roaming, anti-spoofing, and TCP fallback.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use qoro_protocol::{
    ClientControlMsg, Direction, PacketType, ServerControlMsg, SessionCipher, FLAG_SPEAKING,
};
use qoro_server::config::ServerConfig;
use qoro_server::start_server;
use tokio::net::UdpSocket;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

async fn spawn_test_server() -> qoro_server::RunningServer {
    let config = ServerConfig {
        server_secret: "test_super_secret_12345".to_string(),
        http_bind: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
        udp_bind: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
        public_udp_port: None,
        max_peers_per_room: 8,
        session_timeout_secs: 60,
    };
    start_server(config).await.expect("start test server")
}

async fn connect_and_auth(
    http_addr: SocketAddr,
    secret: &str,
) -> (
    futures_util::stream::SplitSink<
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
        Message,
    >,
    futures_util::stream::SplitStream<
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
    >,
    ServerControlMsg,
) {
    let url = format!("ws://{http_addr}/ws");
    let (ws, _) = connect_async(url).await.expect("ws connect");
    let (mut sink, mut stream) = ws.split();

    let auth = serde_json::to_string(&ClientControlMsg::Authenticate {
        server_secret: secret.to_string(),
    })
    .unwrap();
    sink.send(Message::Text(auth.into())).await.unwrap();

    let resp = read_text_msg(&mut stream).await;
    (sink, stream, resp)
}

async fn read_text_msg(
    stream: &mut futures_util::stream::SplitStream<
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
    >,
) -> ServerControlMsg {
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(5), stream.next())
            .await
            .expect("ws timeout")
            .expect("ws stream end")
            .expect("ws frame error");
        if let Message::Text(txt) = msg {
            return serde_json::from_str(&txt).expect("valid server json");
        }
    }
}

fn decode_cipher(key_hex: &str, salt_hex: &str) -> SessionCipher {
    let key: [u8; 32] = hex::decode(key_hex).unwrap().try_into().unwrap();
    let salt: [u8; 4] = hex::decode(salt_hex).unwrap().try_into().unwrap();
    SessionCipher::new(key, salt)
}

#[tokio::test]
async fn server_rejects_bad_secret_and_bad_pin() {
    let srv = spawn_test_server().await;

    // Bad secret must return Error
    let (_s1, _st1, resp) = connect_and_auth(srv.http_addr, "wrong_secret").await;
    match resp {
        ServerControlMsg::Error { code, .. } => assert_eq!(code, "unauthorized"),
        other => panic!("expected unauthorized error, got {other:?}"),
    }

    // Valid secret + create room with PIN
    let (mut s1, mut st1, resp1) = connect_and_auth(srv.http_addr, "test_super_secret_12345").await;
    assert!(matches!(resp1, ServerControlMsg::Authenticated { .. }));

    let create = serde_json::to_string(&ClientControlMsg::CreateRoom {
        display_name: "Kerem".into(),
        pin: Some("4242".into()),
        max_peers: Some(4),
    })
    .unwrap();
    s1.send(Message::Text(create.into())).await.unwrap();

    let room_code = match read_text_msg(&mut st1).await {
        ServerControlMsg::RoomJoined { room_code, .. } => room_code,
        other => panic!("expected RoomJoined, got {other:?}"),
    };

    // Second client joins with wrong PIN
    let (mut s2, mut st2, _) = connect_and_auth(srv.http_addr, "test_super_secret_12345").await;
    let bad_join = serde_json::to_string(&ClientControlMsg::JoinRoom {
        room_code: room_code.clone(),
        pin: Some("0000".into()),
        display_name: "Arkadas".into(),
    })
    .unwrap();
    s2.send(Message::Text(bad_join.into())).await.unwrap();
    match read_text_msg(&mut st2).await {
        ServerControlMsg::Error { code, .. } => assert_eq!(code, "invalid_pin"),
        other => panic!("expected invalid_pin, got {other:?}"),
    }

    // Right PIN succeeds
    let good_join = serde_json::to_string(&ClientControlMsg::JoinRoom {
        room_code,
        pin: Some("4242".into()),
        display_name: "Arkadas".into(),
    })
    .unwrap();
    s2.send(Message::Text(good_join.into())).await.unwrap();
    assert!(matches!(
        read_text_msg(&mut st2).await,
        ServerControlMsg::RoomJoined { .. }
    ));

    srv.shutdown();
}

#[tokio::test]
async fn authenticated_udp_roaming_and_spoof_rejection() {
    let srv = spawn_test_server().await;

    let (mut s1, mut st1, _) = connect_and_auth(srv.http_addr, "test_super_secret_12345").await;
    let create = serde_json::to_string(&ClientControlMsg::CreateRoom {
        display_name: "Kerem".into(),
        pin: None,
        max_peers: Some(4),
    })
    .unwrap();
    s1.send(Message::Text(create.into())).await.unwrap();
    let (room_code, p1_id, s1_id, s1_key, s1_salt) = match read_text_msg(&mut st1).await {
        ServerControlMsg::RoomJoined {
            room_code,
            peer_id,
            session_id,
            session_key_hex,
            session_salt_hex,
            ..
        } => (
            room_code,
            peer_id,
            session_id,
            session_key_hex,
            session_salt_hex,
        ),
        other => panic!("expected RoomJoined, got {other:?}"),
    };
    let c1 = decode_cipher(&s1_key, &s1_salt);

    let (mut s2, mut st2, _) = connect_and_auth(srv.http_addr, "test_super_secret_12345").await;
    let join = serde_json::to_string(&ClientControlMsg::JoinRoom {
        room_code,
        pin: None,
        display_name: "Arkadas".into(),
    })
    .unwrap();
    s2.send(Message::Text(join.into())).await.unwrap();
    let (p2_id, s2_id, s2_key, s2_salt) = match read_text_msg(&mut st2).await {
        ServerControlMsg::RoomJoined {
            peer_id,
            session_id,
            session_key_hex,
            session_salt_hex,
            ..
        } => (peer_id, session_id, session_key_hex, session_salt_hex),
        other => panic!("expected RoomJoined, got {other:?}"),
    };
    let c2 = decode_cipher(&s2_key, &s2_salt);

    let sock1 = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let sock1_addr = sock1.local_addr().unwrap();
    let sock2 = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let sock2_addr = sock2.local_addr().unwrap();

    // Register peer 2's UDP address via Ping -> Pong
    let ping2 = c2
        .seal_packet(
            Direction::ClientToServer,
            0,
            PacketType::Ping,
            s2_id,
            p2_id,
            1,
            100,
            &[],
        )
        .unwrap();
    sock2.send_to(&ping2, srv.udp_addr).await.unwrap();
    let mut rbuf = [0u8; 256];
    let (n, _) = tokio::time::timeout(Duration::from_secs(2), sock2.recv_from(&mut rbuf))
        .await
        .unwrap()
        .unwrap();
    let (pong_hdr, _) = c2
        .open_packet(Direction::ServerToClient, &rbuf[..n])
        .unwrap();
    assert_eq!(pong_hdr.packet_type, PacketType::Pong);
    assert_eq!(srv.state.session_udp_addr(s2_id).await, Some(sock2_addr));

    // Peer 1 sends audio from sock1
    let pkt1 = c1
        .seal_packet(
            Direction::ClientToServer,
            FLAG_SPEAKING,
            PacketType::Audio,
            s1_id,
            p1_id,
            1,
            10,
            b"hello-from-sock1",
        )
        .unwrap();
    sock1.send_to(&pkt1, srv.udp_addr).await.unwrap();

    let (n, _) = tokio::time::timeout(Duration::from_secs(2), sock2.recv_from(&mut rbuf))
        .await
        .unwrap()
        .unwrap();
    let (hdr, pt) = c2
        .open_packet(Direction::ServerToClient, &rbuf[..n])
        .unwrap();
    assert_eq!(hdr.sender_peer_id, p1_id);
    assert_eq!(pt, b"hello-from-sock1");
    assert_eq!(srv.state.session_udp_addr(s1_id).await, Some(sock1_addr));

    // Attacker tries to hijack Peer 1's session_id with forged tag from attacker_sock
    let attacker_sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let fake_cipher = SessionCipher::new([0xEE; 32], [0x01; 4]);
    let forged = fake_cipher
        .seal_packet(
            Direction::ClientToServer,
            FLAG_SPEAKING,
            PacketType::Audio,
            s1_id,
            p1_id,
            2,
            20,
            b"hijack",
        )
        .unwrap();
    attacker_sock.send_to(&forged, srv.udp_addr).await.unwrap();
    tokio::time::sleep(Duration::from_millis(40)).await;
    // Server MUST keep sock1_addr (hijack rejected!)
    assert_eq!(srv.state.session_udp_addr(s1_id).await, Some(sock1_addr));

    // Legitimate roaming: Peer 1 moves to a new socket (new IP/port) and sends seq=2
    let sock1_roamed = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let sock1_roamed_addr = sock1_roamed.local_addr().unwrap();
    let pkt2 = c1
        .seal_packet(
            Direction::ClientToServer,
            FLAG_SPEAKING,
            PacketType::Audio,
            s1_id,
            p1_id,
            2,
            30,
            b"roamed-audio",
        )
        .unwrap();
    sock1_roamed.send_to(&pkt2, srv.udp_addr).await.unwrap();

    let (n, _) = tokio::time::timeout(Duration::from_secs(2), sock2.recv_from(&mut rbuf))
        .await
        .unwrap()
        .unwrap();
    let (hdr2, pt2) = c2
        .open_packet(Direction::ServerToClient, &rbuf[..n])
        .unwrap();
    assert_eq!(hdr2.seq_num, 2);
    assert_eq!(pt2, b"roamed-audio");
    assert_eq!(
        srv.state.session_udp_addr(s1_id).await,
        Some(sock1_roamed_addr)
    );

    srv.shutdown();
}

#[tokio::test]
async fn tcp_fallback_forwards_between_ws_and_udp() {
    let srv = spawn_test_server().await;

    let (mut s1, mut st1, _) = connect_and_auth(srv.http_addr, "test_super_secret_12345").await;
    let create = serde_json::to_string(&ClientControlMsg::CreateRoom {
        display_name: "TcpPeer".into(),
        pin: None,
        max_peers: Some(4),
    })
    .unwrap();
    s1.send(Message::Text(create.into())).await.unwrap();
    let (room_code, p1_id, s1_id, s1_key, s1_salt) = match read_text_msg(&mut st1).await {
        ServerControlMsg::RoomJoined {
            room_code,
            peer_id,
            session_id,
            session_key_hex,
            session_salt_hex,
            ..
        } => (
            room_code,
            peer_id,
            session_id,
            session_key_hex,
            session_salt_hex,
        ),
        other => panic!("expected RoomJoined, got {other:?}"),
    };
    let c1 = decode_cipher(&s1_key, &s1_salt);

    let (mut s2, mut st2, _) = connect_and_auth(srv.http_addr, "test_super_secret_12345").await;
    let join = serde_json::to_string(&ClientControlMsg::JoinRoom {
        room_code,
        pin: None,
        display_name: "UdpPeer".into(),
    })
    .unwrap();
    s2.send(Message::Text(join.into())).await.unwrap();
    let (p2_id, s2_id, s2_key, s2_salt) = match read_text_msg(&mut st2).await {
        ServerControlMsg::RoomJoined {
            peer_id,
            session_id,
            session_key_hex,
            session_salt_hex,
            ..
        } => (peer_id, session_id, session_key_hex, session_salt_hex),
        other => panic!("expected RoomJoined, got {other:?}"),
    };
    let c2 = decode_cipher(&s2_key, &s2_salt);

    let sock2 = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let ping2 = c2
        .seal_packet(
            Direction::ClientToServer,
            0,
            PacketType::Ping,
            s2_id,
            p2_id,
            1,
            100,
            &[],
        )
        .unwrap();
    sock2.send_to(&ping2, srv.udp_addr).await.unwrap();
    let mut rbuf = [0u8; 256];
    let _ = tokio::time::timeout(Duration::from_secs(2), sock2.recv_from(&mut rbuf))
        .await
        .unwrap()
        .unwrap();

    // Peer 1 sends audio over WebSocket binary fallback (UDP blocked)
    let ws_audio = c1
        .seal_packet(
            Direction::ClientToServer,
            FLAG_SPEAKING,
            PacketType::Audio,
            s1_id,
            p1_id,
            1,
            50,
            b"via-tcp-fallback",
        )
        .unwrap();
    s1.send(Message::Binary(ws_audio.into())).await.unwrap();

    // Peer 2 receives it over UDP
    let (n, _) = tokio::time::timeout(Duration::from_secs(2), sock2.recv_from(&mut rbuf))
        .await
        .unwrap()
        .unwrap();
    let (_, pt) = c2
        .open_packet(Direction::ServerToClient, &rbuf[..n])
        .unwrap();
    assert_eq!(pt, b"via-tcp-fallback");

    // Peer 2 replies over UDP -> Peer 1 receives it over WS Binary!
    let udp_audio = c2
        .seal_packet(
            Direction::ClientToServer,
            FLAG_SPEAKING,
            PacketType::Audio,
            s2_id,
            p2_id,
            2,
            60,
            b"back-to-ws",
        )
        .unwrap();
    sock2.send_to(&udp_audio, srv.udp_addr).await.unwrap();

    let ws_reply = loop {
        let frame = tokio::time::timeout(Duration::from_secs(2), st1.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let Message::Binary(bin) = frame {
            break bin;
        }
    };
    let (_, pt_back) = c1
        .open_packet(Direction::ServerToClient, &ws_reply)
        .unwrap();
    assert_eq!(pt_back, b"back-to-ws");

    srv.shutdown();
}

#[tokio::test]
async fn ping_and_audio_use_isolated_replay_windows() {
    let srv = spawn_test_server().await;

    let (mut s1, mut st1, _) = connect_and_auth(srv.http_addr, "test_super_secret_12345").await;
    let create = serde_json::to_string(&ClientControlMsg::CreateRoom {
        display_name: "Alice".into(),
        pin: None,
        max_peers: Some(4),
    })
    .unwrap();
    s1.send(Message::Text(create.into())).await.unwrap();
    let (p1_id, s1_id, s1_key, s1_salt) = match read_text_msg(&mut st1).await {
        ServerControlMsg::RoomJoined {
            peer_id,
            session_id,
            session_key_hex,
            session_salt_hex,
            ..
        } => (peer_id, session_id, session_key_hex, session_salt_hex),
        other => panic!("expected RoomJoined, got {other:?}"),
    };
    let c1 = decode_cipher(&s1_key, &s1_salt);

    let sock1 = UdpSocket::bind("127.0.0.1:0").await.unwrap();

    // Send 100 audio packets first so audio_seq >> 64
    for seq in 1..=100u32 {
        let pkt = c1
            .seal_packet(
                Direction::ClientToServer,
                FLAG_SPEAKING,
                PacketType::Audio,
                s1_id,
                p1_id,
                seq,
                seq * 20,
                b"frame",
            )
            .unwrap();
        sock1.send_to(&pkt, srv.udp_addr).await.unwrap();
    }

    // Ping seq=1 must still be accepted despite audio_seq=100
    let ping = c1
        .seal_packet(
            Direction::ClientToServer,
            0,
            PacketType::Ping,
            s1_id,
            p1_id,
            1,
            2000,
            &[],
        )
        .unwrap();
    sock1.send_to(&ping, srv.udp_addr).await.unwrap();

    let mut rbuf = [0u8; 256];
    let (n, _) = tokio::time::timeout(Duration::from_secs(2), sock1.recv_from(&mut rbuf))
        .await
        .unwrap()
        .unwrap();
    let (pong_hdr, _) = c1
        .open_packet(Direction::ServerToClient, &rbuf[..n])
        .unwrap();
    assert_eq!(pong_hdr.packet_type, PacketType::Pong);

    srv.shutdown();
}
