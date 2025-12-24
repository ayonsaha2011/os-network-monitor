use crate::tui::app::{App, AppMode};
use crate::utils::{format_bytes, format_packets, format_rate};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Row, Table, Wrap},
    Frame,
};

pub fn draw_ui(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  // Header
            Constraint::Length(3),  // Filter input
            Constraint::Min(10),    // Main content
            Constraint::Length(8),  // Detail panel
        ])
        .split(f.size());

    draw_header(f, chunks[0], app);
    draw_filter_input(f, chunks[1], app);
    draw_connections_list(f, chunks[2], app);
    draw_detail_panel(f, chunks[3], app);

    // Draw detail view popup if in DetailView mode
    if app.mode == AppMode::DetailView {
        draw_detail_view_popup(f, app);
    }

    // Draw help screen if in Help mode
    if app.mode == AppMode::Help {
        draw_help_screen(f);
    }

    // Draw packet inspector if in PacketInspector mode
    if app.mode == AppMode::PacketInspector {
        draw_packet_inspector_popup(f, app);
    }
}

fn draw_header(f: &mut Frame, area: Rect, app: &App) {
    let total_count = format!("{} total", app.connections.len());
    let filtered_count = if app.filter_input.is_empty() {
        String::new()
    } else {
        format!(" ({} filtered)", app.filtered_connections.len())
    };

    let pause_indicator = if app.paused {
        Span::styled(" [PAUSED]", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))
    } else {
        Span::raw("")
    };

    let sort_indicator = format!("Sort: {}", app.get_sort_indicator());

    let title = vec![
        Line::from(vec![
            Span::styled("Network Monitor", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            pause_indicator,
            Span::raw("  |  "),
            Span::styled("↑ ", Style::default().fg(Color::Red)),
            Span::raw(format_rate(app.total_upload_rate)),
            Span::raw("  "),
            Span::styled("↓ ", Style::default().fg(Color::Green)),
            Span::raw(format_rate(app.total_download_rate)),
            Span::raw("  |  "),
            Span::styled(total_count, Style::default().fg(Color::Yellow)),
            Span::styled(filtered_count, Style::default().fg(Color::Magenta)),
            Span::raw("  |  "),
            Span::styled(sort_indicator, Style::default().fg(Color::Blue)),
        ]),
        Line::from(vec![
            Span::styled("[↑/↓/j/k]", Style::default().fg(Color::Yellow)),
            Span::raw(" Nav  "),
            Span::styled("[PgUp/PgDn]", Style::default().fg(Color::Yellow)),
            Span::raw(" Fast  "),
            Span::styled("[Home/End]", Style::default().fg(Color::Yellow)),
            Span::raw(" Jump  "),
            Span::styled("[Enter/d]", Style::default().fg(Color::Yellow)),
            Span::raw(" View  "),
            Span::styled("[i]", Style::default().fg(Color::Yellow)),
            Span::raw(" Packets  "),
            Span::styled("[/]", Style::default().fg(Color::Yellow)),
            Span::raw(" Filter  "),
            Span::styled("[s/S]", Style::default().fg(Color::Yellow)),
            Span::raw(" Sort  "),
            Span::styled("[p]", Style::default().fg(Color::Yellow)),
            Span::raw(" Pause  "),
            Span::styled("[e/E]", Style::default().fg(Color::Yellow)),
            Span::raw(" Export  "),
            Span::styled("[h]", Style::default().fg(Color::Yellow)),
            Span::raw(" Help  "),
            Span::styled("[q]", Style::default().fg(Color::Yellow)),
            Span::raw(" Quit"),
        ]),
    ];

    let paragraph = Paragraph::new(title)
        .block(Block::default().borders(Borders::ALL))
        .alignment(Alignment::Left);

    f.render_widget(paragraph, area);
}

