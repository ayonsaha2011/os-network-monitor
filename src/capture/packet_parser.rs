use crate::core::{ConnectionKey, PacketInfo, Protocol};
use anyhow::{anyhow, Result};
use pnet::packet::ethernet::{EtherTypes, EthernetPacket};
use pnet::packet::ip::IpNextHeaderProtocols;
use pnet::packet::ipv4::Ipv4Packet;
use pnet::packet::ipv6::Ipv6Packet;
use pnet::packet::tcp::TcpPacket;
use pnet::packet::udp::UdpPacket;
use pnet::packet::Packet;
use std::net::{IpAddr, SocketAddr};

pub struct ParsedPacket {
    pub connection_key: ConnectionKey,
    pub payload_length: usize,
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

impl ParsedPacket {
    pub fn to_packet_info(self) -> PacketInfo {
        PacketInfo::with_capture_data(
            self.connection_key,
            self.payload_length,
            self.is_outbound,
            self.raw_data,
            self.payload,
            self.src_ip,
            self.dst_ip,
            self.src_port,
            self.dst_port,
            self.protocol_str,
            self.tcp_flags,
        )
    }
}

pub fn parse_packet(data: &[u8], local_ips: &[IpAddr]) -> Result<ParsedPacket> {
    // Parse Ethernet frame
    let ethernet = EthernetPacket::new(data)
        .ok_or_else(|| anyhow!("Failed to parse Ethernet packet"))?;

    match ethernet.get_ethertype() {
        EtherTypes::Ipv4 => parse_ipv4(&ethernet, local_ips),
        EtherTypes::Ipv6 => parse_ipv6(&ethernet, local_ips),
        _ => Err(anyhow!("Unsupported EtherType: {:?}", ethernet.get_ethertype())),
    }
}

fn parse_ipv4(ethernet: &EthernetPacket, local_ips: &[IpAddr]) -> Result<ParsedPacket> {
    let ipv4 = Ipv4Packet::new(ethernet.payload())
        .ok_or_else(|| anyhow!("Failed to parse IPv4 packet"))?;

    let src_ip = IpAddr::V4(ipv4.get_source());
    let dst_ip = IpAddr::V4(ipv4.get_destination());
    let protocol = Protocol::from(ipv4.get_next_level_protocol().0);

    match ipv4.get_next_level_protocol() {
        IpNextHeaderProtocols::Tcp => parse_tcp(ipv4.payload(), src_ip, dst_ip, protocol, local_ips),
        IpNextHeaderProtocols::Udp => parse_udp(ipv4.payload(), src_ip, dst_ip, protocol, local_ips),
        _ => {
            // For other protocols like ICMP, we don't have ports
            let is_outbound = local_ips.contains(&src_ip);
            let (local_addr, remote_addr) = if is_outbound {
                (SocketAddr::new(src_ip, 0), SocketAddr::new(dst_ip, 0))
            } else {
                (SocketAddr::new(dst_ip, 0), SocketAddr::new(src_ip, 0))
            };

            Ok(ParsedPacket {
                connection_key: ConnectionKey::new(protocol, local_addr, remote_addr),
                payload_length: ipv4.payload().len(),
                is_outbound,
                raw_data: ipv4.payload().to_vec(),
                payload: ipv4.payload().to_vec(),
                src_ip: src_ip.to_string(),
                dst_ip: dst_ip.to_string(),
                src_port: 0,
                dst_port: 0,
                protocol_str: format!("{:?}", protocol),
                tcp_flags: None,
            })
        }
    }
}

fn parse_ipv6(ethernet: &EthernetPacket, local_ips: &[IpAddr]) -> Result<ParsedPacket> {
    let ipv6 = Ipv6Packet::new(ethernet.payload())
        .ok_or_else(|| anyhow!("Failed to parse IPv6 packet"))?;

    let src_ip = IpAddr::V6(ipv6.get_source());
    let dst_ip = IpAddr::V6(ipv6.get_destination());
    let protocol = Protocol::from(ipv6.get_next_header().0);

    match ipv6.get_next_header() {
        IpNextHeaderProtocols::Tcp => parse_tcp(ipv6.payload(), src_ip, dst_ip, protocol, local_ips),
        IpNextHeaderProtocols::Udp => parse_udp(ipv6.payload(), src_ip, dst_ip, protocol, local_ips),
        _ => {
            let is_outbound = local_ips.contains(&src_ip);
            let (local_addr, remote_addr) = if is_outbound {
                (SocketAddr::new(src_ip, 0), SocketAddr::new(dst_ip, 0))
            } else {
                (SocketAddr::new(dst_ip, 0), SocketAddr::new(src_ip, 0))
            };

            Ok(ParsedPacket {
                connection_key: ConnectionKey::new(protocol, local_addr, remote_addr),
                payload_length: ipv6.payload().len(),
                is_outbound,
                raw_data: ipv6.payload().to_vec(),
                payload: ipv6.payload().to_vec(),
                src_ip: src_ip.to_string(),
                dst_ip: dst_ip.to_string(),
                src_port: 0,
                dst_port: 0,
                protocol_str: format!("{:?}", protocol),
                tcp_flags: None,
            })
        }
    }
}

fn parse_tcp(
    data: &[u8],
    src_ip: IpAddr,
    dst_ip: IpAddr,
    protocol: Protocol,
    local_ips: &[IpAddr],
) -> Result<ParsedPacket> {
    let tcp = TcpPacket::new(data).ok_or_else(|| anyhow!("Failed to parse TCP packet"))?;

    let src_port = tcp.get_source();
    let dst_port = tcp.get_destination();

    let is_outbound = local_ips.contains(&src_ip);

    let (local_addr, remote_addr) = if is_outbound {
        (
            SocketAddr::new(src_ip, src_port),
            SocketAddr::new(dst_ip, dst_port),
        )
    } else {
        (
            SocketAddr::new(dst_ip, dst_port),
            SocketAddr::new(src_ip, src_port),
        )
    };

    // Extract TCP flags
    let mut flags = Vec::new();
    if tcp.get_flags() & 0x20 != 0 { flags.push("URG"); }
    if tcp.get_flags() & 0x10 != 0 { flags.push("ACK"); }
    if tcp.get_flags() & 0x08 != 0 { flags.push("PSH"); }
    if tcp.get_flags() & 0x04 != 0 { flags.push("RST"); }
    if tcp.get_flags() & 0x02 != 0 { flags.push("SYN"); }
    if tcp.get_flags() & 0x01 != 0 { flags.push("FIN"); }
    let tcp_flags = if flags.is_empty() {
        None
    } else {
        Some(flags.join(", "))
    };

    Ok(ParsedPacket {
        connection_key: ConnectionKey::new(protocol, local_addr, remote_addr),
        payload_length: tcp.payload().len(),
        is_outbound,
        raw_data: data.to_vec(),
        payload: tcp.payload().to_vec(),
        src_ip: src_ip.to_string(),
        dst_ip: dst_ip.to_string(),
        src_port,
        dst_port,
        protocol_str: "TCP".to_string(),
        tcp_flags,
    })
}

fn parse_udp(
    data: &[u8],
    src_ip: IpAddr,
    dst_ip: IpAddr,
    protocol: Protocol,
    local_ips: &[IpAddr],
) -> Result<ParsedPacket> {
    let udp = UdpPacket::new(data).ok_or_else(|| anyhow!("Failed to parse UDP packet"))?;

    let src_port = udp.get_source();
    let dst_port = udp.get_destination();

    let is_outbound = local_ips.contains(&src_ip);

    let (local_addr, remote_addr) = if is_outbound {
        (
            SocketAddr::new(src_ip, src_port),
            SocketAddr::new(dst_ip, dst_port),
        )
    } else {
        (
            SocketAddr::new(dst_ip, dst_port),
            SocketAddr::new(src_ip, src_port),
        )
    };

    Ok(ParsedPacket {
        connection_key: ConnectionKey::new(protocol, local_addr, remote_addr),
        payload_length: udp.payload().len(),
        is_outbound,
        raw_data: data.to_vec(),
        payload: udp.payload().to_vec(),
        src_ip: src_ip.to_string(),
        dst_ip: dst_ip.to_string(),
        src_port,
        dst_port,
        protocol_str: "UDP".to_string(),
        tcp_flags: None,
    })
}

pub fn get_local_ips() -> Vec<IpAddr> {
    use pnet::datalink;

    let mut local_ips = Vec::new();

    for iface in datalink::interfaces() {
        for ip in iface.ips {
            local_ips.push(ip.ip());
        }
    }

    // Always include localhost
    local_ips.push(IpAddr::from([127, 0, 0, 1]));
    local_ips.push(IpAddr::from([0, 0, 0, 0, 0, 0, 0, 1]));

    local_ips
}
