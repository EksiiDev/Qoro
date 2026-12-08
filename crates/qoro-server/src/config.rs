//! Runtime configuration loaded from environment variables.

use std::net::SocketAddr;

/// Configuration for the Qoro control and UDP relay server.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub server_secret: String,
    pub http_bind: SocketAddr,
    pub udp_bind: SocketAddr,
    pub public_udp_port: Option<u16>,
    pub max_peers_per_room: u8,
    pub session_timeout_secs: u64,
}

impl ServerConfig {
    /// Loads server configuration from environment variables.
    pub fn from_env() -> anyhow::Result<Self> {
        let server_secret = std::env::var("QORO_SERVER_SECRET")
            .map_err(|_| anyhow::anyhow!("QORO_SERVER_SECRET environment variable must be set"))?;
        if server_secret.trim().len() < 12 {
            anyhow::bail!("QORO_SERVER_SECRET must be at least 12 characters");
        }

        let http_bind: SocketAddr = std::env::var("QORO_HTTP_BIND")
            .unwrap_or_else(|_| "127.0.0.1:8080".to_string())
            .parse()?;

        let udp_bind: SocketAddr = std::env::var("QORO_UDP_BIND")
            .unwrap_or_else(|_| "0.0.0.0:443".to_string())
            .parse()?;

        let public_udp_port = std::env::var("QORO_PUBLIC_UDP_PORT")
            .ok()
            .filter(|v| !v.is_empty())
            .map(|v| v.parse::<u16>())
            .transpose()?;

        let max_peers_per_room = std::env::var("QORO_MAX_PEERS_PER_ROOM")
            .unwrap_or_else(|_| "8".to_string())
            .parse::<u8>()?
            .clamp(2, 32);

        let session_timeout_secs = std::env::var("QORO_SESSION_TIMEOUT_SECS")
            .unwrap_or_else(|_| "120".to_string())
            .parse::<u64>()?
            .max(15);

        Ok(Self {
            server_secret,
            http_bind,
            udp_bind,
            public_udp_port,
            max_peers_per_room,
            session_timeout_secs,
        })
    }
}
