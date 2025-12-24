use crate::dns::cache::DnsCache;
use hickory_resolver::config::{ResolverConfig, ResolverOpts};
use hickory_resolver::TokioAsyncResolver;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, warn};

#[derive(Clone)]
pub struct DnsResolver {
    resolver: Arc<TokioAsyncResolver>,
    cache: Arc<DnsCache>,
    timeout: Duration,
}

impl DnsResolver {
    pub async fn new(cache_size: usize, cache_ttl: Duration, timeout: Duration) -> anyhow::Result<Self> {
        let resolver = TokioAsyncResolver::tokio(
            ResolverConfig::default(),
            ResolverOpts::default(),
        );

        Ok(Self {
            resolver: Arc::new(resolver),
            cache: Arc::new(DnsCache::new(cache_size, cache_ttl)),
            timeout,
        })
    }

    pub async fn lookup(&self, ip: IpAddr) -> Option<String> {
        // Check cache first
        if let Some(cached) = self.cache.get(&ip) {
            return cached;
        }

        // Perform reverse DNS lookup with timeout
        let resolver = self.resolver.clone();
        let timeout = self.timeout;

        let hostname = match tokio::time::timeout(timeout, async move {
            resolver.reverse_lookup(ip).await
        })
        .await
        {
            Ok(Ok(response)) => {
                // Get the first hostname from the response
                response.iter().next().map(|name| {
                    let name_str = name.to_string();
                    // Remove trailing dot
                    if name_str.ends_with('.') {
                        name_str[..name_str.len() - 1].to_string()
                    } else {
                        name_str
                    }
                })
            }
            Ok(Err(e)) => {
                debug!("DNS lookup failed for {}: {}", ip, e);
                None
            }
            Err(_) => {
                debug!("DNS lookup timed out for {}", ip);
                None
            }
        };

        // Cache the result (even if None)
        self.cache.insert(ip, hostname.clone());

        hostname
    }

    pub fn get_cached(&self, ip: &IpAddr) -> Option<Option<String>> {
        self.cache.get(ip)
    }

    pub fn cache_size(&self) -> usize {
        self.cache.len()
    }

    pub fn clear_cache(&self) {
        self.cache.clear();
    }
}
