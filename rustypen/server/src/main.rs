mod config;
mod mapping;
mod protocol;
mod smoothing;
mod win_pen;

use anyhow::{Context, Result};
use clap::Parser;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tracing::{error, info, warn};

#[cfg(windows)]
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

#[derive(Debug, Parser)]
#[command(name = "rustypen-server", about = "S Pen to Windows pen input bridge")]
struct Args {
    #[arg(long, default_value_t = 47474)]
    port: u16,
    #[arg(long)]
    config: Option<PathBuf>,
    #[arg(long)]
    verbose: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    #[cfg(windows)]
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)
            .context("failed to enable per-monitor DPI awareness")?;
    }

    let args = Args::parse();
    let filter = if args.verbose { "debug" } else { "info" };
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(filter))
        .init();

    #[cfg(not(windows))]
    anyhow::bail!("rustypen-server can only run on Windows");

    #[cfg(windows)]
    {
        let config = config::load(args.config.as_deref())
            .context("failed to load RustyPen configuration")?;

        let listener = TcpListener::bind(("0.0.0.0", args.port))
            .await
            .with_context(|| format!("failed to bind TCP port {}", args.port))?;
        info!(
            "RustyPen listening on 0.0.0.0:{} (UDP-like low-latency TCP mode)",
            args.port
        );

        let mut injector = win_pen::PenInjector::new(config.mapping, config.smoothing)
            .context("failed to create synthetic pen device")?;

        loop {
            match listener.accept().await {
                Ok((stream, peer)) => {
                    info!("Android client connected from {peer}");
                    if let Err(error) = handle_connection(stream, &mut injector).await {
                        info!("Android client disconnected: {error}");
                    }
                }
                Err(error) => error!("accept failed: {error}"),
            }
        }
    }
}

#[cfg(windows)]
async fn handle_connection(
    mut stream: TcpStream,
    injector: &mut win_pen::PenInjector,
) -> Result<()> {
    stream.set_nodelay(true)?;
    let monitor_message = serde_json::json!({
        "type": "monitors",
        "monitors": injector.monitors(),
        "preserve_aspect": injector.default_preserve_aspect(),
    });
    let mut monitor_message = serde_json::to_vec(&monitor_message)?;
    monitor_message.push(b'\n');
    stream.write_all(&monitor_message).await?;
    stream.flush().await?;

    injector.begin_connection();

    let mut packet = [0u8; protocol::PACKET_LEN];
    let mut hover_interval = tokio::time::interval(Duration::from_millis(50));
    hover_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let result = loop {
        tokio::select! {
            read_result = stream.read_exact(&mut packet) => {
                if let Err(error) = read_result {
                    break Err(error.into());
                }
                match protocol::parse(&packet) {
                    Some(event) => {
                        tracing::debug!(
                            "pen event x={} y={} pressure={} tilt=({}, {}) flags={:#04x} monitor={} buttons={:#04x}",
                            event.x,
                            event.y,
                            event.pressure,
                            event.tilt_x,
                            event.tilt_y,
                            event.pointer_flags,
                            event.monitor_id,
                            event.buttons
                        );
                        if let Err(error) = injector.inject(&event) {
                            error!("failed to inject pen event: {error}");
                        }
                    }
                    None => warn!("discarded invalid 24-byte packet"),
                }
            }
            _ = hover_interval.tick() => {
                if let Err(error) = injector.inject_hover_if_idle(Instant::now()) {
                    error!("hover keepalive injection failed: {error}");
                }
            }
        }
    };

    injector.end_connection()?;
    result
}
