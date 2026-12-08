//! Qoro CLI: automated server benchmark & live desktop WASAPI voice client.

mod benchmark;
mod live;

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(name = "qoro-cli", about = "Qoro voice benchmark & live PC client")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run automated RTT, roaming, anti-spoof, DTX, and TCP-fallback verification
    Benchmark(benchmark::BenchmarkArgs),
    /// Join or create a Qoro room with live PC microphone/headset audio
    Join(live::JoinArgs),
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .init();

    let cli = Cli::parse();
    match cli.command {
        Commands::Benchmark(args) => {
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(benchmark::run_benchmark(args))
        }
        Commands::Join(args) => live::run_live(args),
    }
}
