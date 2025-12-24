use crate::core::{ConnectionKey, ProcessInfo};
use crate::process::lsof_parser::run_lsof;
use dashmap::DashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::time;
use tracing::{debug, error, info};

#[derive(Clone)]
pub struct ProcessMapper {
    connection_map: Arc<DashMap<ConnectionKey, ProcessInfo>>,
    update_interval: Duration,
}

impl ProcessMapper {
    pub fn new(update_interval: Duration) -> Self {
        Self {
            connection_map: Arc::new(DashMap::new()),
            update_interval,
        }
    }

    pub fn lookup(&self, key: &ConnectionKey) -> Option<ProcessInfo> {
        // Try exact match first
        if let Some(entry) = self.connection_map.get(key) {
            return Some(entry.value().clone());
        }

        // Try reverse match (for inbound connections)
        let reversed = key.reverse();
        if let Some(entry) = self.connection_map.get(&reversed) {
            return Some(entry.value().clone());
        }

        None
    }

    pub async fn start_background_updates(self) {
        info!(
            "Starting process mapper with {}ms update interval",
            self.update_interval.as_millis()
        );

        let mut interval = time::interval(self.update_interval);

        loop {
            interval.tick().await;

            match run_lsof() {
                Ok(entries) => {
                    debug!("Updating process map with {} entries", entries.len());

                    // Update the map with new entries
                    for entry in entries {
                        let process_info = entry.to_process_info();
                        self.connection_map
                            .insert(entry.connection_key.clone(), process_info);
                    }

                    // Clean up stale entries (not seen in the last 2 intervals)
                    let stale_threshold = self.update_interval * 2;
                    self.connection_map.retain(|_key, process_info| {
                        process_info.last_seen.elapsed() < stale_threshold
                    });

                    debug!("Process map now contains {} entries", self.connection_map.len());
                }
                Err(e) => {
                    error!("Failed to run lsof: {}", e);
                }
            }
        }
    }

    pub fn get_all_connections(&self) -> Vec<(ConnectionKey, ProcessInfo)> {
        self.connection_map
            .iter()
            .map(|entry| (entry.key().clone(), entry.value().clone()))
            .collect()
    }

    pub fn connection_count(&self) -> usize {
        self.connection_map.len()
    }
}
