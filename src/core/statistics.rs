use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
struct Sample {
    timestamp: Instant,
    bytes: u64,
}

#[derive(Debug, Clone)]
pub struct RateCalculator {
    send_samples: VecDeque<Sample>,
    recv_samples: VecDeque<Sample>,
    window_duration: Duration,
}

impl RateCalculator {
    pub fn new(window_duration: Duration) -> Self {
        Self {
            send_samples: VecDeque::new(),
            recv_samples: VecDeque::new(),
            window_duration,
        }
    }

    pub fn add_sent_sample(&mut self, bytes: u64) {
        let now = Instant::now();
        self.send_samples.push_back(Sample {
            timestamp: now,
            bytes,
        });
        Self::cleanup_old_samples_static(now, &mut self.send_samples, self.window_duration);
    }

    pub fn add_received_sample(&mut self, bytes: u64) {
        let now = Instant::now();
        self.recv_samples.push_back(Sample {
            timestamp: now,
            bytes,
        });
        Self::cleanup_old_samples_static(now, &mut self.recv_samples, self.window_duration);
    }

    fn cleanup_old_samples_static(now: Instant, samples: &mut VecDeque<Sample>, window_duration: Duration) {
        let cutoff = now - window_duration;
        while let Some(sample) = samples.front() {
            if sample.timestamp < cutoff {
                samples.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn send_rate(&self) -> f64 {
        self.calculate_rate(&self.send_samples)
    }

    pub fn recv_rate(&self) -> f64 {
        self.calculate_rate(&self.recv_samples)
    }

    fn calculate_rate(&self, samples: &VecDeque<Sample>) -> f64 {
        if samples.len() < 2 {
            return 0.0;
        }

        let total_bytes: u64 = samples.iter().map(|s| s.bytes).sum();
        let first = samples.front().unwrap();
        let last = samples.back().unwrap();
        let duration = last.timestamp.duration_since(first.timestamp);

        if duration.as_secs_f64() < 0.001 {
            return 0.0;
        }

        total_bytes as f64 / duration.as_secs_f64()
    }

    pub fn total_sent(&self) -> u64 {
        self.send_samples.iter().map(|s| s.bytes).sum()
    }

    pub fn total_received(&self) -> u64 {
        self.recv_samples.iter().map(|s| s.bytes).sum()
    }
}

#[derive(Debug, Clone)]
pub struct BandwidthSnapshot {
    pub timestamp: Instant,
    pub upload_rate: f64,
    pub download_rate: f64,
}

impl BandwidthSnapshot {
    pub fn new(upload_rate: f64, download_rate: f64) -> Self {
        Self {
            timestamp: Instant::now(),
            upload_rate,
            download_rate,
        }
    }
}

#[derive(Debug)]
pub struct BandwidthHistory {
    snapshots: VecDeque<BandwidthSnapshot>,
    max_duration: Duration,
}

impl BandwidthHistory {
    pub fn new(max_duration: Duration) -> Self {
        Self {
            snapshots: VecDeque::new(),
            max_duration,
        }
    }

    pub fn add_snapshot(&mut self, snapshot: BandwidthSnapshot) {
        let now = Instant::now();
        self.snapshots.push_back(snapshot);

        // Remove old snapshots
        let cutoff = now - self.max_duration;
        while let Some(first) = self.snapshots.front() {
            if first.timestamp < cutoff {
                self.snapshots.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn snapshots(&self) -> &VecDeque<BandwidthSnapshot> {
        &self.snapshots
    }

    pub fn latest(&self) -> Option<&BandwidthSnapshot> {
        self.snapshots.back()
    }

    pub fn max_upload_rate(&self) -> f64 {
        self.snapshots
            .iter()
            .map(|s| s.upload_rate)
            .fold(0.0, f64::max)
    }

    pub fn max_download_rate(&self) -> f64 {
        self.snapshots
            .iter()
            .map(|s| s.download_rate)
            .fold(0.0, f64::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_rate_calculator() {
        let mut calc = RateCalculator::new(Duration::from_secs(5));

        calc.add_sent_sample(1024);
        thread::sleep(Duration::from_millis(100));
        calc.add_sent_sample(1024);

        let rate = calc.send_rate();
        assert!(rate > 0.0);
        assert!(rate < 20_000.0); // Should be around 10KB/s
    }

    #[test]
    fn test_bandwidth_history() {
        let mut history = BandwidthHistory::new(Duration::from_secs(60));

        history.add_snapshot(BandwidthSnapshot::new(1000.0, 2000.0));
        history.add_snapshot(BandwidthSnapshot::new(1500.0, 2500.0));

        assert_eq!(history.snapshots().len(), 2);
        assert_eq!(history.max_upload_rate(), 1500.0);
        assert_eq!(history.max_download_rate(), 2500.0);
    }
}
