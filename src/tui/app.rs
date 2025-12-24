use crate::core::{Filter, NetworkEvent};
use crate::protocol_parser::{self, ParsedProtocol};
use crate::utils::{format_bytes, format_rate};
use std::net::SocketAddr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    Normal,
    FilterInput,
    DetailView,
    Help,
    PacketInspector,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    DownloadRate,
    UploadRate,
    TotalBytes,
    ProcessName,
    Duration,
    PacketCount,
}

#[derive(Debug, Clone)]
pub struct PacketCapture {
    pub timestamp: std::time::Instant,
    pub direction: PacketDirection,
    pub size: usize,
    pub payload: Vec<u8>,
    pub headers: PacketHeaders,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketDirection {
    Outbound,
    Inbound,
}

#[derive(Debug, Clone)]
pub struct PacketHeaders {
    pub src_ip: String,
    pub dst_ip: String,
    pub src_port: u16,
    pub dst_port: u16,
    pub protocol: String,
    pub tcp_flags: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ConnectionDisplay {
    pub pid: Option<u32>,
    pub process_name: String,
    pub remote_addr: SocketAddr,
    pub remote_host: Option<String>,
    pub protocol: String,
    pub send_rate: f64,
    pub recv_rate: f64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub packets_sent: u64,
    pub packets_received: u64,
    pub state: String,
    pub duration_secs: u64,
    pub captured_packets: Vec<PacketCapture>,
    pub max_captured_packets: usize,
    pub parsed_protocol: Option<ParsedProtocol>,
    pub payload_preview: Option<String>,
}

impl From<NetworkEvent> for ConnectionDisplay {
    fn from(event: NetworkEvent) -> Self {
        // Parse protocol from first captured packet with payload (before consuming event.captured_packets)
        let (parsed_protocol, payload_preview) = if let Some(packet) = event.captured_packets.first() {
            if !packet.payload.is_empty() {
                let parsed = protocol_parser::detect_protocol(&packet.payload, event.remote_addr.port());
                let preview = protocol_parser::get_payload_preview(&packet.payload, 300);
                (Some(parsed), Some(preview))
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        // Convert captured packets from core format to TUI format
        let captured_packets = event.captured_packets
            .into_iter()
            .map(|cp| PacketCapture {
                timestamp: cp.timestamp,
                direction: if cp.is_outbound {
                    PacketDirection::Outbound
                } else {
                    PacketDirection::Inbound
                },
                size: cp.size,
                payload: cp.payload,
                headers: PacketHeaders {
                    src_ip: cp.src_ip,
                    dst_ip: cp.dst_ip,
                    src_port: cp.src_port,
                    dst_port: cp.dst_port,
                    protocol: cp.protocol_str,
                    tcp_flags: cp.tcp_flags,
                },
            })
            .collect();

        Self {
            pid: event.pid,
            process_name: event.process_name,
            remote_addr: event.remote_addr,
            remote_host: event.remote_host,
            protocol: event.protocol.to_string(),
            send_rate: event.send_rate,
            recv_rate: event.recv_rate,
            bytes_sent: event.bytes_sent,
            bytes_received: event.bytes_received,
            packets_sent: event.packets_sent,
            packets_received: event.packets_received,
            state: event.state.to_string(),
            duration_secs: event.duration_secs,
            captured_packets,
            max_captured_packets: 100,
            parsed_protocol,
            payload_preview,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterField {
    Process,
    Protocol,
    Port,
    Ip,
    State,
}

pub struct App {
    pub connections: Vec<ConnectionDisplay>,
    pub filtered_connections: Vec<ConnectionDisplay>,
    pub selected_index: usize,
    pub filter: Filter,
    pub filter_input: String,
    pub filter_protocol: Option<String>,
    pub filter_port: Option<String>,
    pub filter_ip: Option<String>,
    pub filter_state: Option<String>,
    pub active_filter_field: FilterField,
    pub mode: AppMode,
    pub scroll_offset: usize,
    pub viewport_height: usize,
    pub total_upload_rate: f64,
    pub total_download_rate: f64,
    pub upload_rate_history: Vec<f64>,
    pub download_rate_history: Vec<f64>,
    pub should_quit: bool,
    pub paused: bool,
    pub sort_by: SortBy,
    pub sort_ascending: bool,
    pub connection_count_history: Vec<usize>,
    pub max_history_size: usize,
    pub payload_capture_enabled: bool,
    pub max_payload_size: usize,
    pub selected_packet_index: usize,
    pub packet_scroll_offset: usize,
}

impl App {
    pub fn new(filter: Filter) -> Self {
        Self {
            connections: Vec::new(),
            filtered_connections: Vec::new(),
            selected_index: 0,
            filter_input: filter.process_name.clone().unwrap_or_default(),
            filter_protocol: None,
            filter_port: None,
            filter_ip: None,
            filter_state: None,
            active_filter_field: FilterField::Process,
            filter,
            mode: AppMode::Normal,
            scroll_offset: 0,
            viewport_height: 10, // Will be updated based on terminal size
            total_upload_rate: 0.0,
            total_download_rate: 0.0,
            upload_rate_history: Vec::new(),
            download_rate_history: Vec::new(),
            should_quit: false,
            paused: false,
            sort_by: SortBy::DownloadRate,
            sort_ascending: false,
            connection_count_history: Vec::new(),
            max_history_size: 60,
            payload_capture_enabled: true, // Enable by default (requires root anyway)
            max_payload_size: 1500, // Standard MTU size
            selected_packet_index: 0,
            packet_scroll_offset: 0,
        }
    }

    pub fn update_event(&mut self, event: NetworkEvent) {
        if self.paused {
            return;
        }

        let conn_display = ConnectionDisplay::from(event);

        // Find existing connection or add new
        let key = (conn_display.pid, conn_display.remote_addr);

        if let Some(idx) = self.connections.iter().position(|c| {
            (c.pid, c.remote_addr) == key
        }) {
            self.connections[idx] = conn_display;
        } else {
            self.connections.push(conn_display);
        }

        // Recalculate total rates
        self.update_total_rates();

        // Update connection count history
        self.connection_count_history.push(self.connections.len());
        if self.connection_count_history.len() > self.max_history_size {
            self.connection_count_history.remove(0);
        }

        // Apply sorting
        self.sort_connections();

        // Update filtered connections
        self.apply_filter();
    }

    fn update_total_rates(&mut self) {
        self.total_upload_rate = self.connections.iter().map(|c| c.send_rate).sum();
        self.total_download_rate = self.connections.iter().map(|c| c.recv_rate).sum();

        // Track bandwidth history for sparkline graphs
        self.upload_rate_history.push(self.total_upload_rate);
        if self.upload_rate_history.len() > self.max_history_size {
            self.upload_rate_history.remove(0);
        }

        self.download_rate_history.push(self.total_download_rate);
        if self.download_rate_history.len() > self.max_history_size {
            self.download_rate_history.remove(0);
        }
    }

    fn sort_connections(&mut self) {
        use std::cmp::Ordering;

        self.connections.sort_by(|a, b| {
            let ordering = match self.sort_by {
                SortBy::DownloadRate => b.recv_rate.partial_cmp(&a.recv_rate).unwrap_or(Ordering::Equal),
                SortBy::UploadRate => b.send_rate.partial_cmp(&a.send_rate).unwrap_or(Ordering::Equal),
                SortBy::TotalBytes => {
                    let a_total = a.bytes_sent + a.bytes_received;
                    let b_total = b.bytes_sent + b.bytes_received;
                    b_total.cmp(&a_total)
                }
                SortBy::ProcessName => a.process_name.to_lowercase().cmp(&b.process_name.to_lowercase()),
                SortBy::Duration => b.duration_secs.cmp(&a.duration_secs),
                SortBy::PacketCount => {
                    let a_total = a.packets_sent + a.packets_received;
                    let b_total = b.packets_sent + b.packets_received;
                    b_total.cmp(&a_total)
                }
            };

            if self.sort_ascending {
                ordering.reverse()
            } else {
                ordering
            }
        });
    }

    fn apply_filter(&mut self) {
        let filter_text = self.filter_input.to_lowercase();
        let has_any_filter = !filter_text.is_empty()
            || self.filter_protocol.is_some()
            || self.filter_port.is_some()
            || self.filter_ip.is_some()
            || self.filter_state.is_some();

        if !has_any_filter {
            self.filtered_connections = self.connections.clone();
        } else {
            self.filtered_connections = self.connections
                .iter()
                .filter(|c| {
                    // Process name filter
                    let process_match = filter_text.is_empty() ||
                        c.process_name.to_lowercase().contains(&filter_text);

                    // Protocol filter
                    let protocol_match = self.filter_protocol.as_ref()
                        .map(|p| c.protocol.to_uppercase().contains(&p.to_uppercase()))
                        .unwrap_or(true);

                    // Port filter
                    let port_match = self.filter_port.as_ref()
                        .and_then(|p| p.parse::<u16>().ok())
                        .map(|p| c.remote_addr.port() == p)
                        .unwrap_or(true);

                    // IP filter
                    let ip_match = self.filter_ip.as_ref()
                        .map(|ip| c.remote_addr.ip().to_string().contains(ip))
                        .unwrap_or(true);

                    // State filter
                    let state_match = self.filter_state.as_ref()
                        .map(|s| c.state.to_lowercase().contains(&s.to_lowercase()))
                        .unwrap_or(true);

                    process_match && protocol_match && port_match && ip_match && state_match
                })
                .cloned()
                .collect();
        }

        // Reset selection if out of bounds
        if self.selected_index >= self.filtered_connections.len() && !self.filtered_connections.is_empty() {
            self.selected_index = self.filtered_connections.len() - 1;
        }

        // Adjust scroll offset if needed
        self.update_scroll_position();
    }

    fn update_scroll_position(&mut self) {
        if self.filtered_connections.is_empty() {
            self.scroll_offset = 0;
            return;
        }

        // Ensure selected item is visible
        if self.selected_index < self.scroll_offset {
            self.scroll_offset = self.selected_index;
        } else if self.selected_index >= self.scroll_offset + self.viewport_height {
            self.scroll_offset = self.selected_index.saturating_sub(self.viewport_height - 1);
        }
    }

    pub fn selected_connection(&self) -> Option<&ConnectionDisplay> {
        self.filtered_connections.get(self.selected_index)
    }

    pub fn select_next(&mut self) {
        if !self.filtered_connections.is_empty() {
            self.selected_index = (self.selected_index + 1).min(self.filtered_connections.len() - 1);
            self.update_scroll_position();
        }
    }

    pub fn select_previous(&mut self) {
        if self.selected_index > 0 {
            self.selected_index -= 1;
            self.update_scroll_position();
        }
    }

    pub fn jump_to_top(&mut self) {
        self.selected_index = 0;
        self.scroll_offset = 0;
    }

    pub fn jump_to_bottom(&mut self) {
        if !self.filtered_connections.is_empty() {
            self.selected_index = self.filtered_connections.len() - 1;
            self.update_scroll_position();
        }
    }

    pub fn scroll_down(&mut self) {
        self.scroll_offset = self.scroll_offset.saturating_add(1);
    }

    pub fn scroll_up(&mut self) {
        self.scroll_offset = self.scroll_offset.saturating_sub(1);
    }

    pub fn enter_filter_mode(&mut self) {
        self.mode = AppMode::FilterInput;
    }

    pub fn exit_filter_mode(&mut self) {
        self.mode = AppMode::Normal;
    }

    pub fn enter_detail_view(&mut self) {
        if self.selected_connection().is_some() {
            self.mode = AppMode::DetailView;
        }
    }

    pub fn exit_detail_view(&mut self) {
        self.mode = AppMode::Normal;
    }

    pub fn add_filter_char(&mut self, c: char) {
        match self.active_filter_field {
            FilterField::Process => self.filter_input.push(c),
            FilterField::Protocol => {
                self.filter_protocol.get_or_insert_with(String::new).push(c);
            }
            FilterField::Port => {
                self.filter_port.get_or_insert_with(String::new).push(c);
            }
            FilterField::Ip => {
                self.filter_ip.get_or_insert_with(String::new).push(c);
            }
            FilterField::State => {
                self.filter_state.get_or_insert_with(String::new).push(c);
            }
        }
        self.apply_filter();
    }

    pub fn delete_filter_char(&mut self) {
        match self.active_filter_field {
            FilterField::Process => {
                self.filter_input.pop();
            }
            FilterField::Protocol => {
                if let Some(ref mut s) = self.filter_protocol {
                    s.pop();
                    if s.is_empty() {
                        self.filter_protocol = None;
                    }
                }
            }
            FilterField::Port => {
                if let Some(ref mut s) = self.filter_port {
                    s.pop();
                    if s.is_empty() {
                        self.filter_port = None;
                    }
                }
            }
            FilterField::Ip => {
                if let Some(ref mut s) = self.filter_ip {
                    s.pop();
                    if s.is_empty() {
                        self.filter_ip = None;
                    }
                }
            }
            FilterField::State => {
                if let Some(ref mut s) = self.filter_state {
                    s.pop();
                    if s.is_empty() {
                        self.filter_state = None;
                    }
                }
            }
        }
        self.apply_filter();
    }

    pub fn cycle_filter_field(&mut self) {
        self.active_filter_field = match self.active_filter_field {
            FilterField::Process => FilterField::Protocol,
            FilterField::Protocol => FilterField::Port,
            FilterField::Port => FilterField::Ip,
            FilterField::Ip => FilterField::State,
            FilterField::State => FilterField::Process,
        };
    }

    pub fn clear_filter(&mut self) {
        self.filter_input.clear();
        self.filter_protocol = None;
        self.filter_port = None;
        self.filter_ip = None;
        self.filter_state = None;
        self.apply_filter();
    }

    pub fn clear_current_filter(&mut self) {
        match self.active_filter_field {
            FilterField::Process => self.filter_input.clear(),
            FilterField::Protocol => self.filter_protocol = None,
            FilterField::Port => self.filter_port = None,
            FilterField::Ip => self.filter_ip = None,
            FilterField::State => self.filter_state = None,
        }
        self.apply_filter();
    }

    pub fn get_current_filter_value(&self) -> String {
        match self.active_filter_field {
            FilterField::Process => self.filter_input.clone(),
            FilterField::Protocol => self.filter_protocol.clone().unwrap_or_default(),
            FilterField::Port => self.filter_port.clone().unwrap_or_default(),
            FilterField::Ip => self.filter_ip.clone().unwrap_or_default(),
            FilterField::State => self.filter_state.clone().unwrap_or_default(),
        }
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
    }

    pub fn cycle_sort(&mut self) {
        self.sort_by = match self.sort_by {
            SortBy::DownloadRate => SortBy::UploadRate,
            SortBy::UploadRate => SortBy::TotalBytes,
            SortBy::TotalBytes => SortBy::ProcessName,
            SortBy::ProcessName => SortBy::Duration,
            SortBy::Duration => SortBy::PacketCount,
            SortBy::PacketCount => SortBy::DownloadRate,
        };
        self.sort_connections();
        self.apply_filter();
    }

    pub fn toggle_sort_order(&mut self) {
        self.sort_ascending = !self.sort_ascending;
        self.sort_connections();
        self.apply_filter();
    }

    pub fn enter_help(&mut self) {
        self.mode = AppMode::Help;
    }

    pub fn exit_help(&mut self) {
        self.mode = AppMode::Normal;
    }

    pub fn export_to_csv(&self) -> String {
        let mut csv = String::from("PID,Process,Protocol,Remote IP,Remote Port,Remote Host,Upload Rate,Download Rate,Bytes Sent,Bytes Received,Packets Sent,Packets Received,State,Duration\n");

        for conn in &self.filtered_connections {
            let pid = conn.pid.map(|p| p.to_string()).unwrap_or_else(|| "Unknown".to_string());
            let remote_host = conn.remote_host.as_deref().unwrap_or("N/A");

            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                pid,
                conn.process_name,
                conn.protocol,
                conn.remote_addr.ip(),
                conn.remote_addr.port(),
                remote_host,
                conn.send_rate,
                conn.recv_rate,
                conn.bytes_sent,
                conn.bytes_received,
                conn.packets_sent,
                conn.packets_received,
                conn.state,
                conn.duration_secs
            ));
        }

        csv
    }

    pub fn export_to_json(&self) -> String {
        use serde_json::json;

        let connections_json: Vec<_> = self.filtered_connections.iter().map(|conn| {
            json!({
                "pid": conn.pid,
                "process_name": conn.process_name,
                "protocol": conn.protocol,
                "remote_ip": conn.remote_addr.ip().to_string(),
                "remote_port": conn.remote_addr.port(),
                "remote_host": conn.remote_host,
                "upload_rate": conn.send_rate,
                "download_rate": conn.recv_rate,
                "bytes_sent": conn.bytes_sent,
                "bytes_received": conn.bytes_received,
                "packets_sent": conn.packets_sent,
                "packets_received": conn.packets_received,
                "state": conn.state,
                "duration_secs": conn.duration_secs
            })
        }).collect();

        serde_json::to_string_pretty(&json!({
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "total_connections": self.connections.len(),
            "filtered_connections": self.filtered_connections.len(),
            "total_upload_rate": self.total_upload_rate,
            "total_download_rate": self.total_download_rate,
            "connections": connections_json
        })).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn get_sort_indicator(&self) -> String {
        let sort_name = match self.sort_by {
            SortBy::DownloadRate => "↓Rate",
            SortBy::UploadRate => "↑Rate",
            SortBy::TotalBytes => "Bytes",
            SortBy::ProcessName => "Name",
            SortBy::Duration => "Time",
            SortBy::PacketCount => "Packets",
        };

        let arrow = if self.sort_ascending { "↑" } else { "↓" };
        format!("{} {}", sort_name, arrow)
    }

    pub fn toggle_payload_capture(&mut self) {
        self.payload_capture_enabled = !self.payload_capture_enabled;
    }

    pub fn enter_packet_inspector(&mut self) {
        if let Some(conn) = self.selected_connection() {
            if !conn.captured_packets.is_empty() {
                self.mode = AppMode::PacketInspector;
                self.selected_packet_index = 0;
                self.packet_scroll_offset = 0;
            }
        }
    }

    pub fn exit_packet_inspector(&mut self) {
        self.mode = AppMode::Normal;
    }

    pub fn select_next_packet(&mut self) {
        if let Some(conn) = self.selected_connection() {
            if !conn.captured_packets.is_empty() {
                self.selected_packet_index = (self.selected_packet_index + 1).min(conn.captured_packets.len() - 1);
            }
        }
    }

    pub fn select_previous_packet(&mut self) {
        if self.selected_packet_index > 0 {
            self.selected_packet_index -= 1;
        }
    }

    pub fn selected_packet(&self) -> Option<&PacketCapture> {
        self.selected_connection()
            .and_then(|conn| conn.captured_packets.get(self.selected_packet_index))
    }

    pub fn export_pcap(&self, filename: &str) -> std::io::Result<()> {
        use std::fs::File;
        use std::io::Write;

        let mut file = File::create(filename)?;

        // Write PCAP global header
        Self::write_pcap_header(&mut file)?;

        // Write packets for selected connection
        if let Some(conn) = self.selected_connection() {
            for packet in &conn.captured_packets {
                Self::write_pcap_packet(&mut file, packet)?;
            }
        }

        Ok(())
    }

    fn write_pcap_header(file: &mut std::fs::File) -> std::io::Result<()> {
        use std::io::Write;

        // PCAP Global Header (24 bytes)
        file.write_all(&0xa1b2c3d4_u32.to_le_bytes())?; // Magic number
        file.write_all(&2_u16.to_le_bytes())?;          // Major version
        file.write_all(&4_u16.to_le_bytes())?;          // Minor version
        file.write_all(&0_u32.to_le_bytes())?;          // Timezone offset
        file.write_all(&0_u32.to_le_bytes())?;          // Timestamp accuracy
        file.write_all(&65535_u32.to_le_bytes())?;      // Snapshot length
        file.write_all(&1_u32.to_le_bytes())?;          // Link-layer header type (Ethernet)

        Ok(())
    }

    fn write_pcap_packet(file: &mut std::fs::File, packet: &PacketCapture) -> std::io::Result<()> {
        use std::io::Write;

        let ts_sec = packet.timestamp.elapsed().as_secs() as u32;
        let ts_usec = packet.timestamp.elapsed().subsec_micros();
        let incl_len = packet.size as u32;
        let orig_len = packet.size as u32;

        // PCAP Packet Header (16 bytes)
        file.write_all(&ts_sec.to_le_bytes())?;
        file.write_all(&ts_usec.to_le_bytes())?;
        file.write_all(&incl_len.to_le_bytes())?;
        file.write_all(&orig_len.to_le_bytes())?;

        // Packet data
        file.write_all(&packet.payload)?;

        Ok(())
    }

    pub fn quit(&mut self) {
        self.should_quit = true;
    }
}

pub fn format_hex_dump(data: &[u8], bytes_per_line: usize) -> Vec<String> {
    let mut lines = Vec::new();

    for (i, chunk) in data.chunks(bytes_per_line).enumerate() {
        let offset = i * bytes_per_line;

        // Format offset
        let mut line = format!("{:08x}  ", offset);

        // Format hex bytes
        let mut hex_part = String::new();
        let mut ascii_part = String::new();

        for (j, &byte) in chunk.iter().enumerate() {
            if j == bytes_per_line / 2 {
                hex_part.push(' ');
            }
            hex_part.push_str(&format!("{:02x} ", byte));

            // ASCII representation
            if byte.is_ascii() && !byte.is_ascii_control() {
                ascii_part.push(byte as char);
            } else {
                ascii_part.push('.');
            }
        }

        // Pad hex part if needed
        let padding_needed = (bytes_per_line * 3) + 1 - hex_part.len();
        for _ in 0..padding_needed {
            hex_part.push(' ');
        }

        line.push_str(&hex_part);
        line.push_str("  |");
        line.push_str(&ascii_part);
        line.push('|');

        lines.push(line);
    }

    lines
}
