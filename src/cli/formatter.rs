use crate::core::NetworkEvent;
use crate::utils::{format_bytes, format_packets, format_rate};
use colored::Colorize;

#[derive(Debug, Clone)]
pub enum OutputFormat {
    Stream,
    Table,
    Json,
}

pub fn format_stream_event(event: &NetworkEvent, use_color: bool) -> String {
    let timestamp = event.timestamp.format("%Y-%m-%d %H:%M:%S");
    let process = if let Some(pid) = event.pid {
        format!("{} ({})", event.process_name, pid)
    } else {
        event.process_name.clone()
    };

    let remote = if let Some(ref host) = event.remote_host {
        format!("{}:{} ({})", event.remote_addr.ip(), event.remote_addr.port(), host)
    } else {
        format!("{}:{}", event.remote_addr.ip(), event.remote_addr.port())
    };

    let upload = format_rate(event.send_rate);
    let download = format_rate(event.recv_rate);

    if use_color {
        format!(
            "[{}] {} {} → {} | {} | {} {} {}",
            timestamp.to_string().dimmed(),
            process.cyan(),
            event.local_addr.port().to_string().yellow(),
            remote.green(),
            event.protocol.to_string().blue(),
            "↑".red(),
            upload.red(),
            download.green()
        )
    } else {
        format!(
            "[{}] {} {} → {} | {} | ↑ {} ↓ {}",
            timestamp, process, event.local_addr.port(), remote, event.protocol, upload, download
        )
    }
}

pub fn format_json_event(event: &NetworkEvent) -> String {
    serde_json::to_string(event).unwrap_or_else(|e| format!(r#"{{"error": "{}"}}"#, e))
}
