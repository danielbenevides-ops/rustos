use crate::config::{ServerConfig, RepositoryConfig, GpgConfig, MirrorConfig, CdnConfig, AuthConfig, RateLimitConfig, DatabaseConfig, RedisConfig, LoggingConfig, HealthConfig, StatsConfig};
use config::{Config, ConfigError, Environment, File};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub repository: RepositoryConfig,
    pub gpg: GpgConfig,
    pub mirror: MirrorConfig,
    pub cdn: CdnConfig,
    pub auth: AuthConfig,
    pub rate_limit: RateLimitConfig,
    pub database: DatabaseConfig,
    pub redis: RedisConfig,
    pub logging: LoggingConfig,
    pub health: HealthConfig,
    pub stats: StatsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub workers: usize,
    pub max_body_size: usize,
    pub request_timeout: u64,
    pub keep_alive: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryConfig {
    pub root_path: PathBuf,
    pub index_path: PathBuf,
    pub compression: String,
    pub compression_level: i32,
    pub sign_repodata: bool,
    pub gpg_key_id: String,
    pub architectures: Vec<String>,
    pub components: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpgConfig {
    pub keyring_path: PathBuf,
    pub auto_import: bool,
    pub verify_signatures: bool,
    pub signing_key: String,
    pub signing_passphrase: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorConfig {
    pub enabled: bool,
    pub sync_interval: u64,
    pub mirrors: Vec<MirrorEntry>,
    pub bandwidth_limit: u64,
    pub retry_attempts: u32,
    pub retry_delay: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorEntry {
    pub name: String,
    pub url: String,
    pub priority: u32,
    pub protocol: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CdnConfig {
    pub enabled: bool,
    pub provider: String,
    pub zone_id: String,
    pub api_token: String,
    pub purge_on_update: bool,
    pub cache_ttl: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    pub enabled: bool,
    pub auth_type: String,
    pub token_header: String,
    pub tokens: Vec<String>,
    pub oauth_issuer: String,
    pub oauth_audience: String,
    pub jwt_secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    pub enabled: bool,
    pub requests_per_minute: u32,
    pub burst: u32,
    pub whitelist_ips: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    pub url: String,
    pub max_connections: u32,
    pub connection_timeout: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedisConfig {
    pub enabled: bool,
    pub url: String,
    pub max_connections: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub level: String,
    pub format: String,
    pub output: String,
    pub file_path: PathBuf,
    pub rotation: String,
    pub max_files: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthConfig {
    pub enabled: bool,
    pub path: String,
    pub check_interval: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsConfig {
    pub enabled: bool,
    pub track_downloads: bool,
    pub track_searches: bool,
    pub retention_days: u32,
    pub aggregation_interval: u64,
}

impl AppConfig {
    pub fn load() -> Result<Self, ConfigError> {
        let config = Config::builder()
            .add_source(File::with_name("config").required(false))
            .add_source(Environment::with_prefix("REPO_SERVER").separator("__"))
            .build()?;

        config.try_deserialize()
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 8080,
            workers: 4,
            max_body_size: 1073741824,
            request_timeout: 300,
            keep_alive: 60,
        }
    }
}

impl Default for RepositoryConfig {
    fn default() -> Self {
        Self {
            root_path: PathBuf::from("H:/rustos/repo-server/packages"),
            index_path: PathBuf::from("H:/rustos/repo-server/repodata"),
            compression: "zstd".to_string(),
            compression_level: 3,
            sign_repodata: true,
            gpg_key_id: "".to_string(),
            architectures: vec!["x86_64".to_string(), "aarch64".to_string(), "riscv64".to_string(), "i686".to_string()],
            components: vec!["base".to_string(), "extra".to_string(), "community".to_string(), "multilib".to_string()],
        }
    }
}

impl Default for GpgConfig {
    fn default() -> Self {
        Self {
            keyring_path: PathBuf::from("H:/rustos/repo-server/gpg"),
            auto_import: true,
            verify_signatures: true,
            signing_key: "".to_string(),
            signing_passphrase: "".to_string(),
        }
    }
}

impl Default for MirrorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            sync_interval: 3600,
            mirrors: vec![
                MirrorEntry {
                    name: "primary".to_string(),
                    url: "https://mirror.rustos.org".to_string(),
                    priority: 1,
                    protocol: "https".to_string(),
                },
                MirrorEntry {
                    name: "backup".to_string(),
                    url: "rsync://mirror2.rustos.org".to_string(),
                    priority: 2,
                    protocol: "rsync".to_string(),
                }
            ],
            bandwidth_limit: 104857600,
            retry_attempts: 3,
            retry_delay: 30,
        }
    }
}

impl Default for CdnConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: "cloudflare".to_string(),
            zone_id: "".to_string(),
            api_token: "".to_string(),
            purge_on_update: true,
            cache_ttl: 86400,
        }
    }
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            auth_type: "token".to_string(),
            token_header: "X-API-Token".to_string(),
            tokens: vec![],
            oauth_issuer: "".to_string(),
            oauth_audience: "".to_string(),
            jwt_secret: "".to_string(),
        }
    }
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            requests_per_minute: 100,
            burst: 20,
            whitelist_ips: vec!["127.0.0.1".to_string(), "::1".to_string()],
        }
    }
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            url: "sqlite:H:/rustos/repo-server/repo.db".to_string(),
            max_connections: 10,
            connection_timeout: 30,
        }
    }
}

impl Default for RedisConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            url: "redis://127.0.0.1:6379".to_string(),
            max_connections: 50,
        }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "info".to_string(),
            format: "json".to_string(),
            output: "stdout".to_string(),
            file_path: PathBuf::from("H:/rustos/repo-server/logs/repo-server.log"),
            rotation: "daily".to_string(),
            max_files: 30,
        }
    }
}

impl Default for HealthConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            path: "/health".to_string(),
            check_interval: 30,
        }
    }
}

impl Default for StatsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            track_downloads: true,
            track_searches: true,
            retention_days: 90,
            aggregation_interval: 3600,
        }
    }
}