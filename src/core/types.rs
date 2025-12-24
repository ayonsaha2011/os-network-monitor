use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Protocol {
    TCP,
    UDP,
    ICMP,
    Other(u8),
}

impl fmt::Display for Protocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Protocol::TCP => write!(f, "TCP"),
            Protocol::UDP => write!(f, "UDP"),
            Protocol::ICMP => write!(f, "ICMP"),
            Protocol::Other(n) => write!(f, "Protocol({})", n),
        }
    }
}

impl From<u8> for Protocol {
    fn from(value: u8) -> Self {
        match value {
            6 => Protocol::TCP,
            17 => Protocol::UDP,
            1 => Protocol::ICMP,
            n => Protocol::Other(n),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ConnectionKey {
    pub protocol: Protocol,
    pub local_addr: SocketAddr,
    pub remote_addr: SocketAddr,
}

impl ConnectionKey {
    pub fn new(protocol: Protocol, local_addr: SocketAddr, remote_addr: SocketAddr) -> Self {
        Self {
            protocol,
            local_addr,
            remote_addr,
        }
    }

    pub fn reverse(&self) -> Self {
        Self {
            protocol: self.protocol,
            local_addr: self.remote_addr,
            remote_addr: self.local_addr,
        }
    }
}

impl fmt::Display for ConnectionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}:{} → {}:{}",
            self.protocol,
            self.local_addr.ip(),
            self.local_addr.port(),
            self.remote_addr.ip(),
            self.remote_addr.port()
        )
    }
}

#[derive(Debug, Clone)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub last_seen: Instant,
}

impl ProcessInfo {
    pub fn new(pid: u32, name: String) -> Self {
        Self {
            pid,
            name,
            last_seen: Instant::now(),
        }
    }

