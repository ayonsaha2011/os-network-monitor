use crate::core::{ConnectionKey, ProcessInfo, Protocol};
use anyhow::{Context, Result};
use regex::Regex;
use std::net::{IpAddr, SocketAddr};
use std::process::Command;
use std::str::FromStr;
use tracing::{debug, warn};

#[derive(Debug, Clone)]
pub struct LsofEntry {
    pub process_name: String,
    pub pid: u32,
    pub connection_key: ConnectionKey,
}

impl LsofEntry {
    pub fn to_process_info(&self) -> ProcessInfo {
        ProcessInfo::new(self.pid, self.process_name.clone())
    }
}

pub fn run_lsof() -> Result<Vec<LsofEntry>> {
    let output = Command::new("lsof")
        .args(&["-i", "-n", "-P"])
        .output()
        .context("Failed to run lsof command")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("lsof command failed: {}", stderr);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_lsof_output(&stdout)
}

pub fn parse_lsof_output(output: &str) -> Result<Vec<LsofEntry>> {
    let mut entries = Vec::new();

    // Skip header line
    for line in output.lines().skip(1) {
        match parse_lsof_line(line) {
            Ok(Some(entry)) => entries.push(entry),
            Ok(None) => continue, // LISTEN or unsupported state
            Err(e) => {
                debug!("Failed to parse lsof line: {} - {}", line, e);
                continue;
            }
        }
    }

    debug!("Parsed {} lsof entries", entries.len());
    Ok(entries)
}

fn parse_lsof_line(line: &str) -> Result<Option<LsofEntry>> {
    // lsof output format (with -n -P flags):
    // COMMAND    PID USER   FD   TYPE DEVICE SIZE/OFF NODE NAME
    // Example lines:
    // "rapportd   927 user   10u  IPv4 0x... TCP *:50605 (LISTEN)"
    // "Google     1234 user   42u  IPv4 0x... TCP 192.168.1.5:54321->172.217.1.14:443 (ESTABLISHED)"
    // "Safari     5678 user   15u  IPv6 0x... TCP [::1]:8080->[::1]:3000 (ESTABLISHED)"

    let parts: Vec<&str> = line.split_whitespace().collect();

    if parts.len() < 10 {
        return Ok(None);
    }

    let process_name = parts[0].to_string();
    let pid: u32 = parts[1].parse().context("Failed to parse PID")?;
    let protocol_str = parts[7]; // TCP or UDP
    let name = parts[8];         // Connection info
    let state = parts.get(9);    // Optional state

    // Parse protocol
    let protocol = match protocol_str {
        "TCP" => Protocol::TCP,
        "UDP" => Protocol::UDP,
        _ => return Ok(None),
    };

    // Skip LISTEN connections as they don't have remote endpoints
    if let Some(&s) = state {
        if s.contains("LISTEN") {
            return Ok(None);
        }
    }

    // Parse the connection string
    let connection_key = parse_connection_string(name, protocol)?;

    Ok(Some(LsofEntry {
        process_name,
        pid,
        connection_key,
    }))
}

fn parse_connection_string(conn_str: &str, protocol: Protocol) -> Result<ConnectionKey> {
    // Connection formats:
    // IPv4: "192.168.1.5:54321->172.217.1.14:443"
    // IPv4 wildcard: "*:8080" or "127.0.0.1:8080"
    // IPv6: "[::1]:8080->[::1]:3000"
    // IPv6 wildcard: "*:8080"

    // Split on '->' for established connections
    if let Some((local_str, remote_str)) = conn_str.split_once("->") {
        let local_addr = parse_socket_addr(local_str)?;
        let remote_addr = parse_socket_addr(remote_str)?;
        return Ok(ConnectionKey::new(protocol, local_addr, remote_addr));
    }

    // For connections without '->', it might be a listening socket or UDP without remote
    // We'll skip these for now
    anyhow::bail!("Unsupported connection format: {}", conn_str)
}

fn parse_socket_addr(addr_str: &str) -> Result<SocketAddr> {
    // Handle different formats:
    // "192.168.1.5:8080"
    // "[::1]:8080"
    // "*:8080"
    // "[::]:8080"

    // Replace wildcards with localhost
    let normalized = addr_str
        .replace("*:", "0.0.0.0:")
        .replace("[::]:", "[::]:"); // Keep IPv6 wildcard as-is

    // Try to parse directly first
    if let Ok(addr) = SocketAddr::from_str(&normalized) {
        return Ok(addr);
    }

    // Handle IPv4 format
    if !normalized.starts_with('[') {
        if let Some((ip_str, port_str)) = normalized.rsplit_once(':') {
            let ip: IpAddr = ip_str.parse()
                .with_context(|| format!("Failed to parse IP: {}", ip_str))?;
            let port: u16 = port_str.parse()
                .with_context(|| format!("Failed to parse port: {}", port_str))?;
            return Ok(SocketAddr::new(ip, port));
        }
    }

    // Handle IPv6 format: [ip]:port
    if normalized.starts_with('[') {
        if let Some(end_bracket) = normalized.find(']') {
            let ip_str = &normalized[1..end_bracket];
            let port_str = &normalized[end_bracket + 2..]; // Skip ']:'

            let ip: IpAddr = ip_str.parse()
                .with_context(|| format!("Failed to parse IPv6: {}", ip_str))?;
            let port: u16 = port_str.parse()
                .with_context(|| format!("Failed to parse port: {}", port_str))?;
            return Ok(SocketAddr::new(ip, port));
        }
    }

    anyhow::bail!("Failed to parse socket address: {}", addr_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_socket_addr_ipv4() {
        let addr = parse_socket_addr("192.168.1.5:8080").unwrap();
        assert_eq!(addr.port(), 8080);
    }

    #[test]
    fn test_parse_socket_addr_ipv6() {
        let addr = parse_socket_addr("[::1]:8080").unwrap();
        assert_eq!(addr.port(), 8080);
    }

    #[test]
    fn test_parse_connection_string() {
        let key = parse_connection_string(
            "192.168.1.5:54321->172.217.1.14:443",
            Protocol::TCP
        ).unwrap();

        assert_eq!(key.protocol, Protocol::TCP);
        assert_eq!(key.local_addr.port(), 54321);
        assert_eq!(key.remote_addr.port(), 443);
    }

    #[test]
    fn test_parse_lsof_line() {
        let line = "Google     1234 user   42u  IPv4 0x123 TCP 192.168.1.5:54321->172.217.1.14:443 (ESTABLISHED)";
        let entry = parse_lsof_line(line).unwrap().unwrap();

        assert_eq!(entry.process_name, "Google");
        assert_eq!(entry.pid, 1234);
        assert_eq!(entry.connection_key.protocol, Protocol::TCP);
    }

    #[test]
    fn test_parse_lsof_line_listen() {
        let line = "rapportd   927 user   10u  IPv4 0x123 TCP *:50605 (LISTEN)";
        let result = parse_lsof_line(line).unwrap();

        // LISTEN connections should be skipped
        assert!(result.is_none());
    }
}
