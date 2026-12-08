//! Library interface for embedding `qoro-server` in integration tests and binaries.

pub mod config;
pub mod state;
pub mod udp;
pub mod ws;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::{TcpListener, UdpSocket};
use tokio::task::JoinHandle;

use crate::config::ServerConfig;
use crate::state::AppState;

/// Running server handles and bound local addresses.
pub struct RunningServer {
    pub state: Arc<AppState>,
    pub http_addr: SocketAddr,
    pub udp_addr: SocketAddr,
    tasks: Vec<JoinHandle<()>>,
}

impl RunningServer {
    /// Stops background server tasks cleanly.
    pub fn shutdown(self) {
        for task in self.tasks {
            task.abort();
        }
    }
}

/// Starts both the WebSocket control server and UDP relay.
pub async fn start_server(config: ServerConfig) -> anyhow::Result<RunningServer> {
    let http_bind = config.http_bind;
    let udp_bind = config.udp_bind;
    let state = AppState::new(config);

    let udp_socket = Arc::new(UdpSocket::bind(udp_bind).await?);
    let udp_addr = udp_socket.local_addr()?;
    state.set_udp_socket(Arc::clone(&udp_socket)).await;

    let tcp_listener = TcpListener::bind(http_bind).await?;
    let http_addr = tcp_listener.local_addr()?;

    let app = ws::router(Arc::clone(&state));
    let http_task = tokio::spawn(async move {
        let _ = axum::serve(
            tcp_listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await;
    });

    let udp_state = Arc::clone(&state);
    let udp_task = tokio::spawn(async move {
        udp::run_udp_relay(udp_socket, udp_state).await;
    });

    let sweep_state = Arc::clone(&state);
    let sweep_task = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(15));
        loop {
            interval.tick().await;
            sweep_state.cleanup_expired().await;
        }
    });

    Ok(RunningServer {
        state,
        http_addr,
        udp_addr,
        tasks: vec![http_task, udp_task, sweep_task],
    })
}
