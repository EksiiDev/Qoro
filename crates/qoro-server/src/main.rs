//! `qoro-server` entry point.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if std::env::args().any(|a| a == "--healthcheck") {
        std::process::exit(if run_healthcheck() { 0 } else { 1 });
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = qoro_server::config::ServerConfig::from_env()?;
    let running = qoro_server::start_server(config).await?;

    tracing::info!(
        "qoro-server listening on HTTP/WS {} and UDP {}",
        running.http_addr,
        running.udp_addr
    );

    tokio::signal::ctrl_c().await?;
    tracing::info!("shutting down qoro-server");
    running.shutdown();
    Ok(())
}

/// Built-in zero-dependency container health probe (`qoro-server --healthcheck`).
fn run_healthcheck() -> bool {
    let bind = std::env::var("QORO_HTTP_BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let port = bind
        .rsplit(':')
        .next()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(8080);
    let addr = format!("127.0.0.1:{port}");
    let Ok(mut stream) = TcpStream::connect(&addr) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    if stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .is_err()
    {
        return false;
    }
    let mut buf = [0u8; 64];
    let Ok(n) = stream.read(&mut buf) else {
        return false;
    };
    std::str::from_utf8(&buf[..n])
        .map(|s| s.starts_with("HTTP/1.1 200") || s.starts_with("HTTP/1.0 200"))
        .unwrap_or(false)
}
