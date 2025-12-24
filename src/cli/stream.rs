use crate::cli::formatter::{format_json_event, format_stream_event, OutputFormat};
use crate::core::{Filter, NetworkEvent};
use crate::utils::{format_bytes, format_rate};
use comfy_table::{presets::UTF8_FULL, Cell, Color, Table};
use crossbeam_channel::Receiver;
use std::io::{self, Write};
use std::time::{Duration, Instant};
use tracing::debug;

pub struct StreamMode {
    format: OutputFormat,
    filter: Filter,
    interval: Duration,
    use_color: bool,
}

impl StreamMode {
    pub fn new(format: OutputFormat, filter: Filter, interval: Duration) -> Self {
        Self {
            format,
            filter,
            interval,
            use_color: atty::is(atty::Stream::Stdout),
        }
    }

    pub fn run(&self, event_rx: Receiver<NetworkEvent>) -> anyhow::Result<()> {
        match self.format {
            OutputFormat::Stream => self.run_stream(event_rx),
            OutputFormat::Table => self.run_table(event_rx),
            OutputFormat::Json => self.run_json(event_rx),
        }
    }

    fn run_stream(&self, event_rx: Receiver<NetworkEvent>) -> anyhow::Result<()> {
        let stdout = io::stdout();
        let mut handle = stdout.lock();

        loop {
            match event_rx.recv() {
                Ok(event) => {
                    // Apply filter
                    if !self.matches_filter(&event) {
                        continue;
                    }

                    let line = format_stream_event(&event, self.use_color);
                    writeln!(handle, "{}", line)?;
                    handle.flush()?;
                }
                Err(_) => {
                    debug!("Event channel closed");
                    break;
                }
            }
        }

        Ok(())
    }

    fn run_table(&self, event_rx: Receiver<NetworkEvent>) -> anyhow::Result<()> {
        let mut last_update = Instant::now();
        let mut events = Vec::new();

        println!("Collecting network events... (updates every {:?})", self.interval);
        println!();

        loop {
            // Collect events for the interval
            let timeout = self.interval.saturating_sub(last_update.elapsed());

            match event_rx.recv_timeout(timeout) {
                Ok(event) => {
                    if self.matches_filter(&event) {
                        // Update or add event
                        if let Some(existing) = events.iter_mut().find(|e: &&mut NetworkEvent| {
                            e.pid == event.pid
                                && e.remote_addr == event.remote_addr
                                && e.protocol == event.protocol
                        }) {
                            *existing = event;
                        } else {
                            events.push(event);
                        }
                    }
                }
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                    // Time to update the table
                }
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                    debug!("Event channel closed");
                    break;
                }
            }

            if last_update.elapsed() >= self.interval {
                self.display_table(&events)?;
                last_update = Instant::now();
                events.clear();
            }
        }

        Ok(())
    }

    fn display_table(&self, events: &[NetworkEvent]) -> anyhow::Result<()> {
        // Clear screen
        print!("\x1B[2J\x1B[1;1H");

        let mut table = Table::new();
        table.load_preset(UTF8_FULL);

        table.set_header(vec![
            Cell::new("PID").fg(Color::Cyan),
            Cell::new("Process").fg(Color::Cyan),
            Cell::new("Protocol").fg(Color::Cyan),
            Cell::new("Remote").fg(Color::Cyan),
            Cell::new("Domain").fg(Color::Cyan),
            Cell::new("↑ Rate").fg(Color::Red),
            Cell::new("↓ Rate").fg(Color::Green),
            Cell::new("↑ Total").fg(Color::Red),
            Cell::new("↓ Total").fg(Color::Green),
        ]);

        for event in events {
            let pid_str = event.pid.map(|p| p.to_string()).unwrap_or_else(|| "?".to_string());
            let domain_str = event.remote_host.as_deref().unwrap_or("-");

            table.add_row(vec![
                Cell::new(&pid_str),
                Cell::new(&event.process_name),
                Cell::new(event.protocol.to_string()),
                Cell::new(format!("{}:{}", event.remote_addr.ip(), event.remote_addr.port())),
                Cell::new(domain_str),
                Cell::new(format_rate(event.send_rate)).fg(Color::Red),
                Cell::new(format_rate(event.recv_rate)).fg(Color::Green),
                Cell::new(format_bytes(event.bytes_sent)),
                Cell::new(format_bytes(event.bytes_received)),
            ]);
        }

        println!("{}", table);
        println!("\nActive connections: {}", events.len());
        println!("Press Ctrl+C to exit");

        Ok(())
    }

    fn run_json(&self, event_rx: Receiver<NetworkEvent>) -> anyhow::Result<()> {
        let stdout = io::stdout();
        let mut handle = stdout.lock();

        loop {
            match event_rx.recv() {
                Ok(event) => {
                    if !self.matches_filter(&event) {
                        continue;
                    }

                    let line = format_json_event(&event);
                    writeln!(handle, "{}", line)?;
                    handle.flush()?;
                }
                Err(_) => {
                    debug!("Event channel closed");
                    break;
                }
            }
        }

        Ok(())
    }

    fn matches_filter(&self, event: &NetworkEvent) -> bool {
        if let Some(ref name) = self.filter.process_name {
            if !event.process_name.to_lowercase().contains(&name.to_lowercase()) {
                return false;
            }
        }

        if let Some(port) = self.filter.port {
            if event.local_addr.port() != port && event.remote_addr.port() != port {
                return false;
            }
        }

        if let Some(protocol) = self.filter.protocol {
            if event.protocol != protocol {
                return false;
            }
        }

        true
    }
}
