//! Service management for DNS resolver - runit integration

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::sync::mpsc;
use crate::{Error, Result};
use crate::config::{DnsConfig, ResolverConfig, CacheConfig, DoHConfig, DoTConfig, MdnsConfig, LlmnrConfig, GlobalConfig};
use crate::resolver::DnsResolver;
use crate::cache::DnsCache;
use crate::mdns::MdnsResponder;
use crate::llmnr::LlmnrResponder;
use crate::dbus_api::{DnsResolverDBus, DnsManagerDBus};

/// Service configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub config_dir: PathBuf,
    pub run_dir: PathBuf,
    pub state_dir: PathBuf,
    pub log_level: String,
    pub auto_start: bool,
    pub enable_dbus: bool,
    pub enable_mdns: bool,
    pub enable_llmnr: bool,
    pub enable_doh: bool,
    pub enable_dot: bool,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            config_dir: PathBuf::from("/etc/rustos/dns"),
            run_dir: PathBuf::from("/run/rustos/dns"),
            state_dir: PathBuf::from("/var/lib/rustos/dns"),
            log_level: "info".to_string(),
            auto_start: true,
            enable_dbus: true,
            enable_mdns: true,
            enable_llmnr: true,
            enable_doh: true,
            enable_dot: true,
        }
    }
}

/// DNS service
pub struct DnsService {
    config: ServiceConfig,
    dns_config: Arc<RwLock<DnsConfig>>,
    resolver: Option<Arc<DnsResolver>>,
    cache: Option<Arc<DnsCache>>,
    mdns: Option<MdnsResponder>,
    llmnr: Option<LlmnrResponder>,
    dbus_resolver: Option<DnsResolverDBus>,
    dbus_manager: Option<DnsManagerDBus>,
    running: bool,
}

impl DnsService {
    pub fn new(config: ServiceConfig) -> Result<Self> {
        // Create directories
        std::fs::create_dir_all(&config.run_dir)?;
        std::fs::create_dir_all(&config.state_dir)?;
        std::fs::create_dir_all(&config.config_dir)?;

        // Load or create DNS config
        let dns_config = Self::load_dns_config(&config.config_dir)?;

        Ok(Self {
            config,
            dns_config: Arc::new(RwLock::new(dns_config)),
            resolver: None,
            cache: None,
            mdns: None,
            llmnr: None,
            dbus_resolver: None,
            dbus_manager: None,
            running: false,
        })
    }

    fn load_dns_config(config_dir: &Path) -> Result<DnsConfig> {
        let config_path = config_dir.join("dns.toml");
        if config_path.exists() {
            let content = std::fs::read_to_string(&config_path)?;
            Ok(toml::from_str(&content)?)
        } else {
            Ok(DnsConfig::default())
        }
    }

    pub async fn initialize(&mut self) -> Result<()> {
        let dns_config = self.dns_config.read().unwrap().clone();

        // Initialize cache
        let cache = Arc::new(DnsCache::new(
            dns_config.cache.max_entries,
            dns_config.cache.max_negative_entries,
            dns_config.cache.ttl_min,
            dns_config.cache.ttl_max,
            dns_config.cache.negative_ttl_min,
            dns_config.cache.negative_ttl_max,
            dns_config.cache.persistent,
            dns_config.cache.persist_file.clone(),
        ));

        // Load persistent cache
        if dns_config.cache.persistent {
            cache.load().await?;
        }

        // Initialize resolver
        let resolver = Arc::new(DnsResolver::new(
            dns_config.resolver.clone(),
            dns_config.global.clone(),
            cache.clone(),
        )?);

        // Initialize mDNS
        let mdns = if dns_config.mdns.enabled && self.config.enable_mdns {
            let hostname = Self::get_hostname()?;
            Some(MdnsResponder::new(dns_config.mdns.clone(), hostname)?)
        } else {
            None
        };

        // Initialize LLMNR
        let llmnr = if dns_config.llmnr.enabled && self.config.enable_llmnr {
            let hostname = Self::get_hostname()?;
            Some(LlmnrResponder::new(dns_config.llmnr.clone(), hostname)?)
        } else {
            None
        };

        // Initialize D-Bus
        let dbus_resolver = if self.config.enable_dbus {
            Some(DnsResolverDBus::new(resolver.clone(), cache.clone()))
        } else {
            None
        };

        let dbus_manager = if self.config.enable_dbus {
            Some(DnsManagerDBus::new(resolver.clone(), cache.clone()))
        } else {
            None
        };

        self.cache = Some(cache);
        self.resolver = Some(resolver);
        self.mdns = mdns;
        self.llmnr = llmnr;
        self.dbus_resolver = dbus_resolver;
        self.dbus_manager = dbus_manager;

        Ok(())
    }

