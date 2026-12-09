//! Quadlet (systemd-native) Service Definitions
//! These are adapted for runit supervision

use std::path::PathBuf;
use anyhow::Result;

/// Quadlet service definition
#[derive(Debug, Clone)]
pub struct QuadletService {
    pub name: String,
    pub unit: UnitConfig,
    pub service: ServiceConfig,
    pub install: InstallConfig,
    pub socket: Option<SocketConfig>,
}

#[derive(Debug, Clone)]
pub struct UnitConfig {
    pub description: String,
    pub documentation: String,
    pub requires: Vec<String>,
    pub after: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ServiceConfig {
    pub r#type: String,
    pub exec_start: String,
    pub exec_reload: Option<String>,
    pub kill_mode: String,
    pub restart: String,
    pub restart_sec: u32,
    pub limit_nofile: Option<u64>,
    pub limit_nproc: Option<String>,
    pub limit_core: Option<String>,
    pub tasks_max: Option<String>,
    pub delegate: bool,
    pub user: Option<u32>,
    pub group: Option<u32>,
    pub runtime_directory: Option<String>,
    pub runtime_directory_mode: Option<String>,
    pub no_new_privileges: bool,
    pub private_tmp: bool,
    pub protect_system: String,
    pub protect_home: String,
    pub read_write_paths: Vec<String>,
    pub exec_stop: Option<String>,
    pub remain_after_exit: bool,
}

#[derive(Debug, Clone)]
pub struct InstallConfig {
    pub wanted_by: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SocketConfig {
    pub listen_stream: Vec<String>,
    pub socket_mode: String,
    pub socket_user: u32,
    pub socket_group: u32,
}

/// Load quadlet service from file
pub fn load_service(path: &PathBuf) -> Result<QuadletService> {
    let content = std::fs::read_to_string(path)?;
    // Parse systemd unit file format
    parse_unit_file(&content, path)
}

fn parse_unit_file(content: &str, path: &PathBuf) -> Result<QuadletService> {
    let name = path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();

    // Simple parser for systemd unit files
    // In a real implementation, this would be more robust
    let mut unit = UnitConfig {
        description: String::new(),
        documentation: String::new(),
        requires: Vec::new(),
        after: Vec::new(),
    };
    let mut service = ServiceConfig {
        r#type: "notify".to_string(),
        exec_start: String::new(),
        exec_reload: None,
        kill_mode: "process".to_string(),
        restart: "on-failure".to_string(),
        restart_sec: 5,
        limit_nofile: Some(1048576),
        limit_nproc: Some("infinity".to_string()),
        limit_core: Some("infinity".to_string()),
        tasks_max: Some("infinity".to_string()),
        delegate: true,
        user: Some(1000),
        group: Some(1000),
        runtime_directory: None,
        runtime_directory_mode: None,
        no_new_privileges: true,
        private_tmp: true,
        protect_system: "strict".to_string(),
        protect_home: "read-only".to_string(),
        read_write_paths: Vec::new(),
        exec_stop: None,
        remain_after_exit: false,
    };
    let mut install = InstallConfig {
        wanted_by: vec!["multi-user.target".to_string()],
    };
    let mut socket = None;

    let mut current_section = "";
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            current_section = &line[1..line.len()-1];
            continue;
        }

        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = value.trim();

