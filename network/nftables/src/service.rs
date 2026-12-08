//! Service management - runit integration for nftables daemon

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;
use crate::{Error, Result};
use crate::firewall::Firewall;
use crate::nat::NatManager;
use crate::hooks::HookManager;
use crate::netlink::NetlinkConn;

/// Service configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub enable_firewall: bool,
    pub enable_nat: bool,
    pub enable_hooks: bool,
    pub firewall_config_path: PathBuf,
    pub nat_config_path: PathBuf,
    pub hooks_config_path: PathBuf,
    pub run_dir: PathBuf,
    pub log_level: String,
    pub auto_start: bool,
    pub reload_on_change: bool,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            enable_firewall: true,
            enable_nat: true,
            enable_hooks: true,
            firewall_config_path: PathBuf::from("/etc/rustos/nftables/firewall.toml"),
            nat_config_path: PathBuf::from("/etc/rustos/nftables/nat.toml"),
            hooks_config_path: PathBuf::from("/etc/rustos/nftables/hooks.toml"),
            run_dir: PathBuf::from("/run/rustos/nftables"),
            log_level: "info".to_string(),
            auto_start: true,
            reload_on_change: true,
        }
    }
}

/// nftables service manager
pub struct NftablesService {
    config: ServiceConfig,
    conn: Option<Arc<NetlinkConn>>,
    firewall: Option<Arc<Firewall>>,
    nat_manager: Option<Arc<NatManager>>,
    hook_manager: Option<Arc<HookManager>>,
    running: bool,
}

impl NftablesService {
    /// Create a new service manager
    pub fn new(config: ServiceConfig) -> Result<Self> {
        // Create run directory
        std::fs::create_dir_all(&config.run_dir)?;

        Ok(Self {
            config,
            conn: None,
            firewall: None,
            nat_manager: None,
            hook_manager: None,
            running: false,
        })
    }

    /// Initialize the service (connect to netlink, load config)
    pub fn initialize(&mut self) -> Result<()> {
        // Connect to netlink
        let conn = Arc::new(NetlinkConn::new()?);
        self.conn = Some(conn.clone());

        // Initialize firewall if enabled
        if self.config.enable_firewall {
            let firewall = if self.config.firewall_config_path.exists() {
                Self::load_firewall_config(&self.config.firewall_config_path, conn.clone())?
            } else {
                Arc::new(Firewall::with_defaults(conn.clone())?)
            };
            self.firewall = Some(firewall);
        }

        // Initialize NAT manager if enabled
        if self.config.enable_nat {
            let nat = if self.config.nat_config_path.exists() {
                Self::load_nat_config(&self.config.nat_config_path, conn.clone())?
            } else {
                Arc::new(NatManager::new(conn.clone()))
            };
            self.nat_manager = Some(nat);
        }

        // Initialize hook manager if enabled
        if self.config.enable_hooks {
            let mut hooks = HookManager::new("/etc/dhcpcd-hooks");
            if let Some(fw) = &self.firewall {
                hooks = hooks.with_firewall(fw.clone());
            }
            if let Some(nat) = &self.nat_manager {
                hooks = hooks.with_nat_manager(nat.clone());
            }
            self.hook_manager = Some(Arc::new(hooks));
        }

        Ok(())
    }

    /// Start the service
    pub fn start(&mut self) -> Result<()> {
        if self.running {
            return Ok(());
        }

        // Apply firewall rules
        if let Some(firewall) = &mut self.firewall {
            firewall.apply()?;
            log::info!("Firewall rules applied");
        }

        // Apply NAT rules
        if let Some(nat) = &mut self.nat_manager {
            // NAT rules are applied when added
            log::info!("NAT manager ready");
        }

        // Install dhcpcd hooks
        if let Some(hooks) = &self.hook_manager {
            hooks.install()?;
            log::info!("dhcpcd hooks installed");
        }

        self.running = true;
        log::info!("nftables service started");
        Ok(())
    }

    /// Stop the service
    pub fn stop(&mut self) -> Result<()> {
        if !self.running {
            return Ok(());
        }

        // Flush firewall rules (optional - could keep them)
        if let Some(firewall) = &mut self.firewall {
            firewall.manager.flush_table(crate::schema::Family::Inet, "filter")?;
            firewall.manager.flush_table(crate::schema::Family::Inet, "nat")?;
            log::info!("Firewall rules flushed");
        }

        // Uninstall hooks
        if let Some(hooks) = &self.hook_manager {
            let hook_path = PathBuf::from("/etc/dhcpcd-hooks/10-rustos-nftables");
            if hook_path.exists() {
                std::fs::remove_file(hook_path)?;
            }
            log::info!("dhcpcd hooks removed");
        }

        self.running = false;
        log::info!("nftables service stopped");
        Ok(())
    }

    /// Restart the service
    pub fn restart(&mut self) -> Result<()> {
        self.stop()?;
        std::thread::sleep(Duration::from_millis(500));
        self.start()
    }

