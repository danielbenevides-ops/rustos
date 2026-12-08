//! BuildKit cache - local, registry, S3, Redis backends

pub mod local;
pub mod registry;
pub mod s3;
pub mod redis;

use llb::Vertex;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use anyhow::Result;
use tracing::{debug, info};

/// Cache trait
#[async_trait::async_trait]
pub trait Cache: Send + Sync {
    async fn get(&self, vertex: &Vertex) -> Result<Option<ResultRef>>;
    async fn put(&self, vertex: &Vertex, result: &ResultRef) -> Result<()>;
    async fn has(&self, key: &str) -> Result<bool>;
    async fn delete(&self, key: &str) -> Result<()>;
}

/// Cache result reference
#[derive(Debug, Clone)]
pub struct ResultRef {
    pub id: String,
    pub digest: String,
    pub metadata: HashMap<String, String>,
}

/// Multi-backend cache
pub struct MultiCache {
    backends: Vec<Arc<dyn Cache>>,
}

impl MultiCache {
    pub fn new(backends: Vec<Arc<dyn Cache>>) -> Self {
        Self { backends }
    }
}

#[async_trait::async_trait]
impl Cache for MultiCache {
    async fn get(&self, vertex: &Vertex) -> Result<Option<ResultRef>> {
        for backend in &self.backends {
            if let Some(result) = backend.get(vertex).await? {
                return Ok(Some(result));
            }
        }
        Ok(None)
    }
    
    async fn put(&self, vertex: &Vertex, result: &ResultRef) -> Result<()> {
        for backend in &self.backends {
            backend.put(vertex, result).await?;
        }
        Ok(())
    }
    
    async fn has(&self, key: &str) -> Result<bool> {
        for backend in &self.backends {
            if backend.has(key).await? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    
    async fn delete(&self, key: &str) -> Result<()> {
        for backend in &self.backends {
            backend.delete(key).await?;
        }
        Ok(())
    }
}

/// In-memory cache for testing
pub struct MemoryCache {
    store: Arc<RwLock<HashMap<String, ResultRef>>>,
}

impl MemoryCache {
    pub fn new() -> Self {
        Self {
            store: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

impl Default for MemoryCache {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl Cache for MemoryCache {
    async fn get(&self, vertex: &Vertex) -> Result<Option<ResultRef>> {
        let key = vertex.id.clone();
        Ok(self.store.read().await.get(&key).cloned())
    }
    
    async fn put(&self, vertex: &Vertex, result: &ResultRef) -> Result<()> {
        let key = vertex.id.clone();
        self.store.write().await.insert(key, result.clone());
        Ok(())
    }
    
    async fn has(&self, key: &str) -> Result<bool> {
        Ok(self.store.read().await.contains_key(key))
    }
    
    async fn delete(&self, key: &str) -> Result<()> {
        self.store.write().await.remove(key);
        Ok(())
    }
}

/// Cache configuration
#[derive(Debug, Clone)]
pub struct CacheConfig {
    pub local_dir: Option<String>,
    pub registry: Option<RegistryConfig>,
    pub s3: Option<S3Config>,
    pub redis: Option<RedisConfig>,
}

#[derive(Debug, Clone)]
pub struct RegistryConfig {
    pub ref_: String,
    pub username: Option<String>,
    pub password: Option<String>,
}

#[derive(Debug, Clone)]
pub struct S3Config {
    pub bucket: String,
    pub region: String,
    pub prefix: Option<String>,
    pub endpoint: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RedisConfig {
    pub url: String,
    pub prefix: Option<String>,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            local_dir: Some("/tmp/buildkit-cache".to_string()),
            registry: None,
            s3: None,
            redis: None,
        }
    }
}

/// Create cache from config
pub async fn create_cache(config: &CacheConfig) -> Result<Arc<dyn Cache>> {
    let mut backends: Vec<Arc<dyn Cache>> = Vec::new();
    
    if let Some(dir) = &config.local_dir {
        backends.push(Arc::new(local::LocalCache::new(dir).await?));
    }
    
    if let Some(reg) = &config.registry {
        backends.push(Arc::new(registry::RegistryCache::new(reg).await?));
    }
    
    if let Some(s3) = &config.s3 {
        backends.push(Arc::new(s3::S3Cache::new(s3).await?));
    }
    
    if let Some(redis) = &config.redis {
        backends.push(Arc::new(redis::RedisCache::new(redis).await?));
    }
    
    if backends.is_empty() {
        backends.push(Arc::new(MemoryCache::new()));
    }
    
    Ok(Arc::new(MultiCache::new(backends)))
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_memory_cache() {
        let cache = MemoryCache::new();
        let vertex = Vertex {
            id: "test".to_string(),
            ..Default::default()
        };
        
        let result = ResultRef {
            id: "test".to_string(),
            digest: "sha256:abc".to_string(),
            metadata: HashMap::new(),
        };
        
        cache.put(&vertex, &result).await.unwrap();
        let got = cache.get(&vertex).await.unwrap();
        assert!(got.is_some());
        assert_eq!(got.unwrap().digest, "sha256:abc");
    }
}