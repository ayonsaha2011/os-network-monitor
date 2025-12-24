use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use crossbeam_channel::unbounded;
use std::time::Duration;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

mod capture;
mod cli;
mod core;
mod dns;
mod process;
mod protocol_parser;
mod tui;
mod utils;

use capture::PacketCapture;
use cli::{OutputFormat, StreamMode};
use core::{aggregator::EventAggregator, Filter, Protocol};
use dns::DnsResolver;
use process::ProcessMapper;
use utils::check_root_privileges;

#[derive(Parser)]
#[command(
    name = "netmon",
    about = "Real-time network monitoring tool for macOS (runs in TUI mode by default)",
    version = "0.1.0"
)]
struct Cli {
    #[command(subcommand)]
    mode: Option<Mode>,

    /// Network device to monitor (default: auto-detect)
    #[arg(short, long, global = true)]
    device: Option<String>,

    /// Filter by process name (TUI mode)
    #[arg(short, long, global = true)]
    process: Option<String>,

    /// Filter by port (TUI mode)
    #[arg(short = 'P', long, global = true)]
    port: Option<u16>,

    /// Filter by protocol (TUI mode)
    #[arg(long, global = true)]
    protocol: Option<ProtocolArg>,

    /// Enable verbose logging
    #[arg(short, long, global = true)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Mode {
    /// Interactive TUI mode (default)
    Tui {
        /// Filter by process name
        #[arg(short, long)]
        process: Option<String>,

        /// Filter by port
        #[arg(short = 'P', long)]
        port: Option<u16>,

        /// Filter by protocol
        #[arg(long)]
        protocol: Option<ProtocolArg>,
    },

    /// Stream mode (continuous output)
    Stream {
        /// Output format
        #[arg(short, long, default_value = "stream")]
        format: FormatArg,

        /// Filter by process name
        #[arg(short, long)]
        process: Option<String>,

        /// Filter by port
        #[arg(short = 'P', long)]
        port: Option<u16>,

        /// Filter by protocol
        #[arg(long)]
        protocol: Option<ProtocolArg>,

        /// Update interval in seconds (for table format)
        #[arg(short, long, default_value = "1")]
        interval: u64,
    },

    /// List available network devices
    ListDevices,
}

#[derive(ValueEnum, Clone)]
enum FormatArg {
    Stream,
    Table,
    Json,
}

impl From<FormatArg> for OutputFormat {
    fn from(arg: FormatArg) -> Self {
        match arg {
            FormatArg::Stream => OutputFormat::Stream,
            FormatArg::Table => OutputFormat::Table,
            FormatArg::Json => OutputFormat::Json,
        }
    }
}

#[derive(ValueEnum, Clone)]
enum ProtocolArg {
    Tcp,
    Udp,
}

impl From<ProtocolArg> for Protocol {
    fn from(arg: ProtocolArg) -> Self {
        match arg {
            ProtocolArg::Tcp => Protocol::TCP,
            ProtocolArg::Udp => Protocol::UDP,
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize logging
    let log_level = if cli.verbose { "debug" } else { "info" };
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            EnvFilter::new(format!("{}={}", env!("CARGO_PKG_NAME").replace("-", "_"), log_level))
        }))
        .with_target(false)
        .init();

    // Handle list-devices command
    if matches!(cli.mode, Some(Mode::ListDevices)) {
        return list_devices();
    }

    // Check for root privileges
    check_root_privileges().context("Privilege check failed")?;

    info!("Starting OS Network Monitor v{}", env!("CARGO_PKG_VERSION"));

    // Run the selected mode
    match cli.mode {
        // TUI mode with subcommand
        Some(Mode::Tui {
            process,
            port,
            protocol,
        }) => {
            let filter = create_filter(process, port, protocol);
            run_tui(cli.device, filter).await
        }
        // Default TUI mode (no subcommand) - use global filters
        None => {
            let filter = create_filter(cli.process, cli.port, cli.protocol);
            run_tui(cli.device, filter).await
        }
        // Stream mode
        Some(Mode::Stream {
            format,
            process,
            port,
            protocol,
            interval,
        }) => {
            let filter = create_filter(process, port, protocol);
            run_stream(cli.device, format.into(), filter, Duration::from_secs(interval)).await
        }
        // List devices (already handled above)
        Some(Mode::ListDevices) => unreachable!(),
    }
}

fn create_filter(
    process: Option<String>,
    port: Option<u16>,
    protocol: Option<ProtocolArg>,
) -> Filter {
    Filter {
        process_name: process,
        port,
        protocol: protocol.map(|p| p.into()),
    }
}

async fn run_tui(device: Option<String>, filter: Filter) -> Result<()> {
    info!("Starting TUI mode with filter: {:?}", filter);

    // Create channels
    let (packet_tx, packet_rx) = unbounded();
    let (event_tx, event_rx) = unbounded();

    // Initialize components
    let process_mapper = ProcessMapper::new(Duration::from_millis(500));
    let dns_resolver = DnsResolver::new(1000, Duration::from_secs(300), Duration::from_millis(100))
        .await
        .context("Failed to create DNS resolver")?;

    // Start process mapper
    let mapper_clone = process_mapper.clone();
    tokio::spawn(async move {
        mapper_clone.start_background_updates().await;
    });

    // Create and start aggregator
    let aggregator = EventAggregator::new(
        packet_rx,
        event_tx,
        process_mapper,
        dns_resolver,
        Duration::from_secs(5),
        Duration::from_secs(60),
    );

    aggregator.start().await;

    // Start packet capture in a separate thread
    let capture_device = device.clone();
    std::thread::spawn(move || {
        let mut capture = PacketCapture::new(capture_device, packet_tx);
        if let Err(e) = capture.start() {
            error!("Packet capture failed: {}", e);
        }
    });

    // Run TUI
    tui::run_tui(event_rx, filter).await
}

async fn run_stream(
    device: Option<String>,
    format: OutputFormat,
    filter: Filter,
    interval: Duration,
) -> Result<()> {
    info!("Starting stream mode with format: {:?}", format);

    // Create channels
    let (packet_tx, packet_rx) = unbounded();
    let (event_tx, event_rx) = unbounded();

    // Initialize components
    let process_mapper = ProcessMapper::new(Duration::from_millis(500));
    let dns_resolver = DnsResolver::new(1000, Duration::from_secs(300), Duration::from_millis(100))
        .await
        .context("Failed to create DNS resolver")?;

    // Start process mapper
    let mapper_clone = process_mapper.clone();
    tokio::spawn(async move {
        mapper_clone.start_background_updates().await;
    });

    // Create and start aggregator
    let aggregator = EventAggregator::new(
        packet_rx,
        event_tx,
        process_mapper,
        dns_resolver,
        Duration::from_secs(5),
        Duration::from_secs(60),
    );

    aggregator.start().await;

    // Start packet capture in a separate thread
    let capture_device = device.clone();
    std::thread::spawn(move || {
        let mut capture = PacketCapture::new(capture_device, packet_tx);
        if let Err(e) = capture.start() {
            error!("Packet capture failed: {}", e);
        }
    });

    // Run stream mode
    let stream_mode = StreamMode::new(format, filter, interval);
    stream_mode.run(event_rx)
}

fn list_devices() -> Result<()> {
    capture::print_available_devices()
}