    fn get_hostname() -> Result<String> {
        std::fs::read_to_string("/etc/hostname")
            .map(|s| s.trim().to_string())
            .or_else(|_| std::env::var("HOSTNAME"))
            .or_else(|_| Ok("rustos".to_string()))
    }

    pub async fn start(&mut self) -> Result<()> {
        if self.running {
            return Ok(());
        }

        if self.resolver.is_none() {
            self.initialize().await?;
        }

        // Start mDNS
        if let Some(mdns) = &mut self.mdns {
            mdns.start().await?;
        }

        // Start LLMNR
        if let Some(llmnr) = &mut self.llmnr {
            llmnr.start().await?;
        }

        // Start D-Bus services
        if let Some(dbus) = &mut self.dbus_resolver {
            tokio::spawn({
                let mut dbus = dbus.clone();
                async move {
                    if let Err(e) = dbus.run().await {
                        log::error!("D-Bus resolver error: {}", e);
                    }
                }
            });
        }

        if let Some(dbus) = &mut self.dbus_manager {
            // Manager would be served at a different path
        }

        // Start cache persistence task
        if let Some(cache) = &self.cache {
            if cache.persistent {
                let cache = cache.clone();
                tokio::spawn(async move {
                    let mut interval = tokio::time::interval(Duration::from_secs(60));
                    loop {
                        interval.tick().await;
                        if let Err(e) = cache.persist().await {
                            log::warn!("Failed to persist DNS cache: {}", e);
                        }
                    }
                });
            }
        }

        // Start cache cleanup task
        if let Some(cache) = &self.cache {
            let cache = cache.clone();
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(300));
                loop {
                    interval.tick().await;
                    cache.cleanup();
                }
            });
        }

        self.running = true;
        log::info!("DNS service started");
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        if !self.running {
            return Ok(());
        }

        // Stop mDNS
        if let Some(mdns) = &mut self.mdns {
            mdns.stop().await?;
        }

        // Stop LLMNR
        if let Some(llmnr) = &mut self.llmnr {
            llmnr.stop().await?;
        }

        // Stop D-Bus
        if let Some(dbus) = &mut self.dbus_resolver {
            dbus.stop().await?;
        }

        // Persist cache
        if let Some(cache) = &self.cache {
            if cache.persistent {
                cache.persist().await?;
            }
        }

        self.running = false;
        log::info!("DNS service stopped");
        Ok(())
    }

    pub async fn restart(&mut self) -> Result<()> {
        self.stop().await?;
        tokio::time::sleep(Duration::from_millis(500)).await;
        self.start().await
    }

    pub async fn reload(&mut self) -> Result<()> {
        // Reload configuration
        let new_config = Self::load_dns_config(&self.config.config_dir)?;
        *self.dns_config.write().unwrap() = new_config;

        // Reinitialize components that need it
        // (In reality, would update running components)

        Ok(())
    }

    pub fn status(&self) -> ServiceStatus {
        ServiceStatus {
            running: self.running,
            cache_enabled: self.config.enable_dbus,
            mdns_enabled: self.config.enable_mdns,
            llmnr_enabled: self.config.enable_llmnr,
            doh_enabled: self.config.enable_doh,
            dot_enabled: self.config.enable_dot,
            cache_stats: self.cache.as_ref().map(|c| c.stats()),
        }
    }

    /// Generate runit service
    pub fn generate_runit_service(&self, sv_dir: &Path) -> Result<()> {
        let service_dir = sv_dir.join("rustos-dns");
        std::fs::create_dir_all(&service_dir)?;

        let run_script = r#"#!/bin/sh
exec 2>&1
exec /usr/bin/rustos-dns-service run
"#;
        std::fs::write(service_dir.join("run"), run_script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(service_dir.join("run"), std::fs::Permissions::from_mode(0o755))?;
        }

        let finish_script = r#"#!/bin/sh
exec 2>&1
/usr/bin/rustos-dns-service stop
"#;
        std::fs::write(service_dir.join("finish"), finish_script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(service_dir.join("finish"), std::fs::Permissions::from_mode(0o755))?;
        }

        let log_dir = service_dir.join("log");
        std::fs::create_dir_all(&log_dir)?;
        let log_run = r#"#!/bin/sh
exec svlogd -tt /var/log/rustos-dns
"#;
        std::fs::write(log_dir.join("run"), log_run)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(log_dir.join("run"), std::fs::Permissions::from_mode(0o755))?;
        }

        let conf = r#"# rustos-dns runit service
