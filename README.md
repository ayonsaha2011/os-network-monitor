# OS Network Monitor

A real-time network monitoring tool for macOS that captures and analyzes all network traffic with process attribution, DNS resolution, and comprehensive statistics.

## Features

### Core Monitoring
- **Full Packet Capture**: Captures all TCP/UDP packets in real-time using libpcap
- **Process Attribution**: Maps network connections to processes using lsof
- **DNS Resolution**: Asynchronously resolves IP addresses to domain names with caching
- **Real-time Statistics**: Bandwidth rates, total bytes/packets, connection duration

### Interface Modes
- **Interactive TUI**: Full-featured terminal UI with:
  - Real-time connection list with color-coded information and age tracking
  - Smart viewport scrolling with position indicators (show N-M of Total, percentage)
  - Multi-field filtering (Process, Protocol, Port, IP, State) with Tab navigation
  - Detailed connection view with:
    - Bandwidth visualization bars
    - **Automatic HTTP parsing** showing request/response headers and payloads
    - Protocol detection (HTTP, TLS/SSL, DNS)
    - Raw payload preview for binary protocols
  - Packet inspector with hex dump and PCAP export
  - Live filtering and sorting capabilities
  - Pause/resume functionality
  - Export to CSV/JSON/PCAP
  - Built-in help screen
- **CLI Streaming**: Stream output in multiple formats (stream, table, JSON)

### Advanced Features
- **🔍 Multi-Filter System**: Filter by process, protocol, port, IP, and state simultaneously with Tab navigation
- **📊 Smart Scrolling**: Smooth viewport-based scrolling with position indicators and jump navigation (Home/End)
- **📈 Bandwidth Visualization**: Real-time bandwidth bars in detail panel showing upload/download rates
- **🌐 HTTP Protocol Analysis**: Automatic parsing and display of HTTP request/response headers and payloads
  - Detects HTTP traffic on any port
  - Shows method, path, status codes, all headers
  - Preview of request/response bodies
  - Identifies TLS/SSL encrypted traffic
- **🎯 Connection Age**: Track how long connections have been active (seconds/minutes/hours)
- **📊 Multiple Sort Options**: Sort by download rate, upload rate, total bytes, process name, duration, or packet count
- **⏸️ Pause/Resume**: Freeze the display to examine connections without losing data
- **💾 Export Data**: Export current view to CSV or JSON format, packets to PCAP
- **📦 Full Packet Capture**: Capture and inspect raw packets with hex dump view (last 100 packets per connection)
- **🔬 Packet Inspector**: Browse individual packets with full headers, payload hex dump, and PCAP export
- **🎨 Color Coding**: Visual indicators for upload (red), download (green), and status
- **📍 Scroll Indicators**: Always know your position in the list with percentage and range indicators
- **⌨️ Keyboard Shortcuts**: Comprehensive keyboard controls for all features
- **❓ Interactive Help**: Built-in help screen with all keyboard shortcuts

### Performance
- **Low Overhead**: Efficient packet processing with concurrent architecture
- **Handles 1000+ connections**: Smoothly tracks thousands of active connections
- **Smart Caching**: DNS cache and connection state management
- **Optimized Rendering**: Minimal CPU usage during display updates

## Requirements

- macOS 11.0 or later
- Rust 1.70+ (for building from source)
- Root/sudo privileges (required for packet capture)

## Installation

### Build from Source

```bash
# Clone the repository
git clone <repository-url>
cd os-network-monitor

# Build the release binary
cargo build --release

# The binary will be at target/release/netmon
# Run in TUI mode (default)
sudo target/release/netmon
```

## Usage

### TUI Mode (Interactive - Default)

```bash
# Launch interactive TUI (default mode)
sudo netmon

# With process filter
sudo netmon --process Chrome

# With port filter
sudo netmon --port 443

# With protocol filter
sudo netmon --protocol tcp

# Explicit TUI subcommand (also works)
sudo netmon tui
sudo netmon tui --process Chrome
```

**TUI Controls:**

*Navigation:*
- `↑/↓` or `j/k`: Navigate connections one at a time
- `Page Up/Down`: Fast scroll (10 items at a time)
- `Home`: Jump to top of list
- `End`: Jump to bottom of list

*Viewing:*
- `Enter` or `d`: View detailed information about selected connection
- `i`: Open packet inspector with hex dump view (view captured packets)
- `h` or `?`: Show comprehensive help screen

*Filtering & Sorting:*
- `/`: Enter filter mode (multi-filter support)
- `Tab` (in filter mode): Cycle through filter fields (Process → Protocol → Port → IP → State)
- `s`: Cycle through sort options (↓Rate → ↑Rate → Bytes → Name → Time → Packets)
- `S` (Shift+s): Toggle sort order (ascending/descending)

*Control:*
- `p`: **Pause/Resume** monitoring (freeze display to examine connections)
- `e`: **Export** current view to CSV (`netmon_export.csv`)
- `E` (Shift+e): **Export** current view to JSON (`netmon_export.json`)
- `Esc`: Clear filter / Exit current mode
- `q` or `Ctrl+C`: Quit application