    pub fn update_seen(&mut self) {
        self.last_seen = Instant::now();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionState {
    Listen,
    SynSent,
    SynReceived,
    Established,
    FinWait1,
    FinWait2,
    CloseWait,
    Closing,
    LastAck,
    TimeWait,
    Closed,
    Unknown,
}

impl fmt::Display for ConnectionState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConnectionState::Listen => write!(f, "LISTEN"),
            ConnectionState::SynSent => write!(f, "SYN_SENT"),
            ConnectionState::SynReceived => write!(f, "SYN_RECEIVED"),
            ConnectionState::Established => write!(f, "ESTABLISHED"),
            ConnectionState::FinWait1 => write!(f, "FIN_WAIT1"),
            ConnectionState::FinWait2 => write!(f, "FIN_WAIT2"),
            ConnectionState::CloseWait => write!(f, "CLOSE_WAIT"),
            ConnectionState::Closing => write!(f, "CLOSING"),
            ConnectionState::LastAck => write!(f, "LAST_ACK"),
            ConnectionState::TimeWait => write!(f, "TIME_WAIT"),
            ConnectionState::Closed => write!(f, "CLOSED"),
            ConnectionState::Unknown => write!(f, "UNKNOWN"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConnectionStats {
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub packets_sent: u64,
    pub packets_received: u64,
    pub send_rate: f64,    // bytes/sec
    pub recv_rate: f64,    // bytes/sec
    pub last_packet_time: Instant,
}

impl Default for ConnectionStats {
    fn default() -> Self {
        Self {
            bytes_sent: 0,
            bytes_received: 0,
            packets_sent: 0,
            packets_received: 0,
            send_rate: 0.0,
            recv_rate: 0.0,
            last_packet_time: Instant::now(),
        }
    }
}

impl ConnectionStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update_sent(&mut self, bytes: u64) {
        self.bytes_sent += bytes;
        self.packets_sent += 1;
        self.last_packet_time = Instant::now();
    }

    pub fn update_received(&mut self, bytes: u64) {
        self.bytes_received += bytes;
        self.packets_received += 1;
        self.last_packet_time = Instant::now();
    }

    pub fn total_bytes(&self) -> u64 {
        self.bytes_sent + self.bytes_received
    }

    pub fn total_packets(&self) -> u64 {
        self.packets_sent + self.packets_received
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CapturedPacket {
    #[serde(skip)]
    pub timestamp: Instant,
    pub is_outbound: bool,
    pub size: usize,
    #[serde(skip)]
    pub payload: Vec<u8>,
    pub src_ip: String,
    pub dst_ip: String,
    pub src_port: u16,
    pub dst_port: u16,
    pub protocol_str: String,
    pub tcp_flags: Option<String>,
}

#[derive(Clone)]
pub struct Connection {
    pub key: ConnectionKey,
    pub process: Option<ProcessInfo>,
    pub stats: ConnectionStats,
    pub dns_name: Option<String>,
    pub state: ConnectionState,
    pub first_seen: Instant,
    pub last_seen: Instant,
    pub captured_packets: VecDeque<CapturedPacket>,
}

impl Connection {
    pub fn new(key: ConnectionKey) -> Self {
        let now = Instant::now();
        Self {
            key,
            process: None,
            stats: ConnectionStats::new(),
            dns_name: None,
            state: ConnectionState::Unknown,
            first_seen: now,
            last_seen: now,
            captured_packets: VecDeque::new(),
        }
    }

    pub fn add_captured_packet(&mut self, packet: CapturedPacket, max_packets: usize) {
        self.captured_packets.push_back(packet);
        while self.captured_packets.len() > max_packets {
            self.captured_packets.pop_front();
        }
    }

    pub fn update_last_seen(&mut self) {
        self.last_seen = Instant::now();
    }

    pub fn duration(&self) -> std::time::Duration {
        self.last_seen.duration_since(self.first_seen)
    }

    pub fn is_stale(&self, timeout: std::time::Duration) -> bool {
        Instant::now().duration_since(self.last_seen) > timeout
    }

    pub fn process_name(&self) -> &str {
        self.process
            .as_ref()
            .map(|p| p.name.as_str())
            .unwrap_or("Unknown")
    }

    pub fn process_pid(&self) -> Option<u32> {
        self.process.as_ref().map(|p| p.pid)
    }
}

#[derive(Debug, Clone)]
pub struct PacketInfo {
    pub timestamp: Instant,
    pub connection_key: ConnectionKey,
    pub length: usize,
    pub is_outbound: bool,
    pub raw_data: Vec<u8>,
    pub payload: Vec<u8>,
    pub src_ip: String,
    pub dst_ip: String,
    pub src_port: u16,
    pub dst_port: u16,
    pub protocol_str: String,
    pub tcp_flags: Option<String>,
}

impl PacketInfo {
    pub fn new(connection_key: ConnectionKey, length: usize, is_outbound: bool) -> Self {
        Self {
            timestamp: Instant::now(),
            connection_key,
            length,
            is_outbound,
            raw_data: Vec::new(),
            payload: Vec::new(),
            src_ip: String::new(),
            dst_ip: String::new(),
            src_port: 0,
            dst_port: 0,
            protocol_str: String::new(),
            tcp_flags: None,
        }
    }

    pub fn with_capture_data(
        connection_key: ConnectionKey,
        length: usize,
        is_outbound: bool,
        raw_data: Vec<u8>,
        payload: Vec<u8>,
        src_ip: String,
        dst_ip: String,
        src_port: u16,
        dst_port: u16,
        protocol_str: String,
        tcp_flags: Option<String>,
    ) -> Self {
        Self {
            timestamp: Instant::now(),
            connection_key,
            length,
            is_outbound,
            raw_data,
            payload,
            src_ip,
            dst_ip,
            src_port,
            dst_port,
            protocol_str,
            tcp_flags,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct NetworkEvent {
    pub timestamp: DateTime<Utc>,
    pub pid: Option<u32>,
    pub process_name: String,
    pub protocol: Protocol,
    pub local_addr: SocketAddr,
    pub remote_addr: SocketAddr,
    pub remote_host: Option<String>,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub packets_sent: u64,
    pub packets_received: u64,
    pub send_rate: f64,
    pub recv_rate: f64,
    pub state: ConnectionState,
    pub duration_secs: u64,
    pub captured_packets: Vec<CapturedPacket>,
}

impl From<&Connection> for NetworkEvent {
    fn from(conn: &Connection) -> Self {
        Self {
            timestamp: Utc::now(),
            pid: conn.process_pid(),
            process_name: conn.process_name().to_string(),
            protocol: conn.key.protocol,
            local_addr: conn.key.local_addr,
            remote_addr: conn.key.remote_addr,
            remote_host: conn.dns_name.clone(),
            bytes_sent: conn.stats.bytes_sent,
            bytes_received: conn.stats.bytes_received,
            packets_sent: conn.stats.packets_sent,
            packets_received: conn.stats.packets_received,
            send_rate: conn.stats.send_rate,
            recv_rate: conn.stats.recv_rate,
            state: conn.state,
            duration_secs: conn.duration().as_secs(),
            captured_packets: conn.captured_packets.iter().cloned().collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Filter {
    pub process_name: Option<String>,
    pub port: Option<u16>,
    pub protocol: Option<Protocol>,
}

impl Filter {
    pub fn new() -> Self {
        Self {
            process_name: None,
            port: None,
            protocol: None,
        }
    }

    pub fn matches(&self, conn: &Connection) -> bool {
        if let Some(ref name) = self.process_name {
            if !conn
                .process_name()
                .to_lowercase()
                .contains(&name.to_lowercase())
            {
                return false;
            }
        }

        if let Some(port) = self.port {
            if conn.key.local_addr.port() != port && conn.key.remote_addr.port() != port {
                return false;
            }
        }

        if let Some(protocol) = self.protocol {
            if conn.key.protocol != protocol {
                return false;
            }
        }

        true
    }
}

impl Default for Filter {
    fn default() -> Self {
        Self::new()
    }
}
