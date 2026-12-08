//! Service management for WireGuard - runit integration

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::sync::mpsc;
use crate::{Error, Result};
use crate::device::{WireGuardDevice, DeviceConfig, DeviceState, DeviceManager};
use crate::config::{WireGuardConfig, load_config, save_config};

/// Service configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub config_dir: PathBuf,
    pub run_dir: PathBuf,
    pub log_level: String,
    pub auto_start: bool,
    pub wg_quick_path: PathBuf,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            config_dir: PathBuf::from("/etc/wireguard"),
            run_dir: PathBuf::from("/run/wireguard"),
            log_level: "info".to_string(),
            auto_start: true,
            wg_quick_path: PathBuf::from("/usr/bin/wg-quick"),
        }
    }
}

/// WireGuard service
pub struct WireGuardService {
    config: ServiceConfig,
    device_manager: DeviceManager,
    running: bool,
}

impl WireGuardService {
    pub fn new(config: ServiceConfig) -> Result<Self> {
        std::fs::create_dir_all(&config.config_dir)?;
        std::fs::create_dir_all(&config.run_dir)?;

        let device_manager = DeviceManager::new();

        Ok(Self {
            config,
            device_manager,
            running: false,
        })
    }

    pub async fn initialize(&mut self) -> Result<()> {
        // Load all configurations from config dir
        self.load_configs().await?;
        
        // Start all devices
        for device in self.device_manager.get_all_devices() {
            device.start().await?;
        }

        Ok(())
    }

    async fn load_configs(&self) -> Result<()> {
        let config_dir = &self.config.config_dir;
        
        if !config_dir.exists() {
            return Ok(());
        }

        for entry in std::fs::read_dir(config_dir)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.extension().and_then(|s| s.to_str()) == Some("conf") {
                let config = load_config(&path)?;
                
                let mut device_config = DeviceConfig::new(
                    config.interface.name.clone(),
                    config.interface.private_key.clone(),
                );

                if let Some(port) = config.interface.listen_port {
                    device_config = device_config.with_listen_port(port);
                }
                if let Some(fwmark) = config.interface.fwmark {
                    device_config = device_config.with_fwmark(fwmark);
                }
                if let Some(mtu) = config.interface.mtu {
                    device_config = device_config.with_mtu(mtu);
                }

                for peer_config in config.peers {
                    device_config = device_config.add_peer(peer_config.into());
                }

                let device = WireGuardDevice::new(device_config)?;
                self.device_manager.add_device(Arc::new(device))?;
            }
        }

        Ok(())
    }

    pub async fn start(&mut self) -> Result<()> {
        if self.running {
            return Ok(());
        }

        if self.device_manager.get_all_devices().is_empty() {
            self.initialize().await?;
        }

        for device in self.device_manager.get_all_devices() {
            if device.state() == DeviceState::Down {
                device.start().await?;
            }
        }

        self.running = true;
        log::info!("WireGuard service started");
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        if !self.running {
            return Ok(());
        }

        for device in self.device_manager.get_all_devices() {
            device.stop().await?;
        }

        self.running = false;
        log::info!("WireGuard service stopped");
        Ok(())
    }

    pub async fn restart(&mut self) -> Result<()> {
        self.stop().await?;
        tokio::time::sleep(Duration::from_millis(500)).await;
        self.start().await
    }

    pub async fn reload(&mut self) -> Result<()> {
        // Reload all configurations
        self.device_manager = DeviceManager::new();
        self.load_configs().await?;
        
        for device in self.device_manager.get_all_devices() {
            device.start().await?;
        }

        Ok(())
    }

    pub fn add_device(&self, config: DeviceConfig) -> Result<()> {
        let device = WireGuardDevice::new(config)?;
        self.device_manager.add_device(Arc::new(device))
    }

    pub fn remove_device(&self, name: &str) -> Result<()> {
        self.device_manager.remove_device(name)
    }

    pub fn get_device(&self, name: &str) -> Option<Arc<WireGuardDevice>> {
        self.device_manager.get_device(name)
    }

    pub fn get_all_devices(&self) -> Vec<Arc<WireGuardDevice>> {
        self.device_manager.get_all_devices()
    }

    pub fn status(&self) -> ServiceStatus {
        ServiceStatus {
            running: self.running,
            devices: self.device_manager.get_all_devices().iter().map(|d| d.stats()).collect(),
        }
    }

    /// Generate runit service
    pub fn generate_runit_service(&self, sv_dir: &Path) -> Result<()> {
        let service_dir = sv_dir.join("rustos-wireguard");
        std::fs::create_dir_all(&service_dir)?;

        let run_script = r#"#!/bin/sh
exec 2>&1
exec /usr/bin/rustos-wireguard-service run
"#;
        std::fs::write(service_dir.join("run"), run_script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(service_dir.join("run"), std::fs::Permissions::from_mode(0o755))?;
        }

        let finish_script = r#"#!/bin/sh
exec 2>&1
/usr/bin/rustos-wireguard-service stop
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
exec svlogd -tt /var/log/rustos-wireguard
"#;
        std::fs::write(log_dir.join("run"), log_run)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(log_dir.join("run"), std::fs::Permissions::from_mode(0o755))?;
        }

        let conf = r#"# rustos-wireguard runit service