    /// Reload configuration
    pub fn reload(&mut self) -> Result<()> {
        if let Some(firewall) = &mut self.firewall {
            firewall.reload()?;
            log::info!("Firewall reloaded");
        }
        Ok(())
    }

    /// Get service status
    pub fn status(&self) -> ServiceStatus {
        ServiceStatus {
            running: self.running,
            firewall_enabled: self.config.enable_firewall,
            nat_enabled: self.config.enable_nat,
            hooks_enabled: self.config.enable_hooks,
            firewall_rules: self.firewall.as_ref().map(|f| f.stats().rules_estimate).unwrap_or(0),
            nat_rules: self.nat_manager.as_ref().map(|n| n.list_rules().len()).unwrap_or(0),
            port_forwards: self.nat_manager.as_ref().map(|n| n.list_port_forwards().len()).unwrap_or(0),
        }
    }

    /// Get firewall reference
    pub fn firewall(&self) -> Option<&Arc<Firewall>> {
        self.firewall.as_ref()
    }

    /// Get NAT manager reference
    pub fn nat_manager(&self) -> Option<&Arc<NatManager>> {
        self.nat_manager.as_ref()
    }

    /// Get hook manager reference
    pub fn hook_manager(&self) -> Option<&Arc<HookManager>> {
        self.hook_manager.as_ref()
    }

    fn load_firewall_config(path: &Path, conn: Arc<NetlinkConn>) -> Result<Arc<Firewall>> {
        let config_str = std::fs::read_to_string(path)?;
        let config: crate::firewall::FirewallConfig = toml::from_str(&config_str)?;
        Ok(Arc::new(Firewall::new(conn, config)?))
    }

    fn load_nat_config(path: &Path, conn: Arc<NetlinkConn>) -> Result<Arc<NatManager>> {
        let config_str = std::fs::read_to_string(path)?;
        let config: NatConfig = toml::from_str(&config_str)?;
        let nat = Arc::new(NatManager::new(conn));
        // Apply NAT config
        for rule in config.rules {
            match rule.nat_type {
                crate::nat::NatType::Snat => { nat.add_snat(rule)?; }
                crate::nat::NatType::Dnat => { nat.add_dnat(rule)?; }
            }
        }
        for forward in config.port_forwards {
            nat.add_port_forward(forward)?;
        }
        for masq in config.masquerade_rules {
            nat.add_masquerade(masq)?;
        }
        for redirect in config.redirect_rules {
            nat.add_redirect(redirect)?;
        }
        Ok(nat)
    }

    /// Generate runit service directory
    pub fn generate_runit_service(&self, sv_dir: &Path) -> Result<()> {
        let service_dir = sv_dir.join("rustos-nftables");
        std::fs::create_dir_all(&service_dir)?;

        // run script
        let run_script = r#"#!/bin/sh
exec 2>&1
exec /usr/bin/rustos-nftables-service start
"#;
        std::fs::write(service_dir.join("run"), run_script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(service_dir.join("run"), std::fs::Permissions::from_mode(0o755))?;
        }

        // finish script
        let finish_script = r#"#!/bin/sh
exec 2>&1
/usr/bin/rustos-nftables-service stop
"#;
        std::fs::write(service_dir.join("finish"), finish_script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(service_dir.join("finish"), std::fs::Permissions::from_mode(0o755))?;
        }

        # [cfg(unix)]
        # {
        #     use std::os::unix::fs::PermissionsExt;
        #     std::fs::set_permissions(service_dir.join("finish"), std::fs::Permissions::from_mode(0o755))?;
        # }

        // log/run script
        let log_dir = service_dir.join("log");
        std::fs::create_dir_all(&log_dir)?;
        let log_run = r#"#!/bin/sh
exec svlogd -tt /var/log/rustos-nftables
"#;
        std::fs::write(log_dir.join("run"), log_run)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(log_dir.join("run"), std::fs::Permissions::from_mode(0o755))?;
        }

        // conf file
        let conf = r#"# rustos-nftables runit service configuration
# Copy to /etc/sv/rustos-nftables/conf and customize

# ENABLE=1
# LOG_LEVEL=info
# CONFIG_DIR=/etc/rustos/nftables
"#;
        std::fs::write(service_dir.join("conf"), conf)?;