fn draw_filter_input(f: &mut Frame, area: Rect, app: &App) {
    use crate::tui::app::FilterField;

    let is_filtering = app.mode == AppMode::FilterInput;

    // Build filter line with tabs
    let mut filter_spans = vec![
        Span::raw("Filters: "),
    ];

    // Process filter
    let process_text = if app.filter_input.is_empty() { "_".to_string() } else { app.filter_input.clone() };
    let process_style = if is_filtering && app.active_filter_field == FilterField::Process {
        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
    } else if !app.filter_input.is_empty() {
        Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    filter_spans.push(Span::styled(format!("[Process: {}]", process_text), process_style));
    filter_spans.push(Span::raw("  "));

    // Protocol filter
    let protocol_text = app.filter_protocol.as_deref().unwrap_or("_");
    let protocol_style = if is_filtering && app.active_filter_field == FilterField::Protocol {
        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
    } else if app.filter_protocol.is_some() {
        Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    filter_spans.push(Span::styled(format!("[Proto: {}]", protocol_text), protocol_style));
    filter_spans.push(Span::raw("  "));

    // Port filter
    let port_text = app.filter_port.as_deref().unwrap_or("_");
    let port_style = if is_filtering && app.active_filter_field == FilterField::Port {
        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
    } else if app.filter_port.is_some() {
        Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    filter_spans.push(Span::styled(format!("[Port: {}]", port_text), port_style));
    filter_spans.push(Span::raw("  "));

    // IP filter
    let ip_text = app.filter_ip.as_deref().unwrap_or("_");
    let ip_style = if is_filtering && app.active_filter_field == FilterField::Ip {
        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
    } else if app.filter_ip.is_some() {
        Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    filter_spans.push(Span::styled(format!("[IP: {}]", ip_text), ip_style));
    filter_spans.push(Span::raw("  "));

    // State filter
    let state_text = app.filter_state.as_deref().unwrap_or("_");
    let state_style = if is_filtering && app.active_filter_field == FilterField::State {
        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
    } else if app.filter_state.is_some() {
        Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    filter_spans.push(Span::styled(format!("[State: {}]", state_text), state_style));

    let filter_line = Line::from(filter_spans);

    // Help text
    let help_text = if is_filtering {
        "Tab: Switch field  |  Enter: Apply  |  ESC: Clear all  |  Type to filter"
    } else {
        "Press / to filter  |  Active filters shown in green"
    };

    let content = vec![
        filter_line,
        Line::from(vec![
            Span::styled(help_text, Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC)),
        ]),
    ];

    let (border_color, border_type) = if is_filtering {
        (Color::Yellow, BorderType::Double)
    } else {
        (Color::Cyan, BorderType::Plain)
    };

    let paragraph = Paragraph::new(content)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(border_type)
                .border_style(Style::default().fg(border_color))
                .title(" Filters "),
        );

    f.render_widget(paragraph, area);
}

fn draw_connections_list(f: &mut Frame, area: Rect, app: &App) {
    // Calculate viewport dimensions
    let inner_area = area.inner(&ratatui::layout::Margin { vertical: 2, horizontal: 1 });
    let viewport_height = inner_area.height.saturating_sub(1) as usize; // Subtract header row

    // Update app viewport height (we need to do this but can't mutate app here)
    // This will be handled by updating scroll_offset calculations

    let header = Row::new(vec![
        "PID",
        "Process",
        "Remote",
        "Proto",
        "↑ Rate",
        "↓ Rate",
        "State",
        "Age",
    ])
    .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
    .bottom_margin(1);

    // Calculate visible range
    let total = app.filtered_connections.len();
    let scroll_offset = app.scroll_offset.min(total.saturating_sub(1));
    let visible_end = (scroll_offset + viewport_height).min(total);

    let rows: Vec<Row> = app
        .filtered_connections
        .iter()
        .enumerate()
        .skip(scroll_offset)
        .take(viewport_height)
        .map(|(idx, conn)| {
            let pid_str = conn.pid.map(|p| p.to_string()).unwrap_or_else(|| "?".to_string());

            let remote = if let Some(ref host) = conn.remote_host {
                format!("{}:{} ({})", conn.remote_addr.ip(), conn.remote_addr.port(), host)
            } else {
                format!("{}:{}", conn.remote_addr.ip(), conn.remote_addr.port())
            };

            let style = if idx == app.selected_index {
                Style::default().bg(Color::DarkGray).fg(Color::White)
            } else {
                Style::default()
            };

            // Format age
            let age = if conn.duration_secs < 60 {
                format!("{}s", conn.duration_secs)
            } else if conn.duration_secs < 3600 {
                format!("{}m", conn.duration_secs / 60)
            } else {
                format!("{}h", conn.duration_secs / 3600)
            };

            Row::new(vec![
                pid_str,
                conn.process_name.clone(),
                remote,
                conn.protocol.clone(),
                format_rate(conn.send_rate),
                format_rate(conn.recv_rate),
                conn.state.clone(),
                age,
            ])
            .style(style)
        })
        .collect();

    let widths = [
        Constraint::Length(8),
        Constraint::Length(15),
        Constraint::Min(25),
        Constraint::Length(6),
        Constraint::Length(12),
        Constraint::Length(12),
        Constraint::Length(15),
        Constraint::Length(6),
    ];

    // Create scroll indicator
    let scroll_indicator = if total == 0 {
        " (0/0) ".to_string()
    } else if total <= viewport_height {
        format!(" ({}/{}) [All] ", app.selected_index + 1, total)
    } else {
        let percent = if total > 0 {
            ((scroll_offset + 1) * 100 / total).min(100)
        } else {
            0
        };
        format!(" ({}/{}) [{}%] ▲{}-{}▼ ",
            app.selected_index + 1,
            total,
            percent,
            scroll_offset + 1,
            visible_end
        )
    };

    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!(" Active Connections {} ", scroll_indicator)),
        )
        .highlight_style(Style::default().bg(Color::DarkGray));

    f.render_widget(table, area);
}

fn draw_detail_panel(f: &mut Frame, area: Rect, app: &App) {
    let content = if let Some(conn) = app.selected_connection() {
        let pid_str = conn.pid.map(|p| p.to_string()).unwrap_or_else(|| "Unknown".to_string());
        let process_info = format!("{} (PID: {})", conn.process_name, pid_str);

        let remote_info = if let Some(ref host) = conn.remote_host {
            format!("{}:{} → {}", conn.remote_addr.ip(), conn.remote_addr.port(), host)
        } else {
            format!("{}:{}", conn.remote_addr.ip(), conn.remote_addr.port())
        };

        let protocol_info = format!("{} ({})", conn.protocol, conn.state);
        let bytes_sent_str = format!("{} ", format_bytes(conn.bytes_sent));
        let bytes_recv_str = format!("{}", format_bytes(conn.bytes_received));
        let packets_info = format!("  |  Packets: ↑ {} ↓ {}",
            format_packets(conn.packets_sent),
            format_packets(conn.packets_received));
        let send_rate_str = format!("{} ", format_rate(conn.send_rate));
        let recv_rate_str = format!("{}", format_rate(conn.recv_rate));

        // Create bandwidth bars
        let max_rate = app.total_upload_rate.max(app.total_download_rate).max(1.0);
        let upload_bar_len = ((conn.send_rate / max_rate) * 40.0) as usize;
        let download_bar_len = ((conn.recv_rate / max_rate) * 40.0) as usize;
        let upload_bar = "█".repeat(upload_bar_len) + &"░".repeat(40 - upload_bar_len);
        let download_bar = "█".repeat(download_bar_len) + &"░".repeat(40 - download_bar_len);

        let duration_str = format!("{}s", conn.duration_secs);

        vec![
            Line::from(vec![
                Span::styled("Process: ", Style::default().fg(Color::Cyan)),
                Span::raw(process_info),
            ]),
            Line::from(vec![
                Span::styled("Remote: ", Style::default().fg(Color::Cyan)),
                Span::raw(remote_info),
            ]),
            Line::from(vec![
                Span::styled("Protocol: ", Style::default().fg(Color::Cyan)),
                Span::raw(protocol_info),
            ]),
            Line::from(vec![
                Span::styled("Transfer: ", Style::default().fg(Color::Cyan)),
                Span::styled("↑ ", Style::default().fg(Color::Red)),
                Span::raw(bytes_sent_str),
                Span::styled("↓ ", Style::default().fg(Color::Green)),
                Span::raw(bytes_recv_str),
                Span::raw(packets_info),
            ]),
            Line::from(vec![
                Span::styled("Rate: ", Style::default().fg(Color::Cyan)),
                Span::styled("↑ ", Style::default().fg(Color::Red)),
                Span::raw(send_rate_str),
                Span::styled("↓ ", Style::default().fg(Color::Green)),
                Span::raw(recv_rate_str),
            ]),
            Line::from(vec![
                Span::raw("      "),
                Span::styled("↑ ", Style::default().fg(Color::Red)),
                Span::styled(upload_bar, Style::default().fg(Color::Red)),
            ]),
            Line::from(vec![
                Span::raw("      "),
                Span::styled("↓ ", Style::default().fg(Color::Green)),
                Span::styled(download_bar, Style::default().fg(Color::Green)),
            ]),
            Line::from(vec![
                Span::styled("Duration: ", Style::default().fg(Color::Cyan)),
                Span::raw(duration_str),
            ]),
        ]
    } else {
        vec![
            Line::from(Span::raw("No connection selected")),
        ]
    };

    let paragraph = Paragraph::new(content)
        .block(Block::default().borders(Borders::ALL).title("Connection Details"))
        .wrap(Wrap { trim: true });

    f.render_widget(paragraph, area);
}

fn draw_detail_view_popup(f: &mut Frame, app: &App) {
    if let Some(conn) = app.selected_connection() {
        // Create centered popup area (80% width, 70% height)
        let area = f.size();
        let popup_width = (area.width as f32 * 0.8) as u16;
        let popup_height = (area.height as f32 * 0.7) as u16;
        let popup_x = (area.width.saturating_sub(popup_width)) / 2;
        let popup_y = (area.height.saturating_sub(popup_height)) / 2;

        let popup_area = Rect::new(popup_x, popup_y, popup_width, popup_height);

        // Build detailed content
        let pid_str = conn.pid.map(|p| p.to_string()).unwrap_or_else(|| "Unknown".to_string());

        let remote_host = conn.remote_host.as_deref().unwrap_or("Not resolved");

        let duration_mins = conn.duration_secs / 60;
        let duration_secs = conn.duration_secs % 60;
        let duration_str = if duration_mins > 0 {
            format!("{}m {}s", duration_mins, duration_secs)
        } else {
            format!("{}s", duration_secs)
        };

        let mut content = vec![
            Line::from(vec![
                Span::styled("═══ PROCESS INFORMATION ═══", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Process Name:     ", Style::default().fg(Color::Yellow)),
                Span::raw(&conn.process_name),
            ]),
            Line::from(vec![
                Span::styled("Process ID (PID): ", Style::default().fg(Color::Yellow)),
                Span::raw(pid_str),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("═══ CONNECTION DETAILS ═══", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Protocol:         ", Style::default().fg(Color::Yellow)),
                Span::raw(&conn.protocol),
            ]),
            Line::from(vec![
                Span::styled("State:            ", Style::default().fg(Color::Yellow)),
                Span::raw(&conn.state),
            ]),
            Line::from(vec![
                Span::styled("Duration:         ", Style::default().fg(Color::Yellow)),
                Span::raw(duration_str),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("═══ NETWORK ADDRESSES ═══", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Remote IP:        ", Style::default().fg(Color::Yellow)),
                Span::raw(format!("{}", conn.remote_addr.ip())),
            ]),
            Line::from(vec![
                Span::styled("Remote Port:      ", Style::default().fg(Color::Yellow)),
                Span::raw(format!("{}", conn.remote_addr.port())),
            ]),
            Line::from(vec![
                Span::styled("Remote Hostname:  ", Style::default().fg(Color::Yellow)),
                Span::raw(remote_host),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("═══ TRANSFER STATISTICS ═══", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Bytes Sent:       ", Style::default().fg(Color::Yellow)),
                Span::styled("↑ ", Style::default().fg(Color::Red)),
                Span::raw(format_bytes(conn.bytes_sent)),
            ]),
            Line::from(vec![
                Span::styled("Bytes Received:   ", Style::default().fg(Color::Yellow)),
                Span::styled("↓ ", Style::default().fg(Color::Green)),
                Span::raw(format_bytes(conn.bytes_received)),
            ]),
            Line::from(vec![
                Span::styled("Total Bytes:      ", Style::default().fg(Color::Yellow)),
                Span::raw(format_bytes(conn.bytes_sent + conn.bytes_received)),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Packets Sent:     ", Style::default().fg(Color::Yellow)),
                Span::styled("↑ ", Style::default().fg(Color::Red)),
                Span::raw(format_packets(conn.packets_sent)),
            ]),
            Line::from(vec![
                Span::styled("Packets Received: ", Style::default().fg(Color::Yellow)),
                Span::styled("↓ ", Style::default().fg(Color::Green)),
                Span::raw(format_packets(conn.packets_received)),
            ]),
            Line::from(vec![
                Span::styled("Total Packets:    ", Style::default().fg(Color::Yellow)),
                Span::raw(format_packets(conn.packets_sent + conn.packets_received)),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("═══ CURRENT RATES ═══", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Upload Rate:      ", Style::default().fg(Color::Yellow)),
                Span::styled("↑ ", Style::default().fg(Color::Red)),
                Span::raw(format_rate(conn.send_rate)),
            ]),
            Line::from(vec![
                Span::styled("Download Rate:    ", Style::default().fg(Color::Yellow)),
                Span::styled("↓ ", Style::default().fg(Color::Green)),
                Span::raw(format_rate(conn.recv_rate)),
            ]),
            Line::from(""),
        ];

        // Add HTTP headers and payload if available
        if let Some(ref parsed) = conn.parsed_protocol {
            use crate::protocol_parser::ParsedProtocol;

            match parsed {
                ParsedProtocol::Http(ref req) => {
                    let mut http_lines = vec![
                        Line::from(""),
                        Line::from(vec![
                            Span::styled("═══ HTTP REQUEST ═══", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                        ]),
                        Line::from(""),
                        Line::from(vec![
                            Span::styled("Method:           ", Style::default().fg(Color::Yellow)),
                            Span::raw(&req.method),
                        ]),
                        Line::from(vec![
                            Span::styled("Path:             ", Style::default().fg(Color::Yellow)),
                            Span::raw(&req.path),
                        ]),
                        Line::from(vec![
                            Span::styled("Version:          ", Style::default().fg(Color::Yellow)),
                            Span::raw(&req.version),
                        ]),
                        Line::from(""),
                        Line::from(vec![
                            Span::styled("Headers:", Style::default().fg(Color::Yellow)),
                        ]),
                    ];

                    // Add important headers
                    for (key, value) in req.headers.iter().take(10) {
                        http_lines.push(Line::from(vec![
                            Span::raw("  "),
                            Span::styled(format!("{}:", key), Style::default().fg(Color::DarkGray)),
                            Span::raw(" "),
                            Span::raw(value),
                        ]));
                    }

                    if req.headers.len() > 10 {
                        http_lines.push(Line::from(vec![
                            Span::styled(format!("  ... and {} more headers", req.headers.len() - 10),
                                Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC)),
                        ]));
                    }

                    if let Some(ref body) = req.body_preview {
                        http_lines.push(Line::from(""));
                        http_lines.push(Line::from(vec![
                            Span::styled("Body Preview:", Style::default().fg(Color::Yellow)),
                        ]));
                        for line in body.lines().take(5) {
                            http_lines.push(Line::from(vec![
                                Span::raw("  "),
                                Span::styled(line, Style::default().fg(Color::White)),
                            ]));
                        }
                    }

                    content.extend(http_lines);
                }
                ParsedProtocol::HttpResponse(ref resp) => {
                    let mut http_lines = vec![
                        Line::from(""),
                        Line::from(vec![
                            Span::styled("═══ HTTP RESPONSE ═══", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                        ]),
                        Line::from(""),
                        Line::from(vec![
                            Span::styled("Status:           ", Style::default().fg(Color::Yellow)),
                            Span::raw(format!("{} {}", resp.status_code, resp.status_text)),
                        ]),
                        Line::from(vec![
                            Span::styled("Version:          ", Style::default().fg(Color::Yellow)),
                            Span::raw(&resp.version),
                        ]),
                        Line::from(""),
                        Line::from(vec![
                            Span::styled("Headers:", Style::default().fg(Color::Yellow)),
                        ]),
                    ];

                    for (key, value) in resp.headers.iter().take(10) {
                        http_lines.push(Line::from(vec![
                            Span::raw("  "),
                            Span::styled(format!("{}:", key), Style::default().fg(Color::DarkGray)),
                            Span::raw(" "),
                            Span::raw(value),
                        ]));
                    }

                    if resp.headers.len() > 10 {
                        http_lines.push(Line::from(vec![
                            Span::styled(format!("  ... and {} more headers", resp.headers.len() - 10),
                                Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC)),
                        ]));
                    }

                    if let Some(ref body) = resp.body_preview {
                        http_lines.push(Line::from(""));
                        http_lines.push(Line::from(vec![
                            Span::styled("Body Preview:", Style::default().fg(Color::Yellow)),
                        ]));
                        for line in body.lines().take(5) {
                            http_lines.push(Line::from(vec![
                                Span::raw("  "),
                                Span::styled(line, Style::default().fg(Color::White)),
                            ]));
                        }
                    }

                    content.extend(http_lines);
                }
                ParsedProtocol::Tls => {
                    content.push(Line::from(""));
                    content.push(Line::from(vec![
                        Span::styled("═══ PROTOCOL INFO ═══", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                    ]));
                    content.push(Line::from(""));
                    content.push(Line::from(vec![
                        Span::styled("Detected:         ", Style::default().fg(Color::Yellow)),
                        Span::raw("TLS/SSL encrypted traffic"),
                    ]));
                }
                ParsedProtocol::Dns => {
                    content.push(Line::from(""));
                    content.push(Line::from(vec![
                        Span::styled("═══ PROTOCOL INFO ═══", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                    ]));
                    content.push(Line::from(""));
                    content.push(Line::from(vec![
                        Span::styled("Detected:         ", Style::default().fg(Color::Yellow)),
                        Span::raw("DNS query/response"),
                    ]));
                }
                ParsedProtocol::Unknown => {
                    // Don't show anything for unknown protocols
                }
            }
        } else if let Some(ref payload) = conn.payload_preview {
            // Show raw payload preview if no protocol was parsed
            content.push(Line::from(""));
            content.push(Line::from(vec![
                Span::styled("═══ PAYLOAD PREVIEW ═══", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]));
            content.push(Line::from(""));
            for line in payload.lines().take(10) {
                content.push(Line::from(vec![
                    Span::raw("  "),
                    Span::styled(line, Style::default().fg(Color::White)),
                ]));
            }
        }

        content.push(Line::from(""));
        content.push(Line::from(vec![
            Span::styled("Press ESC or Enter to close", Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC)),
        ]));

        // Clear the background area
        let clear_block = Block::default()
            .style(Style::default().bg(Color::Black));
        f.render_widget(clear_block, popup_area);

        // Draw the popup
        let paragraph = Paragraph::new(content)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Double)
                    .border_style(Style::default().fg(Color::Cyan))
                    .title(" Connection Details (Full View) ")
                    .style(Style::default().bg(Color::Black)),
            )
            .wrap(Wrap { trim: false });

        f.render_widget(paragraph, popup_area);
    }
}

fn draw_help_screen(f: &mut Frame) {
    let area = f.size();
    let popup_width = (area.width as f32 * 0.9) as u16;
    let popup_height = (area.height as f32 * 0.9) as u16;
    let popup_x = (area.width.saturating_sub(popup_width)) / 2;
    let popup_y = (area.height.saturating_sub(popup_height)) / 2;

    let popup_area = Rect::new(popup_x, popup_y, popup_width, popup_height);

    let help_text = vec![
        Line::from(vec![
            Span::styled("═══ NETWORK MONITOR HELP ═══", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("NAVIGATION", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  ↑/↓ or j/k       ", Style::default().fg(Color::Green)),
            Span::raw("Navigate connections one at a time"),
        ]),
        Line::from(vec![
            Span::styled("  Page Up/Down     ", Style::default().fg(Color::Green)),
            Span::raw("Fast scroll (10 connections at a time)"),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("VIEWING", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  Enter or d       ", Style::default().fg(Color::Green)),
            Span::raw("View detailed information about selected connection"),
        ]),
        Line::from(vec![
            Span::styled("  i                ", Style::default().fg(Color::Green)),
            Span::raw("Open packet inspector with hex dump view"),
        ]),
        Line::from(vec![
            Span::styled("  h or ?           ", Style::default().fg(Color::Green)),
            Span::raw("Show this help screen"),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("FILTERING", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  /                ", Style::default().fg(Color::Green)),
            Span::raw("Enter filter mode (filter by process name)"),
        ]),
        Line::from(vec![
            Span::styled("  Backspace        ", Style::default().fg(Color::Green)),
            Span::raw("Delete character in filter mode"),
        ]),
        Line::from(vec![
            Span::styled("  ESC              ", Style::default().fg(Color::Green)),
            Span::raw("Clear filter or exit current mode"),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("SORTING", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  s                ", Style::default().fg(Color::Green)),
            Span::raw("Cycle through sort options:"),
        ]),
        Line::from(vec![
            Span::raw("                     "),
            Span::styled("↓Rate", Style::default().fg(Color::Magenta)),
            Span::raw(" → "),
            Span::styled("↑Rate", Style::default().fg(Color::Magenta)),
            Span::raw(" → "),
            Span::styled("Bytes", Style::default().fg(Color::Magenta)),
            Span::raw(" → "),
            Span::styled("Name", Style::default().fg(Color::Magenta)),
            Span::raw(" → "),
            Span::styled("Time", Style::default().fg(Color::Magenta)),
            Span::raw(" → "),
            Span::styled("Packets", Style::default().fg(Color::Magenta)),
        ]),
        Line::from(vec![
            Span::styled("  S (Shift+s)      ", Style::default().fg(Color::Green)),
            Span::raw("Toggle sort order (ascending/descending)"),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("CONTROL", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  p                ", Style::default().fg(Color::Green)),
            Span::raw("Pause/Resume monitoring (freeze display)"),
        ]),
        Line::from(vec![
            Span::styled("  q                ", Style::default().fg(Color::Green)),
            Span::raw("Quit application"),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("EXPORT", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  e                ", Style::default().fg(Color::Green)),
            Span::raw("Export current view to CSV (saved to netmon_export.csv)"),
        ]),
        Line::from(vec![
            Span::styled("  E (Shift+e)      ", Style::default().fg(Color::Green)),
            Span::raw("Export current view to JSON (saved to netmon_export.json)"),
        ]),
        Line::from(vec![
            Span::styled("  x (in inspector) ", Style::default().fg(Color::Green)),
            Span::raw("Export captured packets to PCAP (saved to netmon_capture.pcap)"),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("INFORMATION DISPLAYED", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::raw("  • Process name and PID"),
        ]),
        Line::from(vec![
            Span::raw("  • Remote IP address, port, and hostname (when resolved)"),
        ]),
        Line::from(vec![
            Span::raw("  • Protocol (TCP/UDP) and connection state"),
        ]),
        Line::from(vec![
            Span::raw("  • Upload/download rates (bytes per second)"),
        ]),
        Line::from(vec![
            Span::raw("  • Total bytes and packets sent/received"),
        ]),
        Line::from(vec![
            Span::raw("  • Connection duration"),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("COLOR CODING", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  Red    ", Style::default().fg(Color::Red)),
            Span::raw("Upload traffic/rates"),
        ]),
        Line::from(vec![
            Span::styled("  Green  ", Style::default().fg(Color::Green)),
            Span::raw("Download traffic/rates"),
        ]),
        Line::from(vec![
            Span::styled("  Yellow ", Style::default().fg(Color::Yellow)),
            Span::raw("Keyboard shortcuts and important info"),
        ]),
        Line::from(vec![
            Span::styled("  Cyan   ", Style::default().fg(Color::Cyan)),
            Span::raw("Section headers"),
        ]),
        Line::from(vec![
            Span::styled("  Blue   ", Style::default().fg(Color::Blue)),
            Span::raw("Sort indicator"),
        ]),
        Line::from(""),
        Line::from(""),
        Line::from(vec![
            Span::styled("Press ESC, q, or h to close this help screen", Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC)),
        ]),
    ];

    let clear_block = Block::default()
        .style(Style::default().bg(Color::Black));
    f.render_widget(clear_block, popup_area);

    let paragraph = Paragraph::new(help_text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Double)
                .border_style(Style::default().fg(Color::Cyan))
                .title(" Help - Keyboard Shortcuts & Features ")
                .style(Style::default().bg(Color::Black)),
        )
        .wrap(Wrap { trim: false });

    f.render_widget(paragraph, popup_area);
}

fn draw_packet_inspector_popup(f: &mut Frame, app: &App) {
    if let Some(conn) = app.selected_connection() {
        // Create centered popup area (95% width, 95% height)
        let area = f.size();
        let popup_width = (area.width as f32 * 0.95) as u16;
        let popup_height = (area.height as f32 * 0.95) as u16;
        let popup_x = (area.width.saturating_sub(popup_width)) / 2;
        let popup_y = (area.height.saturating_sub(popup_height)) / 2;

        let popup_area = Rect::new(popup_x, popup_y, popup_width, popup_height);

        // Build packet list content
        let mut content = vec![
            Line::from(vec![
                Span::styled("═══ PACKET INSPECTOR ═══", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Connection: ", Style::default().fg(Color::Yellow)),
                Span::raw(format!("{} → {}:{}",
                    conn.process_name,
                    conn.remote_addr.ip(),
                    conn.remote_addr.port())),
            ]),
            Line::from(vec![
                Span::styled("Captured Packets: ", Style::default().fg(Color::Yellow)),
                Span::raw(format!("{}", conn.captured_packets.len())),
            ]),
            Line::from(""),
        ];

        if conn.captured_packets.is_empty() {
            content.push(Line::from(vec![
                Span::styled("No packets captured yet.", Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC)),
            ]));
            content.push(Line::from(""));
            content.push(Line::from(vec![
                Span::styled("Packets will appear here as they are captured.", Style::default().fg(Color::DarkGray)),
            ]));
        } else {
            // Display selected packet details
            if let Some(packet) = conn.captured_packets.get(app.selected_packet_index) {
                let direction_str = match packet.direction {
                    crate::tui::app::PacketDirection::Outbound => "↑ Outbound",
                    crate::tui::app::PacketDirection::Inbound => "↓ Inbound",
                };
                let direction_color = match packet.direction {
                    crate::tui::app::PacketDirection::Outbound => Color::Red,
                    crate::tui::app::PacketDirection::Inbound => Color::Green,
                };

                let elapsed = packet.timestamp.elapsed().as_secs_f64();
                let timestamp_str = format!("{:.3}s ago", elapsed);

                content.push(Line::from(vec![
                    Span::styled("─── Packet Details ───", Style::default().fg(Color::Cyan)),
                ]));
                content.push(Line::from(""));
                content.push(Line::from(vec![
                    Span::styled("Packet #:         ", Style::default().fg(Color::Yellow)),
                    Span::raw(format!("{} of {}", app.selected_packet_index + 1, conn.captured_packets.len())),
                ]));
                content.push(Line::from(vec![
                    Span::styled("Direction:        ", Style::default().fg(Color::Yellow)),
                    Span::styled(direction_str, Style::default().fg(direction_color)),
                ]));
                content.push(Line::from(vec![
                    Span::styled("Timestamp:        ", Style::default().fg(Color::Yellow)),
                    Span::raw(timestamp_str),
                ]));
                content.push(Line::from(vec![
                    Span::styled("Size:             ", Style::default().fg(Color::Yellow)),
                    Span::raw(format_bytes(packet.size as u64)),
                ]));
                content.push(Line::from(""));

                content.push(Line::from(vec![
                    Span::styled("─── Headers ───", Style::default().fg(Color::Cyan)),
                ]));
                content.push(Line::from(""));
                content.push(Line::from(vec![
                    Span::styled("Source:           ", Style::default().fg(Color::Yellow)),
                    Span::raw(format!("{}:{}", packet.headers.src_ip, packet.headers.src_port)),
                ]));
                content.push(Line::from(vec![
                    Span::styled("Destination:      ", Style::default().fg(Color::Yellow)),
                    Span::raw(format!("{}:{}", packet.headers.dst_ip, packet.headers.dst_port)),
                ]));
                content.push(Line::from(vec![
                    Span::styled("Protocol:         ", Style::default().fg(Color::Yellow)),
                    Span::raw(&packet.headers.protocol),
                ]));
                if let Some(ref flags) = packet.headers.tcp_flags {
                    content.push(Line::from(vec![
                        Span::styled("TCP Flags:        ", Style::default().fg(Color::Yellow)),
                        Span::raw(flags),
                    ]));
                }
                content.push(Line::from(""));

                // Add hex dump
                content.push(Line::from(vec![
                    Span::styled("─── Payload (Hex Dump) ───", Style::default().fg(Color::Cyan)),
                ]));
                content.push(Line::from(""));

                if packet.payload.is_empty() {
                    content.push(Line::from(vec![
                        Span::styled("No payload data", Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC)),
                    ]));
                } else {
                    let hex_lines = crate::tui::app::format_hex_dump(&packet.payload, 16);

                    // Only show first 20 lines of hex dump to avoid overflow
                    let max_lines = 20.min(hex_lines.len());
                    for line in &hex_lines[..max_lines] {
                        let line_str = line.clone();
                        content.push(Line::from(vec![
                            Span::styled(line_str, Style::default().fg(Color::White)),
                        ]));
                    }

                    if hex_lines.len() > max_lines {
                        content.push(Line::from(vec![
                            Span::styled(
                                format!("... ({} more lines, export to PCAP for full view)", hex_lines.len() - max_lines),
                                Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC)
                            ),
                        ]));
                    }
                }
            }
        }

        content.push(Line::from(""));
        content.push(Line::from(""));
        content.push(Line::from(vec![
            Span::styled("Navigation: ", Style::default().fg(Color::Yellow)),
            Span::styled("↑/↓ or j/k", Style::default().fg(Color::Green)),
            Span::raw(" - Browse packets  |  "),
            Span::styled("x", Style::default().fg(Color::Green)),
            Span::raw(" - Export to PCAP  |  "),
            Span::styled("ESC/q", Style::default().fg(Color::Green)),
            Span::raw(" - Close"),
        ]));

        // Clear the background area
        let clear_block = Block::default()
            .style(Style::default().bg(Color::Black));
        f.render_widget(clear_block, popup_area);

        // Draw the popup
        let paragraph = Paragraph::new(content)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Double)
                    .border_style(Style::default().fg(Color::Cyan))
                    .title(" Packet Inspector ")
                    .style(Style::default().bg(Color::Black)),
            )
            .wrap(Wrap { trim: false });

        f.render_widget(paragraph, popup_area);
    }
}
