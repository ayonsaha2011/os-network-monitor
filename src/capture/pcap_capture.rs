use crate::capture::packet_parser::{get_local_ips, parse_packet};
use crate::core::PacketInfo;
use anyhow::{Context, Result};
use crossbeam_channel::Sender;
use pcap::{Active, Capture, Device};
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tracing::{debug, error, info, warn};

pub struct PacketCapture {
    device_name: Option<String>,
    packet_tx: Sender<PacketInfo>,
    running: Arc<AtomicBool>,
    local_ips: Vec<IpAddr>,
}

impl PacketCapture {
    pub fn new(device_name: Option<String>, packet_tx: Sender<PacketInfo>) -> Self {
        let local_ips = get_local_ips();
        info!("Local IPs detected: {:?}", local_ips);

        Self {
            device_name,
            packet_tx,
            running: Arc::new(AtomicBool::new(false)),
            local_ips,
        }
    }

    pub fn get_default_device() -> Result<Device> {
        let devices = Device::list().context("Failed to list network devices")?;

        // Filter out loopback and down interfaces, prefer en0 (typical WiFi on macOS)
        let device = devices
            .iter()
            .find(|d| d.name == "en0")
            .or_else(|| {
                devices.iter().find(|d| {
                    !d.name.contains("lo")
                        && d.flags.is_up()
                        && d.flags.is_running()
                        && !d.addresses.is_empty()
                })
            })
            .or_else(|| devices.first())
            .ok_or_else(|| anyhow::anyhow!("No suitable network device found"))?;

        info!("Using network device: {} ({})", device.name, device.desc.as_deref().unwrap_or("no description"));
        Ok(device.clone())
    }

    pub fn start(&mut self) -> Result<()> {
        self.running.store(true, Ordering::SeqCst);

        let device = if let Some(ref name) = self.device_name {
            Device::list()?
                .into_iter()
                .find(|d| d.name == *name)
                .ok_or_else(|| anyhow::anyhow!("Device {} not found", name))?
        } else {
            Self::get_default_device()?
        };

        info!("Starting packet capture on device: {}", device.name);

        let mut cap = Capture::from_device(device)
            .context("Failed to open capture device")?
            .promisc(true)
            .snaplen(65535)
            .timeout(100) // 100ms timeout for non-blocking capture
            .open()
            .context("Failed to activate capture")?;

        // Set BPF filter to only capture TCP and UDP
        cap.filter("tcp or udp", true)
            .context("Failed to set BPF filter")?;

        info!("Packet capture started successfully");

        self.capture_loop(cap)?;

        Ok(())
    }

    fn capture_loop(&self, mut cap: Capture<Active>) -> Result<()> {
        let mut packet_count = 0u64;

        while self.running.load(Ordering::SeqCst) {
            match cap.next_packet() {
                Ok(packet) => {
                    packet_count += 1;

                    if packet_count % 10000 == 0 {
                        debug!("Processed {} packets", packet_count);
                    }

                    match parse_packet(packet.data, &self.local_ips) {
                        Ok(parsed) => {
                            let packet_info = parsed.to_packet_info();

                            if let Err(e) = self.packet_tx.try_send(packet_info) {
                                warn!("Failed to send packet to aggregator: {}", e);
                            }
                        }
                        Err(e) => {
                            // Don't log every parse error as it's common for unsupported protocols
                            if packet_count % 1000 == 0 {
                                debug!("Failed to parse packet: {}", e);
                            }
                        }
                    }
                }
                Err(pcap::Error::TimeoutExpired) => {
                    // This is expected for non-blocking capture
                    continue;
                }
                Err(e) => {
                    error!("Error capturing packet: {}", e);
                    continue;
                }
            }
        }

        info!("Packet capture stopped. Total packets processed: {}", packet_count);
        Ok(())
    }

    pub fn stop(&self) {
        info!("Stopping packet capture...");
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn list_devices() -> Result<Vec<Device>> {
        Device::list().context("Failed to list network devices")
    }
}

pub fn print_available_devices() -> Result<()> {
    let devices = PacketCapture::list_devices()?;

    println!("Available network devices:");
    println!();

    for device in devices {
        println!("  Name: {}", device.name);
        if let Some(desc) = device.desc {
            println!("  Description: {}", desc);
        }
        println!("  Addresses:");
        for addr in device.addresses {
            println!("    {}", addr.addr);
        }
        println!("  Flags: up={}, running={}, loopback={}",
            device.flags.is_up(),
            device.flags.is_running(),
            device.flags.is_loopback()
        );
        println!();
    }

    Ok(())
}