            match current_section {
                "Unit" => match key {
                    "Description" => unit.description = value.to_string(),
                    "Documentation" => unit.documentation = value.to_string(),
                    "Requires" => unit.requires = value.split_whitespace().map(|s| s.to_string()).collect(),
                    "After" => unit.after = value.split_whitespace().map(|s| s.to_string()).collect(),
                    _ => {}
                },
                "Service" => match key {
                    "Type" => service.r#type = value.to_string(),
                    "ExecStart" => service.exec_start = value.to_string(),
                    "ExecReload" => service.exec_reload = Some(value.to_string()),
                    "KillMode" => service.kill_mode = value.to_string(),
                    "Restart" => service.restart = value.to_string(),
                    "RestartSec" => service.restart_sec = value.parse().unwrap_or(5),
                    "LimitNOFILE" => service.limit_nofile = Some(value.parse().unwrap_or(1048576)),
                    "LimitNPROC" => service.limit_nproc = Some(value.to_string()),
                    "LimitCORE" => service.limit_core = Some(value.to_string()),
                    "TasksMax" => service.tasks_max = Some(value.to_string()),
                    "Delegate" => service.delegate = value.parse().unwrap_or(true),
                    "User" => service.user = Some(value.parse().unwrap_or(1000)),
                    "Group" => service.group = Some(value.parse().unwrap_or(1000)),
                    "RuntimeDirectory" => service.runtime_directory = Some(value.to_string()),
                    "RuntimeDirectoryMode" => service.runtime_directory_mode = Some(value.to_string()),
                    "NoNewPrivileges" => service.no_new_privileges = value.parse().unwrap_or(true),
                    "PrivateTmp" => service.private_tmp = value.parse().unwrap_or(true),
                    "ProtectSystem" => service.protect_system = value.to_string(),
                    "ProtectHome" => service.protect_home = value.to_string(),
                    "ReadWritePaths" => service.read_write_paths = value.split_whitespace().map(|s| s.to_string()).collect(),
                    "ExecStop" => service.exec_stop = Some(value.to_string()),
                    "RemainAfterExit" => service.remain_after_exit = value.parse().unwrap_or(false),
                    _ => {}
                },
                "Install" => match key {
                    "WantedBy" => install.wanted_by = value.split_whitespace().map(|s| s.to_string()).collect(),
                    _ => {}
                },
                "Socket" => {
                    if socket.is_none() {
                        socket = Some(SocketConfig {
                            listen_stream: Vec::new(),
                            socket_mode: "0660".to_string(),
                            socket_user: 1000,
                            socket_group: 1000,
                        });
                    }
                    if let Some(ref mut s) = socket {
                        match key {
                            "ListenStream" => s.listen_stream.push(value.to_string()),
                            "SocketMode" => s.socket_mode = value.to_string(),
                            "SocketUser" => s.socket_user = value.parse().unwrap_or(1000),
                            "SocketGroup" => s.socket_group = value.parse().unwrap_or(1000),
                            _ => {}
                        }
                    }
                },
                _ => {}
            }
        }
    }

    Ok(QuadletService {
        name,
        unit,
        service,
        install,
        socket,
    })
}

/// Generate runit service from quadlet
pub fn generate_runit_service(quadlet: &QuadletService) -> crate::crates::rootless::runit_integration::RunitService {
    let run_script = format!(r#"#!/bin/sh
# RUSTOS Quadlet Service: {}
# Auto-generated from quadlet definition

# Environment setup
export CONTAINERS_CONF_DIR="/etc/containers"
export CNI_CONFIG_DIR="/etc/cni/net.d"
export CNI_BIN_DIR="/opt/cni/bin"

# Create runtime directory if specified
{} {}

# Execute the service
exec {} 2>&1
"#,
        quadlet.name,
        quadlet.service.runtime_directory.as_ref().map(|d| format!("mkdir -p /run/{}", d)).unwrap_or_default(),
        quadlet.service.runtime_directory_mode.as_ref().map(|m| format!("chmod {} /run/{}", m, quadlet.service.runtime_directory.as_ref().unwrap())).unwrap_or_default(),
        quadlet.service.exec_start,
    );

    let finish_script = format!(r#"#!/bin/sh
# Quadlet service {} shutdown handler
echo "Service stopped with code $1"
{} 
exit 0
"#,
        quadlet.name,
        quadlet.service.exec_stop.as_ref().unwrap_or(&"".to_string()),
    );

    let log_script = format!(r#"#!/bin/sh
exec svlogd -tt /var/log/rustos-{}
"#, quadlet.name);

    crate::crates::rootless::runit_integration::RunitService {
        name: format!("rustos-{}", quadlet.name),
        run_script,
        finish_script,
        log_script,
        dependencies: quadlet.unit.requires.clone(),
    }
}

/// Install quadlet service as runit service
pub async fn install_quadlet_service(
    quadlet: &QuadletService,
    sv_dir: &PathBuf,
    service_dir: &PathBuf,
) -> Result<()> {
    let runit_service = generate_runit_service(quadlet);
    crate::crates::rootless::runit_integration::install_service(&runit_service, sv_dir, service_dir).await
}

/// List all quadlet services in directory
pub fn list_quadlet_services(dir: &PathBuf) -> Result<Vec<QuadletService>> {
    let mut services = Vec::new();
    
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().map_or(false, |ext| ext == "service" || ext == "socket") {
            if let Ok(service) = load_service(&path) {
                services.push(service);
            }
        }
    }
    
    Ok(services)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_parse_unit_file() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.service");
        
        let content = r#"[Unit]
Description=Test Service
Requires=network.target
After=network.target

[Service]
Type=notify
ExecStart=/usr/bin/test-service
Restart=on-failure

[Install]
WantedBy=multi-user.target
"#;
        
        std::fs::write(&file_path, content).unwrap();
        
        let service = load_service(&file_path).unwrap();
        assert_eq!(service.name, "test");
        assert_eq!(service.unit.description, "Test Service");
        assert_eq!(service.service.exec_start, "/usr/bin/test-service");
    }
}