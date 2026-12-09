//! Runit integration for tinc service

use std::path::{Path, PathBuf};
use std::fs;
use crate::{TincService, TincConfig, Result};

/// tinc runit service configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TincRunitConfig {
    pub config_dir: PathBuf,
    pub run_dir: PathBuf,
    pub log_dir: PathBuf,
    pub sv_dir: PathBuf,
    pub log_level: String,
}

impl Default for TincRunitConfig {
    fn default() -> Self {
        Self {
            config_dir: PathBuf::from("/etc/rustos/tinc"),
            run_dir: PathBuf::from("/run/rustos/tinc"),
            log_dir: PathBuf::from("/var/log/rustos/tinc"),
            sv_dir: PathBuf::from("/etc/sv/rustos-tinc"),
            log_level: "info".to_string(),
        }
    }
}

/// tinc runit service
pub struct TincRunitService {
    config: TincRunitConfig,
    service: Option<TincService>,
}

impl TincRunitService {
    pub fn new(config: TincRunitConfig) -> Result<Self> {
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
exec /usr/bin/rustos-tinc-service run
"#;
        fs::write(sv_dir.join("run"), run_script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(sv_dir.join("run"), fs::Permissions::from_mode(0o755))?;
        }

        let finish_script = r#"#!/bin/sh
exec 2>&1
/usr/bin/rustos-tinc-service stop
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

        let conf = format!(r#"# rustos-tinc runit service
ENABLE=1
LOG_LEVEL={}
CONFIG_DIR={}
"#, self.config.log_level, self.config.config_dir.display());
        fs::write(sv_dir.join("conf"), conf)?;

        Ok(())
    }

    pub fn generate_systemd_service(&self) -> String {
        format!(r#"[Unit]
Description=RustOS tinc Service
Documentation=man:tinc(8)
After=network.target
Wants=network.target

[Service]
Type=notify
ExecStartPre=/usr/bin/rustos-tinc-service init
ExecStart=/usr/bin/rustos-tinc-service run
ExecReload=/usr/bin/rustos-tinc-service reload
ExecStop=/usr/bin/rustos-tinc-service stop
Restart=on-failure
RestartSec=5
StandardOutput=journal
StandardError=journal

# Security
NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=strict
ProtectHome=yes
ReadWritePaths=/run/rustos/tinc /etc/rustos/tinc /var/log/rustos/tinc
CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_RAW CAP_DAC_OVERRIDE CAP_NET_BIND_SERVICE
AmbientCapabilities=CAP_NET_ADMIN CAP_NET_RAW CAP_NET_BIND_SERVICE

[Install]
WantedBy=multi-user.target
"#)
    }

    pub fn generate_openrc_service(&self) -> String {
        format!(r#"#!/sbin/openrc-run
name="rustos-tinc"
description="RustOS tinc Service"
command="/usr/bin/rustos-tinc-service"
command_args="run"
command_background=true
pidfile="/run/rustos-tinc.pid"
required_files="/etc/rustos/tinc/*.conf"
depend() {{
    need net
    use logger
    after firewall
}}

start_pre() {{
    checkpath -d -m 0755 -o root:root /run/rustos/tinc
    checkpath -d -m 0755 -o root:root /var/log/rustos/tinc
    /usr/bin/rustos-tinc-service init
}}

stop() {{
    /usr/bin/rustos-tinc-service stop
}}
"#)
    }
}

/// Create runit service directory
pub fn create_runit_service(sv_dir: &Path, config: Option<TincRunitConfig>) -> Result<()> {
    let config = config.unwrap_or_default();
    let service = TincRunitService::new(config)?;
    service.generate_runit_service(Some(sv_dir))
}