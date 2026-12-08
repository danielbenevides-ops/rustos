//! Configuration types for DNS resolver

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use ipnet::IpNet;

/// Main DNS configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsConfig {
    pub resolver: ResolverConfig,
    pub cache: CacheConfig,
    pub doh: DoHConfig,
    pub dot: DoTConfig,
    pub mdns: MdnsConfig,
    pub llmnr: LlmnrConfig,
    pub global: GlobalConfig,
}

impl Default for DnsConfig {
    fn default() -> Self {
        Self {
            resolver: ResolverConfig::default(),
            cache: CacheConfig::default(),
            doh: DoHConfig::default(),
            dot: DoTConfig::default(),
            mdns: MdnsConfig::default(),
            llmnr: LlmnrConfig::default(),
            global: GlobalConfig::default(),
        }
    }
}

/// Global configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalConfig {
    pub enable_resolver: bool,
    pub enable_cache: bool,
    pub enable_doh: bool,
    pub enable_dot: bool,
    pub enable_mdns: bool,
    pub enable_llmnr: bool,
    pub fallback_dns: Vec<IpAddr>,
    pub fallback_domains: Vec<String>,
    pub dnssec_mode: DnsSecMode,
    pub dnssec_allow_downgrade: bool,
    pub config_dir: PathBuf,
    pub run_dir: PathBuf,
    pub log_level: String,
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self {
            enable_resolver: true,
            enable_cache: true,
            enable_doh: true,
            enable_dot: true,
            enable_mdns: true,
            enable_llmnr: true,
            fallback_dns: vec![
                IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
                IpAddr::V4(Ipv4Addr::new(9, 9, 9, 9)),
                IpAddr::V6(Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x4700)),
            ],
            fallback_domains: vec![".".to_string()],
            dnssec_mode: DnsSecMode::AllowDowngrade,
            dnssec_allow_downgrade: true,
            config_dir: PathBuf::from("/etc/rustos/dns"),
            run_dir: PathBuf::from("/run/rustos/dns"),
            log_level: "info".to_string(),
        }
    }
}

/// Resolver configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolverConfig {
    pub servers: Vec<ServerConfig>,
    pub search_domains: Vec<String>,
    pub options: Vec<String>,
    pub timeout: Duration,
    pub attempts: u32,
    pub rotate: bool,
    pub use_tcp: bool,
    pub edns0: bool,
    pub trust_ad: bool,
}

impl Default for ResolverConfig {
    fn default() -> Self {
        Self {
            servers: Vec::new(),
            search_domains: Vec::new(),
            options: Vec::new(),
            timeout: Duration::from_secs(5),
            attempts: 2,
            rotate: true,
            use_tcp: false,
            edns0: true,
            trust_ad: true,
        }
    }
}

/// DNS server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub address: SocketAddr,
    pub protocol: ServerProtocol,
    pub tls_name: Option<String>,
    pub doh_path: Option<String>,
    pub bootstrap_dns: bool,
    pub weight: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerProtocol {
    Udp,
    Tcp,
    Tls,
    Https,
    Local,
}

/// Cache configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    pub enabled: bool,
    pub max_entries: usize,
    pub max_negative_entries: usize,
    pub ttl_min: Duration,
    pub ttl_max: Duration,
    pub negative_ttl_min: Duration,
    pub negative_ttl_max: Duration,
    pub prefetch: bool,
    pub prefetch_threshold: f32,
    pub serve_expired: bool,
    pub serve_expired_ttl: Duration,
    pub persistent: bool,
    pub persist_file: Option<PathBuf>,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_entries: 10000,
            max_negative_entries: 1000,
            ttl_min: Duration::from_secs(60),
            ttl_max: Duration::from_secs(86400),
            negative_ttl_min: Duration::from_secs(60),
            negative_ttl_max: Duration::from_secs(3600),
            prefetch: true,
            prefetch_threshold: 0.8,
            serve_expired: true,
            serve_expired_ttl: Duration::from_secs(86400),
            persistent: true,
            persist_file: Some(PathBuf::from("/var/lib/rustos/dns/cache.bin")),
        }
    }
}

/// DoH configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoHConfig {
    pub enabled: bool,
    pub servers: Vec<DoHServerConfig>,
    pub default_server: Option<String>,
    pub bootstrap_dns: Vec<IpAddr>,
    pub tls_config: Option<TlsConfig>,
}

