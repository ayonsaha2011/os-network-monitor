mod app;
mod ui;

use crate::core::{Filter, NetworkEvent};
use anyhow::{Context, Result};
use app::{App, AppMode};
use crossbeam_channel::Receiver;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    Terminal,
};
use std::io;
use std::time::Duration;
use tracing::info;

pub async fn run_tui(event_rx: Receiver<NetworkEvent>, filter: Filter) -> Result<()> {
    info!("Initializing TUI");

    // Setup terminal
    enable_raw_mode().context("Failed to enable raw mode")?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)
        .context("Failed to setup terminal")?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).context("Failed to create terminal")?;

    // Create app state
    let mut app = App::new(filter);

    // Run the app
    let res = run_app(&mut terminal, &mut app, event_rx).await;

    // Restore terminal
    disable_raw_mode().context("Failed to disable raw mode")?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )
    .context("Failed to restore terminal")?;
    terminal.show_cursor().context("Failed to show cursor")?;

    if let Err(err) = res {
        eprintln!("Error: {}", err);
    }

    info!("TUI exited");
    Ok(())
}

async fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    event_rx: Receiver<NetworkEvent>,
) -> Result<()> {
    loop {
        // Draw UI
        terminal.draw(|f| ui::draw_ui(f, app))?;

        // Handle keyboard events with timeout
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                // Handle Ctrl+C globally
                if key.code == KeyCode::Char('c') && key.modifiers.contains(event::KeyModifiers::CONTROL) {
                    app.quit();
                    continue;
                }

                match app.mode {
                    AppMode::Normal => {
                        match key.code {
                            KeyCode::Char('q') => {
                                app.quit();
                            }
                            KeyCode::Char('/') => {
                                app.enter_filter_mode();
                            }
                            KeyCode::Enter | KeyCode::Char('d') => {
                                app.enter_detail_view();
                            }
                            KeyCode::Char('h') | KeyCode::Char('?') => {
                                app.enter_help();
                            }
                            KeyCode::Char('i') => {
                                app.enter_packet_inspector();
                            }
                            KeyCode::Char('p') => {
                                app.toggle_pause();
                            }
                            KeyCode::Char('s') => {
                                app.cycle_sort();
                            }
                            KeyCode::Char('S') => {
                                app.toggle_sort_order();
                            }
                            KeyCode::Char('e') => {
                                // Export to CSV
                                let csv_data = app.export_to_csv();
                                if let Err(e) = std::fs::write("netmon_export.csv", csv_data) {
                                    tracing::error!("Failed to export CSV: {}", e);
                                }
                            }
                            KeyCode::Char('E') => {
                                // Export to JSON
                                let json_data = app.export_to_json();
                                if let Err(e) = std::fs::write("netmon_export.json", json_data) {
                                    tracing::error!("Failed to export JSON: {}", e);
                                }
                            }
                            KeyCode::Esc => {
                                app.clear_filter();
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                app.select_next();
                            }
                            KeyCode::Up | KeyCode::Char('k') => {
                                app.select_previous();
                            }
                            KeyCode::PageDown => {
                                for _ in 0..10 {
                                    app.select_next();
                                }
                            }
                            KeyCode::PageUp => {
                                for _ in 0..10 {
                                    app.select_previous();
                                }
                            }
                            KeyCode::Home => {
                                app.jump_to_top();
                            }
                            KeyCode::End => {
                                app.jump_to_bottom();
                            }
                            _ => {}
                        }
                    }
                    AppMode::FilterInput => {
                        match key.code {
                            KeyCode::Enter => {
                                app.exit_filter_mode();
                            }
                            KeyCode::Esc => {
                                app.clear_filter();
                                app.exit_filter_mode();
                            }
                            KeyCode::Tab => {
                                app.cycle_filter_field();
                            }
                            KeyCode::Backspace => {
                                app.delete_filter_char();
                            }
                            KeyCode::Char(c) => {
                                app.add_filter_char(c);
                            }
                            _ => {}
                        }
                    }
                    AppMode::DetailView => {
                        match key.code {
                            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => {
                                app.exit_detail_view();
                            }
                            _ => {}
                        }
                    }
                    AppMode::Help => {
                        match key.code {
                            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('h') | KeyCode::Char('?') => {
                                app.exit_help();
                            }
                            _ => {}
                        }
                    }
                    AppMode::PacketInspector => {
                        match key.code {
                            KeyCode::Esc | KeyCode::Char('q') => {
                                app.exit_packet_inspector();
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                app.select_next_packet();
                            }
                            KeyCode::Up | KeyCode::Char('k') => {
                                app.select_previous_packet();
                            }
                            KeyCode::Char('x') => {
                                // Export selected connection packets to PCAP
                                if let Err(e) = app.export_pcap("netmon_capture.pcap") {
                                    tracing::error!("Failed to export PCAP: {}", e);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        // Process network events (non-blocking)
        while let Ok(event) = event_rx.try_recv() {
            app.update_event(event);
        }

        if app.should_quit {
            break;
        }
    }

    Ok(())
}
