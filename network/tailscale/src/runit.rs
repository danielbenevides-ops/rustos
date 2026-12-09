//! Runit integration for Tailscale service

use std::path::{Path, PathBuf};
use std::fs;
use crate::{TailscaleService, TailscaleConfig, Result};

/// Tailscale runit service configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TailscaleRunitConfig {
    pub config_dir: PathBuf,
    pub run_dir: PathBuf,
    pub log_dir: PathBuf,
    pub sv_dir: PathBuf,
    pub log_level: String,
}

impl Default for TailscaleRunitConfig {
    fn default() -> Self {
        Self {
            config_dir: PathBuf::from("/etc/rustos/tailscale"),
            run_dir: PathBuf::from("/run/rustos/tailscale"),
            log_dir: PathBuf::from("/var/log/rustos/tailscale"),
            sv_dir: PathBuf::from("/etc/sv/rustos-tailscale"),
            log_level: "info".to_string(),
        }
    }
}

/// Tailscale runit service
pub struct TailscaleRunitService {
    config: TailscaleRunitConfig,
    service: Option<TailscaleService>,
}

impl TailscaleRunitService {
    pub fn new(config: TailscaleRunitConfig) -> Result<Self> {
        fs::create_dir_all(&config.config_dir)?;
        fs::create_dir_all(&config.run_dir)?;
        fs::create_dir_all(&config.log_dir)?;
        
        Ok(Self { config, service: None })
    }

    pub fn generate_runit_service(&self, sv_dir: Option<&Path>) -> Result<()> {
        let sv_dir = sv_dir.unwrap_or(&self.config.sv_dir);
        fs::create_dir_all(sv_dir)?;

        let run_script = r#"#!/bin/sh
exec 2>&1
exec /usr/bin/rustos-tailscale-service run
"#;
        fs::write(sv_dir.join("run"), run_script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(sv_dir.join("run"), fs::Permissions::from_mode(0o755))?;
        }

        let finish_script = r#"#!/bin/sh
exec 2>&1
/usr/bin/rustos-tailscale-service stop
"#;
        fs::write(sv_dir.join("finish"), finish_script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(sv_dir.join("finish"), fs::Permissions::from_mode(0o755))?;
        }

        let log_dir = sv_dir.join("log");
        fs::create_dir_all(&log_dir)?;
        let log_run = format!(r#"#!/bin/sh
exec svlogd -tt {}
"#, self.config.log_dir.display());
        fs::write(log_dir.join("run"), log_run)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(log_dir.join("run"), fs::Permissions::from_mode(0o755))?;
        }

        let conf = format!(r#"# rustos-tailscale runit service
ENABLE=1
LOG_LEVEL={}
CONFIG_DIR={}
"#, self.config.log_level, self.config.config_dir.display());
        fs::write(sv_dir.join("conf"), conf)?;

        Ok(())
    }

    pub fn generate_systemd_service(&self) -> String {
        format!(r#"[Unit]
Description=RustOS Tailscale Service
Documentation=https://tailscale.com/kb/
After=network.target
Wants=network.target

[Service]
Type=notify
ExecStartPre=/usr/bin/rustos-tailscale-service init
ExecStart=/usr/bin/rustos-tailscale-service run
ExecReload=/usr/bin/rustos-tailscale-service reload
ExecStop=/usr/bin/rustos-tailscale-service stop
Restart=on-failure
RestartSec=5
StandardOutput=journal
StandardError=journal

# Security
NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=strict
ProtectHome=yes
ReadWritePaths=/run/rustos/tailscale /etc/rustos/tailscale /var/log/rustos/tailscale
CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_RAW CAP_DAC_OVERRIDE CAP_NET_BIND_SERVICE
AmbientCapabilities=CAP_NET_ADMIN CAP_NET_RAW CAP_NET_BIND_SERVICE

[Install]
WantedBy=multi-user.target
"#)
    }

    pub fn generate_openrc_service(&self) -> String {
        format!(r#"#!/sbin/openrc-run
name="rustos-tailscale"
description="RustOS Tailscale Service"
command="/usr/bin/rustos-tailscale-service"
command_args="run"
command_background=true
pidfile="/run/rustos-tailscale.pid"
required_files="/etc/rustos/tailscale/*.conf"
depend() {{
    need net
    use logger
    after firewall
}}

start_pre() {{
    checkpath -d -m 0755 -o root:root /run/rustos/tailscale
    checkpath -d -m 0755 -o root:root /var/log/rustos/tailscale
    /usr/bin/rustos-tailscale-service init
}}

stop() {{
    /usr/bin/rustos-tailscale-service stop
}}
"#)
    }
}

/// Create runit service directory
pub fn create_runit_service(sv_dir: &Path, config: Option<TailscaleRunitConfig>) -> Result<()> {
    let config = config.unwrap_or_default();
    let service = TailscaleRunitService::new(config)?;
    service.generate_runit_service(Some(sv_dir))
}