impl Default for DoHConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            servers: vec![
                DoHServerConfig {
                    name: "cloudflare".to_string(),
                    url: "https://cloudflare-dns.com/dns-query".to_string(),
                    method: DoHMethod::Post,
                    tls_name: Some("cloudflare-dns.com".to_string()),
                    ip_addresses: vec![
                        IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
                        IpAddr::V4(Ipv4Addr::new(1, 0, 0, 1)),
                    ],
                    bootstrap: true,
                },
                DoHServerConfig {
                    name: "google".to_string(),
                    url: "https://dns.google/dns-query".to_string(),
                    method: DoHMethod::Post,
                    tls_name: Some("dns.google".to_string()),
                    ip_addresses: vec![
                        IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
                        IpAddr::V4(Ipv4Addr::new(8, 8, 4, 4)),
                    ],
                    bootstrap: true,
                },
            ],
            default_server: Some("cloudflare".to_string()),
            bootstrap_dns: vec![
                IpAddr::V4(Ipv4Addr::new(9, 9, 9, 9)),
                IpAddr::V4(Ipv4Addr::new(149, 112, 112, 112)),
            ],
            tls_config: None,
        }
    }
}

/// DoH server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoHServerConfig {
    pub name: String,
    pub url: String,
    pub method: DoHMethod,
    pub tls_name: Option<String>,
    pub ip_addresses: Vec<IpAddr>,
    pub bootstrap: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DoHMethod {
    Get,
    Post,
    Json,
}

/// DoT configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoTConfig {
    pub enabled: bool,
    pub servers: Vec<DoTServerConfig>,
    pub default_server: Option<String>,
    pub bootstrap_dns: Vec<IpAddr>,
    pub tls_config: Option<TlsConfig>,
}

impl Default for DoTConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            servers: vec![
                DoTServerConfig {
                    name: "cloudflare".to_string(),
                    address: "1.1.1.1:853".parse().unwrap(),
                    tls_name: Some("cloudflare-dns.com".to_string()),
                    ip_addresses: vec![
                        IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
                        IpAddr::V4(Ipv4Addr::new(1, 0, 0, 1)),
                    ],
                    bootstrap: true,
                },
                DoTServerConfig {
                    name: "google".to_string(),
                    address: "8.8.8.8:853".parse().unwrap(),
                    tls_name: Some("dns.google".to_string()),
                    ip_addresses: vec![
                        IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
                        IpAddr::V4(Ipv4Addr::new(8, 8, 4, 4)),
                    ],
                    bootstrap: true,
                },
            ],
            default_server: Some("cloudflare".to_string()),
            bootstrap_dns: vec![
                IpAddr::V4(Ipv4Addr::new(9, 9, 9, 9)),
                IpAddr::V4(Ipv4Addr::new(149, 112, 112, 112)),
            ],
            tls_config: None,
        }
    }
}

/// DoT server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoTServerConfig {
    pub name: String,
    pub address: SocketAddr,
    pub tls_name: Option<String>,
    pub ip_addresses: Vec<IpAddr>,
    pub bootstrap: bool,
}

/// TLS configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TlsConfig {
    pub ca_file: Option<PathBuf>,
    pub cert_file: Option<PathBuf>,
    pub key_file: Option<PathBuf>,
    pub verify_hostname: bool,
    pub min_version: TlsVersion,
    pub max_version: TlsVersion,
    pub cipher_suites: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TlsVersion {
    Tls12,
    Tls13,
}

/// mDNS configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MdnsConfig {
    pub enabled: bool,
    pub interface: Option<String>,
    pub publish_addresses: bool,
    pub publish_hostname: bool,
    pub publish_workstation: bool,
    pub publish_hinfo: bool,
    pub query_interval: Duration,
    pub ttl: Duration,
}

impl Default for MdnsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interface: None,
            publish_addresses: true,
            publish_hostname: true,
            publish_workstation: true,
            publish_hinfo: false,
            query_interval: Duration::from_secs(1),
            ttl: Duration::from_secs(120),
        }
    }
}

/// LLMNR configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmnrConfig {
    pub enabled: bool,
    pub resolve: bool,
    pub interface: Option<String>,
    pub ttl: Duration,
}

impl Default for LlmnrConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            resolve: true,
            interface: None,
            ttl: Duration::from_secs(120),
        }
    }
}

/// DNSSEC mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DnsSecMode {
    Off,
    AllowDowngrade,
    Require,
}