**Detail View Mode:**
- Press `Enter` or `d` while a connection is selected to view full details
- Shows comprehensive information in a centered popup:
  - Process information (name, PID)
  - Connection details (protocol, state, duration)
  - Network addresses (IP, port, hostname)
  - Transfer statistics (bytes, packets, totals)
  - Current upload/download rates with bandwidth visualization bars
  - **HTTP Request/Response Headers**: Automatically parses and displays HTTP headers
    - Method, path, version for requests
    - Status code and text for responses
    - All header key-value pairs (up to 10 shown, with count of remaining)
    - Request/response body preview (first 200 chars)
  - **Payload Preview**: Shows raw payload data for non-HTTP traffic
  - **Protocol Detection**: Identifies TLS/SSL, DNS, and other protocols
- Press `Esc`, `Enter`, or `q` to close the detail view

**Packet Inspector Mode:**
- Press `i` while a connection is selected to inspect captured packets
- Browse individual packets with hex dump view:
  - Packet direction (inbound ↓ / outbound ↑)
  - Timestamp and size
  - Full packet headers (source/dest IP, ports, protocol, TCP flags)
  - Hex dump of packet payload with ASCII representation
  - Up to 100 most recent packets stored per connection
- Navigate packets: `↑/↓` or `j/k` to browse through captured packets
- Export to PCAP: Press `x` to export packets to `netmon_capture.pcap`
- Press `Esc` or `q` to close the packet inspector

**Filter Mode (Multi-Filter):**
- Press `/` to enter filter mode
- The filter bar shows 5 filter fields with active field highlighted:
  - **Process**: Filter by process name (e.g., "Chrome", "firefox")
  - **Protocol**: Filter by protocol (e.g., "TCP", "UDP")
  - **Port**: Filter by remote port number (e.g., "443", "80")
  - **IP**: Filter by remote IP address (e.g., "192.168", "1.1.1.1")
  - **State**: Filter by connection state (e.g., "ESTABLISHED", "TIME_WAIT")
- Press `Tab` to cycle through filter fields
- Type to filter connections in real-time (all filters applied together)
- Active filters shown in **green**, inactive in gray, editing field in **yellow underlined**
- Press `Enter` to apply and exit filter mode
- Press `Esc` to clear all filters and exit filter mode

**Sorting Options:**
The display can be sorted by:
- **↓Rate** (Download rate) - Default
- **↑Rate** (Upload rate)
- **Bytes** (Total bytes transferred)
- **Name** (Process name alphabetically)
- **Time** (Connection duration)
- **Packets** (Total packet count)

Press `s` to cycle through options, `S` to toggle ascending/descending order.

**Pause Feature:**
Press `p` to pause/resume the display. When paused:
- Display freezes for detailed examination
- No new connections are added
- Existing connection stats don't update
- Header shows **[PAUSED]** indicator in red

**Export Features:**
- Press `e` to export current filtered view to `netmon_export.csv`
- Press `E` to export current filtered view to `netmon_export.json`
- Exports include all visible connections with full statistics
- Files are saved in the current directory

## Quick Reference

### Keyboard Shortcuts Summary

| Key | Action |
|-----|--------|
| `↑/↓` or `j/k` | Navigate connections |
| `Page Up/Down` | Fast scroll (10 at a time) |
| `Home` | Jump to top of list |
| `End` | Jump to bottom of list |
| `Enter` or `d` | View connection details |
| `i` | Open packet inspector (view captured packets) |
| `h` or `?` | Show help screen |
| `/` | Enter multi-filter mode |
| `Tab` (in filter) | Cycle filter fields (Process/Protocol/Port/IP/State) |
| `s` | Cycle sort options |
| `S` | Toggle sort order |
| `p` | Pause/Resume monitoring |
| `e` | Export to CSV |
| `E` | Export to JSON |
| `x` (in inspector) | Export packets to PCAP |
| `Esc` | Clear filter / Exit mode |
| `q` or `Ctrl+C` | Quit |

### Sort Options (Press `s` to cycle)
1. **↓Rate** - Download rate (highest first)
2. **↑Rate** - Upload rate (highest first)
3. **Bytes** - Total bytes transferred
4. **Name** - Process name (alphabetical)
5. **Time** - Connection duration (longest first)
6. **Packets** - Total packet count (highest first)

### Stream Mode (CLI)

**Simple Stream:**
```bash
# Continuous stream output
sudo netmon stream

# Example output:
# [2025-12-24 19:30:15] Chrome (927) 54321 → 172.217.1.14:443 | TCP | ↑ 125.00 KB/s 580.00 KB/s
```

**Table View:**
```bash
# Table format with periodic updates
sudo netmon stream --format table --interval 2

# PID   Process  Protocol  Remote           ↑Rate    ↓Rate
# 927   Chrome   TCP       1.1.1.1:443      125KB/s  580KB/s
```

**JSON Stream:**
```bash
# JSON output (machine-readable)
sudo netmon stream --format json

# {"timestamp":"2025-12-24T19:30:15Z","pid":927,"process":"Chrome",...}
```

