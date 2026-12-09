//! Registry Configuration

use std::path::PathBuf;
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Registry configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RegistryConfig {
    pub log: LogConfig,
    pub storage: StorageConfig,
    pub http: HttpConfig,
    pub notifications: NotificationsConfig,
    pub health: HealthConfig,
    pub redis: RedisConfig,
    pub proxy: ProxyConfig,
    pub compatibility: CompatibilityConfig,
    pub validation: ValidationConfig,
    pub middleware: MiddlewareConfig,
    pub auth: AuthConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LogConfig {
    pub level: String,
    pub formatter: String,
    pub fields: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StorageConfig {
    pub filesystem: FilesystemConfig,
    pub delete: DeleteConfig,
    pub maintenance: MaintenanceConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FilesystemConfig {
    pub rootdirectory: String,
    pub maxthreads: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DeleteConfig {
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MaintenanceConfig {
    pub uploadpurging: UploadPurgingConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UploadPurgingConfig {
    pub enabled: bool,
    pub age: String,
    pub interval: String,
    pub dryrun: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HttpConfig {
    pub addr: String,
    pub prefix: String,
    pub host: String,
    pub headers: std::collections::HashMap<String, Vec<String>>,
    pub tls: TlsConfig,
    pub debug: DebugConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TlsConfig {
    pub certificate: String,
    pub key: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DebugConfig {
    pub addr: String,
    pub prometheus: PrometheusConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PrometheusConfig {
    pub enabled: bool,
    pub path: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NotificationsConfig {
    pub endpoints: Vec<NotificationEndpoint>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NotificationEndpoint {
    pub name: String,
    pub url: String,
    pub headers: std::collections::HashMap<String, Vec<String>>,
    pub timeout: String,
    pub threshold: u32,
    pub backoff: String,
    pub disabled: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HealthConfig {
    pub storagedriver: HealthCheckConfig,
    pub file: Vec<FileHealthCheckConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HealthCheckConfig {
    pub enabled: bool,
    pub interval: String,
    pub threshold: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FileHealthCheckConfig {
    pub file: String,
    pub interval: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RedisConfig {
    pub addr: String,
    pub password: String,
    pub db: u32,
    pub dialtimeout: String,
    pub readtimeout: String,
    pub writetimeout: String,
    pub pool: PoolConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PoolConfig {
    pub maxidle: u32,
    pub maxactive: u32,
    pub idletimeout: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ProxyConfig {
    pub remoteurl: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CompatibilityConfig {
    pub schema1: Schema1Config,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Schema1Config {
    pub signingkeyfile: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ValidationConfig {
    pub manifests: ManifestsConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ManifestsConfig {
    pub urls: UrlsConfig,
    pub tags: TagsConfig,
    pub size: SizeConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UrlsConfig {
    pub allow: Vec<String>,
    pub deny: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TagsConfig {
    pub max: u32,
    pub max_length: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SizeConfig {
    pub max: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MiddlewareConfig {
    pub registry: Vec<MiddlewareEntry>,
    pub repository: Vec<MiddlewareEntry>,
    pub storage: Vec<MiddlewareEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MiddlewareEntry {
    pub name: String,
    pub options: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AuthConfig {
    pub token: TokenConfig,
    pub htpasswd: HtpasswdConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TokenConfig {
    pub realm: String,
    pub service: String,
    pub issuer: String,
    pub rootcertbundle: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HtpasswdConfig {
    pub realm: String,
    pub path: String,
}

impl Default for RegistryConfig {
    fn default() -> Self {
        let mut log_fields = std::collections::HashMap::new();
        log_fields.insert("service".to_string(), "registry".to_string());
        log_fields.insert("environment".to_string(), "production".to_string());

        let mut http_headers = std::collections::HashMap::new();
        http_headers.insert("X-Content-Type-Options".to_string(), vec!["nosniff".to_string()]);
        http_headers.insert("Access-Control-Allow-Origin".to_string(), vec!["*".to_string()]);
        http_headers.insert("Access-Control-Allow-Methods".to_string(), vec!["HEAD, GET, OPTIONS, DELETE".to_string()]);
        http_headers.insert("Access-Control-Allow-Headers".to_string(), vec!["Authorization, Accept, Cache-Control".to_string()]);
        http_headers.insert("Access-Control-Max-Age".to_string(), vec!["1728000".to_string()]);
        http_headers.insert("Access-Control-Allow-Credentials".to_string(), vec!["true".to_string()]);

        Self {
            log: LogConfig {
                level: "info".to_string(),
                formatter: "json".to_string(),
                fields: log_fields,
            },
            storage: StorageConfig {
                filesystem: FilesystemConfig {
                    rootdirectory: "/var/lib/registry".to_string(),
                    maxthreads: 100,
                },
                delete: DeleteConfig {
                    enabled: true,
                },
                maintenance: MaintenanceConfig {
                    uploadpurging: UploadPurgingConfig {
                        enabled: true,
                        age: "168h".to_string(),
                        interval: "24h".to_string(),
                        dryrun: false,
                    },
                },
            },
            http: HttpConfig {
                addr: ":5000".to_string(),
                prefix: "/".to_string(),
                host: "https://registry.rustos.local".to_string(),
                headers: http_headers,
                tls: TlsConfig {
                    certificate: "/etc/registry/certs/registry.crt".to_string(),
                    key: "/etc/registry/certs/registry.key".to_string(),
                },
                debug: DebugConfig {
                    addr: ":5001".to_string(),
                    prometheus: PrometheusConfig {
                        enabled: true,
                        path: "/metrics".to_string(),
                    },
                },
            },
            notifications: NotificationsConfig {
                endpoints: vec![
                    NotificationEndpoint {
                        name: "webhook".to_string(),
                        url: "http://webhook.rustos.local/registry-events".to_string(),
                        headers: {
                            let mut h = std::collections::HashMap::new();
                            h.insert("Authorization".to_string(), vec!["Bearer {{WEBHOOK_TOKEN}}".to_string()]);
                            h
                        },
                        timeout: "500ms".to_string(),
                        threshold: 5,
                        backoff: "1s".to_string(),
                        disabled: false,
                    }
                ],
            },
            health: HealthConfig {
                storagedriver: HealthCheckConfig {
                    enabled: true,
                    interval: "10s".to_string(),
                    threshold: 3,
                },
                file: vec![
                    FileHealthCheckConfig {
                        file: "/var/lib/registry/health".to_string(),
                        interval: "10s".to_string(),
                    }
                ],
            },
            redis: RedisConfig {
                addr: "redis:6379".to_string(),
                password: "".to_string(),
                db: 0,
                dialtimeout: "10ms".to_string(),
                readtimeout: "10ms".to_string(),
                writetimeout: "10ms".to_string(),
                pool: PoolConfig {
                    maxidle: 16,
                    maxactive: 64,
                    idletimeout: "300s".to_string(),
                },
            },
            proxy: ProxyConfig {
                remoteurl: "https://registry-1.docker.io".to_string(),
                username: "".to_string(),
                password: "".to_string(),
            },
            compatibility: CompatibilityConfig {
                schema1: Schema1Config {
                    signingkeyfile: "/etc/registry/keys/schema1.key".to_string(),
                },
            },
            validation: ValidationConfig {
                manifests: ManifestsConfig {
                    urls: UrlsConfig {
                        allow: vec!["^https?://".to_string()],
                        deny: vec!["^file://".to_string()],
                    },
                    tags: TagsConfig {
                        max: 100,
                        max_length: 128,
                    },
                    size: SizeConfig {
                        max: 4294967296,
                    },
                },
            },
            middleware: MiddlewareConfig {
                registry: vec![MiddlewareEntry {
                    name: "prometheus".to_string(),
                    options: {
                        let mut m = std::collections::HashMap::new();
                        m.insert("registry_path".to_string(), "/metrics".to_string());
                        m
                    },
                }],
                repository: vec![MiddlewareEntry {
                    name: "prometheus".to_string(),
                    options: {
                        let mut m = std::collections::HashMap::new();
                        m.insert("registry_path".to_string(), "/metrics".to_string());
                        m
                    },
                }],
                storage: vec![MiddlewareEntry {
                    name: "prometheus".to_string(),
                    options: {
                        let mut m = std::collections::HashMap::new();
                        m.insert("registry_path".to_string(), "/metrics".to_string());
                        m
                    },
                }],
            },
            auth: AuthConfig {
                token: TokenConfig {
                    realm: "https://auth.rustos.local/token".to_string(),
                    service: "registry.rustos.local".to_string(),
                    issuer: "registry.rustos.local".to_string(),
                    rootcertbundle: "/etc/registry/certs/ca.crt".to_string(),
                },
                htpasswd: HtpasswdConfig {
                    realm: "Registry Realm".to_string(),
                    path: "/etc/registry/htpasswd".to_string(),
                },
            },
        }
    }
}

/// Load registry configuration from file
pub fn load_config(path: &PathBuf) -> Result<RegistryConfig> {
    let content = std::fs::read_to_string(path)?;
    let config: RegistryConfig = serde_yaml::from_str(&content)?;
    Ok(config)
}

/// Save registry configuration to file
pub fn save_config(config: &RegistryConfig, path: &PathBuf) -> Result<()> {
    let content = serde_yaml::to_string(config)?;
    std::fs::write(path, content)?;
    Ok(())
}

/// Generate default registry configuration
pub fn generate_default_config() -> String {
    let config = RegistryConfig::default();
    serde_yaml::to_string(&config).unwrap()
}