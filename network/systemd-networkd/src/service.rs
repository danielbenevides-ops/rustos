//! Service management for systemd-networkd - runit integration

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use crate::{Error, Result};
use crate::manager::NetworkdManager;

/// Service configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub config_dirs: Vec<PathBuf>,
    pub run_dir: PathBuf,
    pub log_level: String,
    pub auto_start: bool,
    pub watch_config: bool,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            config_dirs: vec![
                PathBuf::from("/etc/systemd/network"),
                PathBuf::from("/run/systemd/network"),
                PathBuf::from("/usr/lib/systemd/network"),
            ],
            run_dir: PathBuf::from("/run/rustos-systemd-networkd"),
            log_level: "info".to_string(),
            auto_start: true,
            watch_config: true,
        }
    }
}

/// systemd-networkd service
pub struct NetworkdService {
    config: ServiceConfig,
    manager: Option<NetworkdManager>,
    running: bool,
}

impl NetworkdService {
    pub fn new(config: ServiceConfig) -> Result<Self> {
        std::fs::create_dir_all(&config.run_dir)?;
        Ok(Self {
            config,
            manager: None,
            running: false,
        })
    }

    pub async fn initialize(&mut self) -> Result<()> {
        let manager = NetworkdManager::new(self.config.config_dirs.clone())?;
        manager.initialize().await?;
        self.manager = Some(manager);
        Ok(())
    }

    pub async fn start(&mut self) -> Result<()> {
        if self.running {
            return Ok(());
        }

        if self.manager.is_none() {
            self.initialize().await?;
        }

        if self.config.watch_config {
            if let Some(manager) = &mut self.manager {
                manager.watch_config().await?;
            }
        }

        self.running = true;
        log::info!("systemd-networkd service started");
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        if !self.running {
            return Ok(());
        }

        // The manager will be dropped when service stops
        self.manager = None;
        self.running = false;
        log::info!("systemd-networkd service stopped");
        Ok(())
    }

    pub async fn restart(&mut self) -> Result<()> {
        self.stop().await?;
        tokio::time::sleep(Duration::from_millis(500)).await;
        self.start().await
    }

    pub async fn reload(&mut self) -> Result<()> {
        if let Some(manager) = &mut self.manager {
            manager.reload().await?;
        }
        Ok(())
    }

    pub fn status(&self) -> ServiceStatus {
        ServiceStatus {
            running: self.running,
            config_dirs: self.config.config_dirs.iter().map(|p| p.display().to_string()).collect(),
        }
    }

    /// Generate runit service
    pub fn generate_runit_service(&self, sv_dir: &Path) -> Result<()> {
        let service_dir = sv_dir.join("rustos-systemd-networkd");
        std::fs::create_dir_all(&service_dir)?;

        let run_script = r#"#!/bin/sh
exec 2>&1
exec /usr/bin/rustos-systemd-networkd-service run
"#;
        std::fs::write(service_dir.join("run"), run_script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(service_dir.join("run"), std::fs::Permissions::from_mode(0o755))?;
        }

        let finish_script = r#"#!/bin/sh
exec 2>&1
/usr/bin/rustos-systemd-networkd-service stop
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
exec svlogd -tt /var/log/rustos-systemd-networkd
"#;
        std::fs::write(log_dir.join("run"), log_run)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(log_dir.join("run"), std::fs::Permissions::from_mode(0o755))?;
        }

        let conf = r#"# rustos-systemd-networkd runit service
ENABLE=1
LOG_LEVEL=info
CONFIG_DIRS=/etc/systemd/network:/run/systemd/network:/usr/lib/systemd/network
"#;
        std::fs::write(service_dir.join("conf"), conf)?;

        Ok(())
    }

    /// Generate systemd service
    pub fn generate_systemd_service(&self) -> String {
        format!(r#"[Unit]
Description=RustOS systemd-networkd compatible daemon
Documentation=man:rustos-systemd-networkd(8)
After=systemd-udevd.service
Wants=systemd-udevd.service
Before=network.target
Conflicts=systemd-networkd.service

[Service]
Type=notify
ExecStartPre=/usr/bin/rustos-systemd-networkd-service init
ExecStart=/usr/bin/rustos-systemd-networkd-service run
ExecReload=/usr/bin/rustos-systemd-networkd-service reload
ExecStop=/usr/bin/rustos-systemd-networkd-service stop
Restart=on-failure
RestartSec=5
StandardOutput=journal
StandardError=journal

# Security
NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=strict
ProtectHome=yes
ReadWritePaths=/run/rustos-systemd-networkd /run/systemd/network /etc/systemd/network
CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_RAW CAP_DAC_OVERRIDE CAP_SYS_ADMIN
AmbientCapabilities=CAP_NET_ADMIN CAP_NET_RAW

[Install]
WantedBy=multi-user.target
"#)
    }

    /// Generate OpenRC service
    pub fn generate_openrc_service(&self) -> String {
        let config_dirs = self.config.config_dirs.iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(":");
        
        format!(r#"#!/sbin/openrc-run
name="rustos-systemd-networkd"
description="RustOS systemd-networkd compatible daemon"
command="/usr/bin/rustos-systemd-networkd-service"
command_args="run"
command_background=true
pidfile="/run/rustos-systemd-networkd.pid"
required_files="{}"
depend() {{
    need net udev
    use logger
    after firewall
}}

start_pre() {{
    checkpath -d -m 0755 -o root:root /run/rustos-systemd-networkd
    /usr/bin/rustos-systemd-networkd-service init
}}

stop() {{
    /usr/bin/rustos-systemd-networkd-service stop
}}
"#, config_dirs)
    }
}

/// Service status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub running: bool,
    pub config_dirs: Vec<String>,
}

/// Service CLI
pub struct ServiceCli {
    service: NetworkdService,
}

impl ServiceCli {
    pub fn new(config: ServiceConfig) -> Result<Self> {
        Ok(Self {
            service: NetworkdService::new(config)?,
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
            _ => {
                eprintln!("Unknown command: {}", args[0]);
                self.print_usage();
            }
        }
        Ok(())
    }

    fn print_usage(&self) {
        println!(r#"rustos-systemd-networkd-service - systemd-networkd compatible service

USAGE:
    rustos-systemd-networkd-service <COMMAND>

COMMANDS:
    init              Initialize the service
    run               Run the service (foreground)
    start             Start the service (background)
    stop              Stop the service
    restart           Restart the service
    reload            Reload configuration
    status            Show service status
    generate-runit [DIR]  Generate runit service directory
    generate-systemd      Generate systemd service unit
    generate-openrc       Generate OpenRC service script
"#);
    }
}