**Filtering:**
```bash
# Filter by process
sudo netmon stream --process Firefox

# Filter by port
sudo netmon stream --port 443

# Filter by protocol
sudo netmon stream --protocol udp

# Combine filters
sudo netmon stream --process Chrome --port 443 --format table
```

### List Network Devices

```bash
# Show available network interfaces
sudo netmon list-devices
```

### Specify Network Device

```bash
# Monitor specific interface
sudo netmon tui --device en0

# Stream from specific interface
sudo netmon stream --device en1
```

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    Network Monitor                           │
└───────────────┬─────────────────────┬───────────────────────┘
                │                     │
    ┌───────────▼──────────┐  ┌──────▼──────────┐
    │   TUI Mode           │  │  CLI Stream     │
    │  (ratatui)           │  │  Mode           │
    └───────────┬──────────┘  └──────┬──────────┘
                │                     │
                └──────────┬──────────┘
                           │
            ┌──────────────▼─────────────────┐
            │   Event Aggregator             │
            │  (Correlation & Statistics)    │
            └──┬─────────┬──────────┬────────┘
               │         │          │
    ┌──────────▼──┐  ┌──▼─────┐  ┌─▼──────────────┐
    │  Packet     │  │ Process│  │  DNS Resolver  │
    │  Capture    │  │ Mapper │  │  (Async Cache) │
    │  (libpcap)  │  │ (lsof) │  └────────────────┘
    └─────────────┘  └────────┘
```

### Components

1. **Packet Capture** (`src/capture/`):
   - Uses libpcap to capture all TCP/UDP packets
   - Parses Ethernet, IP, TCP, UDP headers
   - Determines packet direction (inbound/outbound)

2. **Process Mapper** (`src/process/`):
   - Runs `lsof -i -n -P` periodically (500ms)
   - Builds connection → process mapping
   - Maintains cache with automatic cleanup

3. **DNS Resolver** (`src/dns/`):
   - Asynchronous reverse DNS lookups
   - LRU cache with configurable TTL (5 minutes)
   - 100ms timeout per lookup

4. **Event Aggregator** (`src/core/`):
   - Correlates packets with processes and DNS
   - Calculates bandwidth rates and statistics
   - Emits network events to display layer

5. **Display Layer** (`src/tui/`, `src/cli/`):
   - TUI: Interactive ratatui interface
   - CLI: Stream, table, or JSON output

## Performance

- **CPU Usage**: 5-15% on typical workloads
- **Memory Usage**: ~50MB base + ~100 bytes per tracked connection
- **Packet Processing**: Handles 100k+ packets/sec
- **Connection Limit**: Efficiently tracks up to 10,000 concurrent connections

## Limitations

1. **Encrypted Traffic**: Cannot inspect HTTPS/TLS payload (only metadata)
2. **Requires Root**: Packet capture requires sudo/root privileges
3. **macOS Only**: Uses macOS-specific tools (lsof) and behaviors
4. **Short-lived Connections**: May miss very brief connections (< 500ms)
5. **VPN Bypass**: Some VPNs/tunnels may bypass packet capture

## Troubleshooting

### "This program requires root privileges"

Packet capture requires elevated privileges. Run with `sudo`:

```bash
sudo netmon tui
```

### "No suitable network device found"

List available devices and specify one explicitly:

```bash
sudo netmon list-devices
sudo netmon tui --device en0
```

### High CPU Usage

If monitoring a very busy network:

1. Use CLI stream mode instead of TUI (lower overhead)
2. Apply filters to reduce traffic volume
3. Monitor a specific interface instead of all

### Missing Connections

Some connections may not show process info due to:

- Connection created before lsof sees it (500ms delay)
- Process terminated before mapping occurs
- Non-standard networking (kernel bypass, raw sockets)

## Development

### Project Structure

```
os-network-monitor/
├── src/
│   ├── main.rs              # Entry point, CLI parsing
│   ├── capture/             # Packet capture (libpcap)
│   ├── process/             # Process mapping (lsof)
│   ├── dns/                 # DNS resolution
│   ├── core/                # Core types, aggregator, statistics
│   ├── tui/                 # Terminal UI (ratatui)
│   ├── cli/                 # CLI streaming modes
│   └── utils/               # Utilities (privilege check, formatting)
└── Cargo.toml
```

### Building

```bash
# Debug build
cargo build

# Release build (optimized)
cargo build --release

# Run tests
cargo test

# Run with logging
RUST_LOG=debug cargo run -- tui
```

### Dependencies

- **pcap**: libpcap bindings for packet capture
- **pnet**: Packet parsing
- **tokio**: Async runtime
- **hickory-resolver**: DNS resolution
- **ratatui**: Terminal UI framework
- **clap**: CLI argument parsing
- **dashmap**: Concurrent HashMap
- See `Cargo.toml` for full list

## License

MIT License - See LICENSE file for details

## Contributing

Contributions welcome! Please feel free to submit issues or pull requests.

## Acknowledgments

- Built with [ratatui](https://github.com/ratatui-org/ratatui) for TUI
- Uses [libpcap](https://www.tcpdump.org/) for packet capture
- Inspired by tools like `iftop`, `nethogs`, and `Little Snitch`