        Ok(())
    }

    /// Generate systemd service file
    pub fn generate_systemd_service(&self) -> String {
        format!(r#"[Unit]
Description=RustOS nftables Firewall Service
Documentation=man:rustos-nftables(8)
After=network.target nftables.service
Wants=nftables.service

[Service]
Type=notify
ExecStartPre=/usr/bin/rustos-nftables-service init
ExecStart=/usr/bin/rustos-nftables-service run
ExecReload=/usr/bin/rustos-nftables-service reload
ExecStop=/usr/bin/rustos-nftables-service stop
Restart=on-failure
RestartSec=5
StandardOutput=journal
StandardError=journal

# Security hardening
NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=strict
ProtectHome=yes
ReadWritePaths=/run/rustos/nftables /etc/rustos/nftables
CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_RAW CAP_DAC_OVERRIDE
AmbientCapabilities=CAP_NET_ADMIN CAP_NET_RAW

[Install]
WantedBy=multi-user.target
"#)
    }

    /// Generate OpenRC service file
    pub fn generate_openrc_service(&self) -> String {
        r#"#!/sbin/openrc-run
# Copyright 1999-2024 Gentoo Authors
# Distributed under the terms of the GNU General Public License v2

name="rustos-nftables"
description="RustOS nftables Firewall Service"
command="/usr/bin/rustos-nftables-service"
command_args="run"
command_background=true
pidfile="/run/rustos-nftables.pid"
required_files="/etc/rustos/nftables/firewall.toml"
depend() {
    need net
    use nftables logger
    after firewall
}

start_pre() {
    checkpath -d -m 0755 -o root:root /run/rustos/nftables
    /usr/bin/rustos-nftables-service init
}

stop() {
    /usr/bin/rustos-nftables-service stop
}
"#.to_string()
    }
}

/// Service status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub running: bool,
    pub firewall_enabled: bool,
    pub nat_enabled: bool,
    pub hooks_enabled: bool,
    pub firewall_rules: usize,
    pub nat_rules: usize,
    pub port_forwards: usize,
}

/// NAT configuration for persistence
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NatConfig {
    pub rules: Vec<crate::nat::NatRule>,
    pub port_forwards: Vec<crate::nat::PortForward>,
    pub masquerade_rules: Vec<crate::nat::MasqueradeRule>,
    pub redirect_rules: Vec<crate::nat::RedirectRule>,
}

impl Default for NatConfig {
    fn default() -> Self {
        Self {
            rules: Vec::new(),
            port_forwards: Vec::new(),
            masquerade_rules: Vec::new(),
            redirect_rules: Vec::new(),
        }
    }
}

/// Service command-line interface
pub struct ServiceCli {
    service: NftablesService,
}

impl ServiceCli {
    pub fn new(config: ServiceConfig) -> Result<Self> {
        Ok(Self {
            service: NftablesService::new(config)?,
        })
    }

    pub fn run(&mut self, args: &[String]) -> Result<()> {
        if args.is_empty() {
            self.print_usage();
            return Ok(());
        }

        match args[0].as_str() {
            "init" => {
                self.service.initialize()?;
                println!("Service initialized");
            }
            "start" => {
                self.service.initialize()?;
                self.service.start()?;
                println!("Service started");
            }
            "stop" => {
                self.service.stop()?;
                println!("Service stopped");
            }
            "restart" => {
                self.service.restart()?;
                println!("Service restarted");
            }
            "reload" => {
                self.service.reload()?;
                println!("Service reloaded");
            }
            "status" => {
                self.service.initialize()?;
                let status = self.service.status();
                println!("{}", serde_json::to_string_pretty(&status)?);
            }
            "generate-runit" => {
                let dir = args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/etc/sv"));
                self.service.generate_runit_service(&dir)?;
                println!("Runit service generated in {}", dir.display());
            }
            "generate-systemd" => {
                let output = self.service.generate_systemd_service();
                println!("{}", output);
            }
            "generate-openrc" => {
                let output = self.service.generate_openrc_service();
                println!("{}", output);
            }
            "install-hooks" => {
                self.service.initialize()?;
                if let Some(hooks) = &self.service.hook_manager {
                    hooks.install()?;
                    println!("Hooks installed");
                }
            }
            "test-hook" => {
                if args.len() < 3 {
                    eprintln!("Usage: test-hook <event> <interface>");
                    return Ok(());
                }
                self.service.initialize()?;
                if let Some(hooks) = &self.service.hook_manager {
                    let event = match args[1].as_str() {
                        "up" => crate::hooks::HookEvent::Up,
                        "down" => crate::hooks::HookEvent::Down,
                        "add-address" => crate::hooks::HookEvent::AddAddress,
                        "del-address" => crate::hooks::HookEvent::DelAddress,
                        "lease" => crate::hooks::HookEvent::Lease,
                        "renew" => crate::hooks::HookEvent::Renew,
                        "expire" => crate::hooks::HookEvent::Expire,
                        _ => {
                            eprintln!("Unknown event: {}", args[1]);
                            return Ok(());
                        }
                    };
                    hooks.test_hook(event, &args[2])?;
                    println!("Hook test completed");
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
        println!(r#"rustos-nftables-service - nftables firewall service manager

USAGE:
    rustos-nftables-service <COMMAND>

COMMANDS:
    init              Initialize the service (connect to netlink, load config)
    start             Start the service (apply firewall/NAT rules, install hooks)
    stop              Stop the service (flush rules, remove hooks)
    restart           Restart the service
    reload            Reload configuration
    status            Show service status
    generate-runit [DIR]  Generate runit service directory (default: /etc/sv)
    generate-systemd      Generate systemd service unit
    generate-openrc       Generate OpenRC service script
    install-hooks         Install dhcpcd hooks
    test-hook <event> <interface>  Test a hook event
"#);
    }
}