ENABLE=1
LOG_LEVEL=info
CONFIG_DIR=/etc/rustos/dns
"#;
        std::fs::write(service_dir.join("conf"), conf)?;

        Ok(())
    }

    /// Generate systemd service
    pub fn generate_systemd_service(&self) -> String {
        format!(r#"[Unit]
Description=RustOS DNS Resolver
Documentation=man:rustos-dns(8)
After=network.target dbus.service
Wants=dbus.service
Before=network.target
Conflicts=systemd-resolved.service

[Service]
Type=notify
ExecStartPre=/usr/bin/rustos-dns-service init
ExecStart=/usr/bin/rustos-dns-service run
ExecReload=/usr/bin/rustos-dns-service reload
ExecStop=/usr/bin/rustos-dns-service stop
Restart=on-failure
RestartSec=5
StandardOutput=journal
StandardError=journal

# Security
NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=strict
ProtectHome=yes
ReadWritePaths=/run/rustos/dns /var/lib/rustos/dns /etc/rustos/dns
CapabilityBoundingSet=CAP_NET_BIND_SERVICE CAP_NET_RAW CAP_DAC_OVERRIDE
AmbientCapabilities=CAP_NET_BIND_SERVICE CAP_NET_RAW

[Install]
WantedBy=multi-user.target
"#)
    }

    /// Generate OpenRC service
    pub fn generate_openrc_service(&self) -> String {
        r#"#!/sbin/openrc-run
name="rustos-dns"
description="RustOS DNS Resolver"
command="/usr/bin/rustos-dns-service"
command_args="run"
command_background=true
pidfile="/run/rustos-dns.pid"
required_files="/etc/rustos/dns/dns.toml"
depend() {
    need net dbus
    use logger
    after firewall
}

start_pre() {
    checkpath -d -m 0755 -o root:root /run/rustos/dns /var/lib/rustos/dns
    /usr/bin/rustos-dns-service init
}

stop() {
    /usr/bin/rustos-dns-service stop
}
"#.to_string()
    }
}

/// Service status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub running: bool,
    pub cache_enabled: bool,
    pub mdns_enabled: bool,
    pub llmnr_enabled: bool,
    pub doh_enabled: bool,
    pub dot_enabled: bool,
    pub cache_stats: Option<crate::cache::CacheStats>,
}

/// Service CLI
pub struct ServiceCli {
    service: DnsService,
}

impl ServiceCli {
    pub fn new(config: ServiceConfig) -> Result<Self> {
        Ok(Self {
            service: DnsService::new(config)?,
        })
    }

    pub async fn run(&mut self, args: &[String]) -> Result<()> {
        if args.is_empty() {
            self.print_usage();
            return Ok(());
        }

        match args[0].as_str() {
            "init" => {
                self.service.initialize().await?;
                println!("Service initialized");
            }
            "run" => {
                self.service.initialize().await?;
                self.service.start().await?;
                tokio::signal::ctrl_c().await?;
                self.service.stop().await?;
            }
            "start" => {
                self.service.initialize().await?;
                self.service.start().await?;
                println!("Service started");
            }
            "stop" => {
                self.service.stop().await?;
                println!("Service stopped");
            }
            "restart" => {
                self.service.restart().await?;
                println!("Service restarted");
            }
            "reload" => {
                self.service.reload().await?;
                println!("Service reloaded");
            }
            "status" => {
                let status = self.service.status();
                println!("{}", serde_json::to_string_pretty(&status)?);
            }
            "generate-runit" => {
                let dir = args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/etc/sv"));
                self.service.generate_runit_service(&dir)?;
                println!("Runit service generated in {}", dir.display());
            }
            "generate-systemd" => {
                println!("{}", self.service.generate_systemd_service());
            }
            "generate-openrc" => {
                println!("{}", self.service.generate_openrc_service());
            }
            "resolve" => {
                if args.len() < 2 {
                    eprintln!("Usage: resolve <name> [type]");
                    return Ok(());
                }
                self.service.initialize().await?;
                if let Some(resolver) = &self.service.resolver {
                    let name = &args[1];
                    let record_type = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(hickory_proto::rr::RecordType::A);
                    let options = crate::resolver::ResolveOptions {
                        record_type,
                        ..Default::default()
                    };
                    let result = resolver.resolve(name, options).await?;
                    for record in result.answers {
                        println!("{}", record);
                    }
                }
            }
            "flush-cache" => {
                self.service.initialize().await?;
                if let Some(resolver) = &self.service.resolver {
                    resolver.flush_cache().await?;
                    println!("Cache flushed");
                }
            }
            _ => {
                eprintln!("Unknown command: {}", args[0]);
                self.print_usage();
            }
        }
        Ok(())
    }

    fn print_usage(&self) {
        println!(r#"rustos-dns-service - DNS resolver service

USAGE:
    rustos-dns-service <COMMAND>

COMMANDS:
    init              Initialize the service
    run               Run the service (foreground)
    start             Start the service (background)
    stop              Stop the service
    restart           Restart the service
    reload            Reload configuration
    status            Show service status
    resolve <name> [type]  Resolve a domain name
    flush-cache       Flush DNS cache
    generate-runit [DIR]  Generate runit service directory
    generate-systemd      Generate systemd service unit
    generate-openrc       Generate OpenRC service script
"#);
    }
}