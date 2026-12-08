//! DNS cache implementation

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime};
use serde::{Deserialize, Serialize};
use hickory_proto::rr::{Name, Record, RecordType};
use crate::{Error, Result};

/// DNS cache entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    pub name: Name,
    pub record_type: RecordType,
    pub records: Vec<Record>,
    pub expires_at: Instant,
    pub server: Option<std::net::SocketAddr>,
    pub dnssec_secure: bool,
    pub created_at: SystemTime,
}

impl CacheEntry {
    pub fn new(
        name: Name,
        record_type: RecordType,
        records: Vec<Record>,
        ttl: u64,
        server: Option<std::net::SocketAddr>,
        dnssec_secure: bool,
    ) -> Self {
        Self {
            name,
            record_type,
            records,
            expires_at: Instant::now() + Duration::from_secs(ttl),
            server,
            dnssec_secure,
            created_at: SystemTime::now(),
        }
    }

    pub fn is_expired(&self) -> bool {
        Instant::now() >= self.expires_at
    }

    pub fn ttl_remaining(&self) -> Duration {
        self.expires_at.saturating_duration_since(Instant::now())
    }
}

/// DNS cache
pub struct DnsCache {
    entries: Arc<RwLock<HashMap<CacheKey, CacheEntry>>>,
    negative_entries: Arc<RwLock<HashMap<CacheKey, NegativeCacheEntry>>>,
    max_entries: usize,
    max_negative_entries: usize,
    ttl_min: Duration,
    ttl_max: Duration,
    negative_ttl_min: Duration,
    negative_ttl_max: Duration,
    persistent: bool,
    persist_file: Option<PathBuf>,
    stats: Arc<RwLock<CacheStats>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CacheKey {
    pub name: Name,
    pub record_type: RecordType,
}

impl CacheKey {
    pub fn new(name: Name, record_type: RecordType) -> Self {
        Self { name, record_type }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegativeCacheEntry {
    pub key: CacheKey,
    pub expires_at: Instant,
    pub soa_ttl: u32,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub entries: usize,
    pub negative_entries: usize,
    pub memory_bytes: usize,
}

impl DnsCache {
    pub fn new(
        max_entries: usize,
        max_negative_entries: usize,
        ttl_min: Duration,
        ttl_max: Duration,
        negative_ttl_min: Duration,
        negative_ttl_max: Duration,
        persistent: bool,
        persist_file: Option<PathBuf>,
    ) -> Self {
        Self {
            entries: Arc::new(RwLock::new(HashMap::new())),
            negative_entries: Arc::new(RwLock::new(HashMap::new())),
            max_entries,
            max_negative_entries,
            ttl_min,
            ttl_max,
            negative_ttl_min,
            negative_ttl_max,
            persistent,
            persist_file,
            stats: Arc::new(RwLock::new(CacheStats::default())),
        }
    }

    /// Get a cache entry
    pub fn get(&self, name: &Name, record_type: RecordType) -> Option<CacheEntry> {
        let key = CacheKey::new(name.clone(), record_type);
        let entries = self.entries.read().unwrap();
        entries.get(&key).cloned()
    }

    /// Put a cache entry
    pub async fn put(
        &self,
        name: Name,
        record_type: RecordType,
        records: Vec<Record>,
        ttl: u64,
        server: Option<std::net::SocketAddr>,
        dnssec_secure: bool,
    ) -> Result<()> {
        // Clamp TTL
        let ttl = ttl.clamp(self.ttl_min.as_secs(), self.ttl_max.as_secs());

        let entry = CacheEntry::new(name.clone(), record_type, records, ttl, server, dnssec_secure);
        let key = CacheKey::new(name, record_type);

        let mut entries = self.entries.write().unwrap();

        // Evict if necessary
        if entries.len() >= self.max_entries {
            self.evict_expired(&mut entries);
            if entries.len() >= self.max_entries {
                // Evict oldest entry
                if let Some(oldest_key) = entries.iter()
                    .min_by_key(|(_, e)| e.expires_at)
                    .map(|(k, _)| k.clone()) {
                    entries.remove(&oldest_key);
                    self.stats.write().unwrap().evictions += 1;
                }
            }
        }

        entries.insert(key, entry);
        self.update_stats();
        Ok(())
    }

    /// Put negative cache entry
    pub fn put_negative(&self, name: Name, record_type: RecordType, soa_ttl: u32) -> Result<()> {
        let ttl = soa_ttl.clamp(self.negative_ttl_min.as_secs() as u32, self.negative_ttl_max.as_secs() as u32);
        
        let entry = NegativeCacheEntry {
            key: CacheKey::new(name, record_type),
            expires_at: Instant::now() + Duration::from_secs(ttl as u64),
            soa_ttl: ttl,
        };

        let mut neg_entries = self.negative_entries.write().unwrap();

        if neg_entries.len() >= self.max_negative_entries {
            if let Some(oldest) = neg_entries.iter()
                .min_by_key(|(_, e)| e.expires_at)
                .map(|(k, _)| k.clone()) {
                neg_entries.remove(&oldest);
            }
        }

        neg_entries.insert(entry.key.clone(), entry);
        Ok(())
    }

    /// Check negative cache
    pub fn get_negative(&self, name: &Name, record_type: RecordType) -> Option<NegativeCacheEntry> {
        let key = CacheKey::new(name.clone(), record_type);
        let entries = self.negative_entries.read().unwrap();
        entries.get(&key).cloned()
    }

    /// Remove a cache entry
    pub fn remove(&self, name: &Name, record_type: RecordType) -> Result<()> {
        let key = CacheKey::new(name.clone(), record_type);
        let mut entries = self.entries.write().unwrap();
        entries.remove(&key);
        self.update_stats();
        Ok(())
    }

    /// Clear all entries
    pub async fn clear(&self) -> Result<()> {
        let mut entries = self.entries.write().unwrap();
        let mut neg_entries = self.negative_entries.write().unwrap();
        entries.clear();
        neg_entries.clear();
        self.update_stats();
        Ok(())
    }

    /// Evict expired entries
    fn evict_expired(&self, entries: &mut HashMap<CacheKey, CacheEntry>) {
        let now = Instant::now();
        entries.retain(|_, e| e.expires_at > now);
    }

    /// Cleanup expired entries periodically
    pub fn cleanup(&self) {
        let mut entries = self.entries.write().unwrap();
        self.evict_expired(&mut entries);

        let mut neg_entries = self.negative_entries.write().unwrap();
        let now = Instant::now();
        neg_entries.retain(|_, e| e.expires_at > now);

        self.update_stats();
    }

    /// Update statistics
    fn update_stats(&self) {
        let entries = self.entries.read().unwrap();
        let neg_entries = self.negative_entries.read().unwrap();
        
        let mut stats = self.stats.write().unwrap();
        stats.entries = entries.len();
        stats.negative_entries = neg_entries.len();
        
        // Estimate memory usage
        let mut memory = 0;
        for entry in entries.values() {
            memory += std::mem::size_of_val(entry);
            for record in &entry.records {
                memory += std::mem::size_of_val(record);
            }
        }
        stats.memory_bytes = memory;
    }

    /// Get statistics
    pub fn stats(&self) -> CacheStats {
        self.stats.read().unwrap().clone()
    }

    /// Record cache hit
    pub fn record_hit(&self) {
        self.stats.write().unwrap().hits += 1;
    }

    /// Record cache miss
    pub fn record_miss(&self) {
        self.stats.write().unwrap().misses += 1;
    }

    /// Persist cache to disk
    pub async fn persist(&self) -> Result<()> {
        if !self.persistent {
            return Ok(());
        }

        let path = self.persist_file.as_ref().ok_or(Error::Cache("No persist file configured".into()))?;
        
        let entries = self.entries.read().unwrap();
        let neg_entries = self.negative_entries.read().unwrap();

        #[derive(Serialize)]
        struct PersistentCache {
            entries: Vec<CacheEntry>,
            negative_entries: Vec<NegativeCacheEntry>,
        }

        let cache = PersistentCache {
            entries: entries.values().cloned().collect(),
            negative_entries: neg_entries.values().cloned().collect(),
        };

        let data = bincode::serialize(&cache).map_err(|e| Error::Cache(e.to_string()))?;
        
        // Write atomically
        let tmp_path = path.with_extension("tmp");
        std::fs::write(&tmp_path, data)?;
        std::fs::rename(tmp_path, path)?;
        
        Ok(())
    }

    /// Load cache from disk
    pub async fn load(&self) -> Result<()> {
        if !self.persistent {
            return Ok(());
        }

        let path = self.persist_file.as_ref().ok_or(Error::Cache("No persist file configured".into()))?;
        
        if !path.exists() {
            return Ok(());
        }

        let data = std::fs::read(path)?;
        
        #[derive(Deserialize)]
        struct PersistentCache {
            entries: Vec<CacheEntry>,
            negative_entries: Vec<NegativeCacheEntry>,
        }

        let cache: PersistentCache = bincode::deserialize(&data).map_err(|e| Error::Cache(e.to_string()))?;

        let mut entries = self.entries.write().unwrap();
        let mut neg_entries = self.negative_entries.write().unwrap();

        for entry in cache.entries {
            if !entry.is_expired() {
                let key = CacheKey::new(entry.name.clone(), entry.record_type);
                entries.insert(key, entry);
            }
        }

        for entry in cache.negative_entries {
            if entry.expires_at > Instant::now() {
                neg_entries.insert(entry.key.clone(), entry);
            }
        }

        self.update_stats();
        Ok(())
    }
}