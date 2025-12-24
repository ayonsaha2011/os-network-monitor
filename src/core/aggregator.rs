use crate::core::statistics::RateCalculator;
use crate::core::{Connection, ConnectionKey, NetworkEvent, PacketInfo};
use crate::dns::DnsResolver;
use crate::process::ProcessMapper;
use crossbeam_channel::{Receiver, Sender};
use dashmap::DashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::time;
use tracing::{debug, info};

pub struct EventAggregator {
    connections: Arc<DashMap<ConnectionKey, Connection>>,
    process_mapper: Arc<ProcessMapper>,
    dns_resolver: Arc<DnsResolver>,
    packet_rx: Receiver<PacketInfo>,
    event_tx: Sender<NetworkEvent>,
    rate_window: Duration,
    stale_timeout: Duration,
}

impl EventAggregator {
    pub fn new(
        packet_rx: Receiver<PacketInfo>,
        event_tx: Sender<NetworkEvent>,
        process_mapper: ProcessMapper,
        dns_resolver: DnsResolver,
        rate_window: Duration,
        stale_timeout: Duration,
    ) -> Self {
        Self {
            connections: Arc::new(DashMap::new()),
            process_mapper: Arc::new(process_mapper),
            dns_resolver: Arc::new(dns_resolver),
            packet_rx,
            event_tx,
            rate_window,
            stale_timeout,
        }
    }

    pub async fn start(self) {
        info!("Starting event aggregator");

        // Spawn packet processing task
        let aggregator = Arc::new(self);
        let agg_clone = aggregator.clone();

        tokio::spawn(async move {
            agg_clone.process_packets().await;
        });

        // Spawn periodic tasks
        let agg_clone = aggregator.clone();
        tokio::spawn(async move {
            agg_clone.update_rates().await;
        });

        let agg_clone = aggregator.clone();
        tokio::spawn(async move {
            agg_clone.cleanup_stale_connections().await;
        });

        let agg_clone = aggregator.clone();
        tokio::spawn(async move {
            agg_clone.resolve_dns().await;
        });
    }

    async fn process_packets(&self) {
        loop {
            match self.packet_rx.recv() {
                Ok(packet_info) => {
                    self.handle_packet(packet_info).await;
                }
                Err(_) => {
                    info!("Packet channel closed, stopping packet processing");
                    break;
                }
            }
        }
    }

    async fn handle_packet(&self, packet_info: PacketInfo) {
        let key = packet_info.connection_key.clone();

        // Get or create connection
        let mut conn = self
            .connections
            .entry(key.clone())
            .or_insert_with(|| Connection::new(key.clone()));

        // Update statistics
        if packet_info.is_outbound {
            conn.stats.update_sent(packet_info.length as u64);
        } else {
            conn.stats.update_received(packet_info.length as u64);
        }

        conn.update_last_seen();

        // Store captured packet (keep last 100 packets per connection)
        let captured_packet = crate::core::CapturedPacket {
            timestamp: packet_info.timestamp,
            is_outbound: packet_info.is_outbound,
            size: packet_info.length,
            payload: packet_info.payload,
            src_ip: packet_info.src_ip,
            dst_ip: packet_info.dst_ip,
            src_port: packet_info.src_port,
            dst_port: packet_info.dst_port,
            protocol_str: packet_info.protocol_str,
            tcp_flags: packet_info.tcp_flags,
        };
        conn.add_captured_packet(captured_packet, 100);

        // Try to get process info if not already mapped
        if conn.process.is_none() {
            if let Some(process_info) = self.process_mapper.lookup(&key) {
                conn.process = Some(process_info);
            }
        }
    }

    async fn update_rates(&self) {
        let mut interval = time::interval(Duration::from_secs(1));

        loop {
            interval.tick().await;

            let mut total_upload = 0.0;
            let mut total_download = 0.0;

            // Update rates for all connections and emit events
            for mut entry in self.connections.iter_mut() {
                let conn = entry.value_mut();

                // Calculate rates (simplified - using last second's data)
                // In production, you'd want a more sophisticated rate calculation
                let duration_secs = conn.stats.last_packet_time.elapsed().as_secs_f64().max(1.0);
                conn.stats.send_rate = conn.stats.bytes_sent as f64 / duration_secs;
                conn.stats.recv_rate = conn.stats.bytes_received as f64 / duration_secs;

                total_upload += conn.stats.send_rate;
                total_download += conn.stats.recv_rate;

                // Emit network event
                let event = NetworkEvent::from(&*conn);
                if let Err(e) = self.event_tx.try_send(event) {
                    // Don't log every failure, just occasionally
                    if entry.key().local_addr.port() % 100 == 0 {
                        debug!("Failed to send network event: {}", e);
                    }
                }
            }

            if self.connections.len() % 100 == 0 {
                debug!(
                    "Active connections: {}, Total upload: {:.2} KB/s, Total download: {:.2} KB/s",
                    self.connections.len(),
                    total_upload / 1024.0,
                    total_download / 1024.0
                );
            }
        }
    }

    async fn cleanup_stale_connections(&self) {
        let mut interval = time::interval(Duration::from_secs(30));

        loop {
            interval.tick().await;

            let initial_count = self.connections.len();

            self.connections.retain(|_key, conn| {
                !conn.is_stale(self.stale_timeout)
            });

            let removed = initial_count - self.connections.len();
            if removed > 0 {
                debug!("Cleaned up {} stale connections", removed);
            }
        }
    }

    async fn resolve_dns(&self) {
        let mut interval = time::interval(Duration::from_millis(500));

        loop {
            interval.tick().await;

            // Find connections without DNS names
            let mut to_resolve = Vec::new();

            for entry in self.connections.iter() {
                let conn = entry.value();
                if conn.dns_name.is_none() {
                    let ip = conn.key.remote_addr.ip();
                    // Skip local IPs
                    if !ip.is_loopback() && !ip.is_unspecified() {
                        to_resolve.push((entry.key().clone(), ip));
                    }
                }

                // Limit batch size
                if to_resolve.len() >= 10 {
                    break;
                }
            }

            // Resolve IPs concurrently
            for (key, ip) in to_resolve {
                let dns_resolver = self.dns_resolver.clone();
                let connections = self.connections.clone();

                tokio::spawn(async move {
                    if let Some(hostname) = dns_resolver.lookup(ip).await {
                        if let Some(mut conn) = connections.get_mut(&key) {
                            conn.dns_name = Some(hostname);
                        }
                    }
                });
            }
        }
    }

    pub fn connection_count(&self) -> usize {
        self.connections.len()
    }

    pub fn get_all_connections(&self) -> Vec<Connection> {
        self.connections
            .iter()
            .map(|entry| entry.value().clone())
            .collect()
    }
}