ENABLE=1
LOG_LEVEL=info
CONFIG_DIR=/etc/wireguard
"#;
        std::fs::write(service_dir.join("conf"), conf)?;

        Ok(())
    }

    /// Generate systemd service
    pub fn generate_systemd_service(&self) -> String {
        format!(r#"[Unit]
Description=RustOS WireGuard VPN Service
Documentation=man:wg-quick(8) man:wg(8)
After=network.target
Wants=network.target
Before=network.target
Conflicts=wg-quick@.service

[Service]
Type=notify
ExecStartPre=/usr/bin/rustos-wireguard-service init
ExecStart=/usr/bin/rustos-wireguard-service run
ExecReload=/usr/bin/rustos-wireguard-service reload
ExecStop=/usr/bin/rustos-wireguard-service stop
Restart=on-failure
RestartSec=5
StandardOutput=journal
StandardError=journal

# Security
NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=strict
ProtectHome=yes
ReadWritePaths=/run/wireguard /etc/wireguard
CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_RAW CAP_DAC_OVERRIDE
AmbientCapabilities=CAP_NET_ADMIN CAP_NET_RAW

[Install]
WantedBy=multi-user.target
"#)
    }

    /// Generate OpenRC service
    pub fn generate_openrc_service(&self) -> String {
        r#"#!/sbin/openrc-run
name="rustos-wireguard"
description="RustOS WireGuard VPN Service"
command="/usr/bin/rustos-wireguard-service"
command_args="run"
command_background=true
pidfile="/run/rustos-wireguard.pid"
required_files="/etc/wireguard/*.conf"
depend() {
    need net
    use logger
    after firewall
}

start_pre() {
    checkpath -d -m 0755 -o root:root /run/wireguard
    /usr/bin/rustos-wireguard-service init
}

stop() {
    /usr/bin/rustos-wireguard-service stop
}
"#.to_string()
    }
}

/// Service status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub running: bool,
    pub devices: Vec<crate::device::DeviceStats>,
}

/// Convert ConfigPeerConfig to PeerConfig
impl From<crate::config::ConfigPeerConfig> for crate::peer::PeerConfig {
    fn from(config: crate::config::ConfigPeerConfig) -> Self {
        Self {
            public_key: config.public_key,
            preshared_key: config.preshared_key,
            endpoint: config.endpoint,
            allowed_ips: config.allowed_ips,
            persistent_keepalive: config.persistent_keepalive,
            last_handshake: None,
            rx_bytes: 0,
            tx_bytes: 0,
        }
    }
}

/// Service CLI
pub struct ServiceCli {
    service: WireGuardService,
}

impl ServiceCli {
    pub fn new(config: ServiceConfig) -> Result<Self> {
        Ok(Self {
            service: WireGuardService::new(config)?,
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
            "add-device" => {
                if args.len() < 3 {
                    eprintln!("Usage: add-device <name> <private_key> [listen_port]");
                    return Ok(());
                }
                let name = args[1].clone();
                let private_key = args[2].parse()?;
                let mut config = DeviceConfig::new(name, private_key);
                if let Some(port) = args.get(3).and_then(|s| s.parse().ok()) {
                    config = config.with_listen_port(port);
                }
                self.service.add_device(config)?;
                println!("Device added");
            }
            "remove-device" => {
                if args.len() < 2 {
                    eprintln!("Usage: remove-device <name>");
                    return Ok(());
                }
                self.service.remove_device(&args[1])?;
                println!("Device removed");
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
            _ => {
                eprintln!("Unknown command: {}", args[0]);
                self.print_usage();
            }
        }
        Ok(())
    }

    fn print_usage(&self) {
        println!(r#"rustos-wireguard-service - WireGuard VPN service

USAGE:
    rustos-wireguard-service <COMMAND>

COMMANDS:
    init              Initialize the service (load configs, start devices)
    run               Run the service (foreground)
    start             Start the service (background)
    stop              Stop the service
    restart           Restart the service
    reload            Reload configuration
    status            Show service status
    add-device <name> <private_key> [listen_port]  Add a WireGuard device
    remove-device <name>  Remove a WireGuard device
    generate-runit [DIR]  Generate runit service directory
    generate-systemd      Generate systemd service unit
    generate-openrc       Generate OpenRC service script
"#);
    }
}