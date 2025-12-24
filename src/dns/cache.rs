use lru::LruCache;
use parking_lot::RwLock;
use std::net::IpAddr;
use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
struct CachedEntry {
    hostname: Option<String>,
    timestamp: Instant,
}

impl CachedEntry {
    fn new(hostname: Option<String>) -> Self {
        Self {
            hostname,
            timestamp: Instant::now(),
        }
    }

    fn is_expired(&self, ttl: Duration) -> bool {
        self.timestamp.elapsed() > ttl
    }
}

pub struct DnsCache {
    cache: RwLock<LruCache<IpAddr, CachedEntry>>,
    ttl: Duration,
}

impl DnsCache {
    pub fn new(capacity: usize, ttl: Duration) -> Self {
        Self {
            cache: RwLock::new(LruCache::new(NonZeroUsize::new(capacity).unwrap())),
            ttl,
        }
    }

    pub fn get(&self, ip: &IpAddr) -> Option<Option<String>> {
        let mut cache = self.cache.write();

        if let Some(entry) = cache.get(ip) {
            if !entry.is_expired(self.ttl) {
                return Some(entry.hostname.clone());
            } else {
                // Entry expired, remove it
                cache.pop(ip);
            }
        }

        None
    }

    pub fn insert(&self, ip: IpAddr, hostname: Option<String>) {
        let mut cache = self.cache.write();
        cache.put(ip, CachedEntry::new(hostname));
    }

    pub fn contains_key(&self, ip: &IpAddr) -> bool {
        let cache = self.cache.read();
        cache.contains(ip)
    }

    pub fn len(&self) -> usize {
        let cache = self.cache.read();
        cache.len()
    }

    pub fn clear(&self) {
        let mut cache = self.cache.write();
        cache.clear();
    }
}
