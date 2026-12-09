//! Systemd unit parser

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::fs;
use serde::{Deserialize, Serialize};
use runit_core::{Error, Result};
use tracing::{debug, warn};
use walkdir::WalkDir;

/// Parsed systemd unit
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedUnit {
    /// Unit name
    pub name: String,
    /// Unit type (service, socket, timer, etc.)
    pub unit_type: String,
    /// Description
    pub description: Option<String>,
    /// Documentation
    pub documentation: Option<String>,
    /// [Unit] section
    pub unit: UnitSection,
    /// [Service] section
    pub service: Option<ServiceSection>,
    /// [Socket] section
    pub socket: Option<SocketSection>,
    /// [Timer] section
    pub timer: Option<TimerSection>,
    /// [Install] section
    pub install: Option<InstallSection>,
    /// Raw content
    pub raw: String,
    /// Source file path
    pub path: PathBuf,
}

/// [Unit] section
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UnitSection {
    pub description: Option<String>,
    pub documentation: Option<String>,
    pub requires: Vec<String>,
    pub requisite: Vec<String>,
    pub wants: Vec<String>,
    pub binds_to: Vec<String>,
    pub part_of: Vec<String>,
    pub conflicts: Vec<String>,
    pub before: Vec<String>,
    pub after: Vec<String>,
    pub on_failure: Vec<String>,
    pub propagates_reload_to: Vec<String>,
    pub reload_propagated_from: Vec<String>,
    pub joins_namespace_of: Vec<String>,
    pub requires_mounts_for: Vec<String>,
    pub condition: HashMap<String, String>,
    pub assert: HashMap<String, String>,
}

/// [Service] section
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ServiceSection {
    pub exec_start: Option<String>,
    pub exec_start_pre: Vec<String>,
    pub exec_start_post: Vec<String>,
    pub exec_reload: Option<String>,
    pub exec_stop: Option<String>,
    pub exec_stop_post: Vec<String>,
    pub restart: Option<String>,
    pub restart_sec: Option<String>,
    pub timeout_start_sec: Option<String>,
    pub timeout_stop_sec: Option<String>,
    pub timeout_sec: Option<String>,
    pub watchdog_sec: Option<String>,
    pub user: Option<String>,
    pub group: Option<String>,
    pub supplementary_groups: Vec<String>,
    pub working_directory: Option<String>,
    pub root_directory: Option<String>,
    pub environment: HashMap<String, String>,
    pub environment_file: Vec<String>,
    pub umask: Option<String>,
    pub limit_cpu: Option<String>,
    pub limit_fsize: Option<String>,
    pub limit_data: Option<String>,
    pub limit_stack: Option<String>,
    pub limit_core: Option<String>,
    pub limit_rss: Option<String>,
    pub limit_nofile: Option<String>,
    pub limit_as: Option<String>,
    pub limit_nproc: Option<String>,
    pub limit_memlock: Option<String>,
    pub limit_locks: Option<String>,
    pub limit_sigpending: Option<String>,
    pub limit_msgqueue: Option<String>,
    pub limit_nice: Option<String>,
    pub limit_rtprio: Option<String>,
    pub limit_rttime: Option<String>,
    pub cpus: Option<String>,
    pub cpu_affinity: Option<String>,
    pub cpu_quota: Option<String>,
    pub cpu_shares: Option<String>,
    pub memory_limit: Option<String>,
    pub memory_swap_limit: Option<String>,
    pub tasks_max: Option<String>,
    pub io_weight: Option<String>,
    pub io_read_bandwidth_max: Option<String>,
    pub io_write_bandwidth_max: Option<String>,
    pub standard_input: Option<String>,
    pub standard_output: Option<String>,
    pub standard_error: Option<String>,
    pub tty_path: Option<String>,
    pub tty_reset: Option<bool>,
    pub ttyv_hangup: Option<bool>,
    pub ttyv_disallocate: Option<bool>,
    pub syslog_identifier: Option<String>,
    pub syslog_facility: Option<String>,
    pub syslog_level: Option<String>,
    pub log_level_max: Option<String>,
    pub log_rate_limit_interval_sec: Option<String>,
    pub log_rate_limit_burst: Option<String>,
    pub oom_score_adjust: Option<String>,
    pub nice: Option<String>,
    pub cgroup_ns: Option<String>,
    pub ipc_ns: Option<String>,
    pub mount_ns: Option<String>,
    pub network_ns: Option<String>,
    pub pid_ns: Option<String>,
    pub user_ns: Option<String>,
    pub uts_ns: Option<String>,
    pub protect_system: Option<String>,
    pub protect_home: Option<String>,
    pub protect_kernel_tunables: Option<bool>,
    pub protect_kernel_modules: Option<bool>,
    pub protect_control_groups: Option<bool>,
    pub protect_kernel_logs: Option<bool>,
    pub private_tmp: Option<bool>,
    pub private_devices: Option<bool>,
    pub private_network: Option<bool>,
    pub private_users: Option<bool>,
    pub protect_proc: Option<String>,
    pub proc_subset: Option<String>,
    pub protect_clock: Option<bool>,
    pub protect_hostname: Option<bool>,
    pub protect_kernel_tunables: Option<bool>,
    pub protect_kernel_modules: Option<bool>,
    pub protect_control_groups: Option<bool>,
    pub protect_kernel_logs: Option<bool>,
    pub restrict_address_families: Option<String>,
    pub restrict_namespaces: Option<bool>,
    pub restrict_realtime: Option<bool>,
    pub restrict_suid_sgid: Option<bool>,
    pub remove_ipc: Option<bool>,
    pub private_mounts: Option<bool>,
    pub mount_flags: Option<String>,
    pub read_only_paths: Vec<String>,
    pub read_write_paths: Vec<String>,
    pub inaccessible_paths: Vec<String>,
    pub exec_paths: Vec<String>,
    pub no_new_privileges: Option<bool>,
    pub capabilities: Vec<String>,
    pub capability_bounding_set: Vec<String>,
    pub ambient_capabilities: Vec<String>,
    pub secure_bits: Vec<String>,
    pub se_linux_context: Option<String>,
    pub app_armor_profile: Option<String>,
    pub system_call_filter: Vec<String>,
    pub system_call_error_number: Option<String>,
    pub system_call_architectures: Vec<String>,
    pub restrict_address_families: Option<String>,
    pub restrict_namespaces: Option<bool>,
    pub lock_personality: Option<bool>,
    pub memory_deny_write_execute: Option<bool>,
    pub restrict_realtime: Option<bool>,
    pub restrict_suid_sgid: Option<bool>,
    pub remove_ipc: Option<bool>,
    pub private_mounts: Option<bool>,
    pub mount_flags: Option<String>,
    pub read_only_paths: Vec<String>,
    pub read_write_paths: Vec<String>,
    pub inaccessible_paths: Vec<String>,
    pub exec_paths: Vec<String>,
}

/// [Socket] section
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SocketSection {
    pub listen_stream: Vec<String>,
    pub listen_datagram: Vec<String>,
    pub listen_sequential_packet: Vec<String>,
    pub listen_fifo: Vec<String>,
    pub listen_special: Vec<String>,
    pub listen_netlink: Vec<String>,
    pub listen_message_queue: Vec<String>,
    pub listen_usb_function: Vec<String>,
    pub socket_protocol: Option<String>,
    pub bind_i_pv6_only: Option<String>,
    pub backlog: Option<String>,
    pub bind_to_device: Option<String>,
    pub socket_user: Option<String>,
    pub socket_group: Option<String>,
    pub socket_mode: Option<String>,
    pub service: Option<String>,
    pub remove_on_stop: Option<bool>,
    pub symlinks: Vec<String>,
    pub file_descriptor_name: Option<String>,
}

/// [Timer] section
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TimerSection {
    pub on_active_sec: Option<String>,
    pub on_boot_sec: Option<String>,
    pub on_startup_sec: Option<String>,
    pub on_unit_active_sec: Option<String>,
    pub on_unit_inactive_sec: Option<String>,
    pub on_calendar: Option<String>,
    pub on_clock_change: Option<bool>,
    pub on_timezone_change: Option<bool>,
    pub accuracy_sec: Option<String>,
    pub randomized_delay_sec: Option<String>,
    pub persistent: Option<bool>,
    pub wake_system: Option<bool>,
    pub unit: Option<String>,
}

/// [Install] section
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstallSection {
    pub wanted_by: Vec<String>,
    pub required_by: Vec<String>,
    pub also: Vec<String>,
    pub alias: Vec<String>,
}

/// Systemd unit parser
pub struct SystemdUnitParser {
    unit_dirs: Vec<PathBuf>,
    cache: std::sync::Mutex<std::collections::HashMap<String, ParsedUnit>>,
}

impl SystemdUnitParser {
    /// Create a new parser
    pub fn new(unit_dirs: Vec<PathBuf>) -> Self {
        Self {
            unit_dirs,
            cache: std::sync::Mutex::new(std::collections::HashMap::new()),
        }
    }

    /// Parse a unit file
    pub async fn parse_unit(&self, name: &str) -> Result<ParsedUnit> {
        // Check cache
        if let Some(cached) = self.cache.lock().unwrap().get(name) {
            return Ok(cached.clone());
        }

        // Find unit file
        let path = self.find_unit(name).await?;
        let content = fs::read_to_string(&path).await?;

        let unit = self.parse_content(name, &content, &path)?;

        // Cache it
        self.cache.lock().unwrap().insert(name.to_string(), unit.clone());

        Ok(unit)
    }

    /// Find unit file
    async fn find_unit(&self, name: &str) -> Result<PathBuf> {
        for dir in &self.unit_dirs {
            let path = dir.join(name);
            if path.exists() {
                return Ok(path);
            }
            
            // Try with .service extension
            let path = dir.join(format!("{}.service", name));
            if path.exists() {
                return Ok(path);
            }
        }

        Err(Error::ServiceNotFound(format!("Unit {} not found", name)))
    }

    /// Parse unit content
    fn parse_content(&self, name: &str, content: &str, path: &Path) -> Result<ParsedUnit> {
        let mut unit = ParsedUnit {
            name: name.to_string(),
            unit_type: Self::detect_type(name),
            description: None,
            documentation: None,
            unit: UnitSection::default(),
            service: None,
            socket: None,
            timer: None,
            install: None,
            raw: content.to_string(),
            path: path.to_path_buf(),
        };

        let mut current_section = "";
        let mut service_section = ServiceSection::default();
        let mut socket_section = SocketSection::default();
        let mut timer_section = TimerSection::default();
        let mut install_section = InstallSection::default();
        let mut unit_section = UnitSection::default();
        let mut in_service = false;
        let mut in_socket = false;
        let mut in_timer = false;
        let mut in_install = false;

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if line.starts_with('[') && line.ends_with(']') {
                current_section = &line[1..line.len()-1];
                in_service = current_section == "Service";
                in_socket = current_section == "Socket";
                in_timer = current_section == "Timer";
                in_install = current_section == "Install";
                continue;
            }

            if let Some(eq_pos) = line.find('=') {
                let key = line[..eq_pos].trim();
                let value = line[eq_pos+1..].trim();

                if in_service {
                    Self::parse_service_key(&mut service_section, key, value);
                } else if in_socket {
                    Self::parse_socket_key(&mut socket_section, key, value);
                } else if in_timer {
                    Self::parse_timer_key(&mut timer_section, key, value);
                } else if in_install {
                    Self::parse_install_key(&mut install_section, key, value);
                } else if current_section == "Unit" {
                    Self::parse_unit_key(&mut unit_section, key, value);
                }
            }
        }

        unit.unit = unit_section;
        
        // Only set sections if they have content
        if service_section.exec_start.is_some() || !service_section.environment.is_empty() {
            unit.service = Some(service_section);
        }
        if !socket_section.listen_stream.is_empty() || !socket_section.listen_datagram.is_empty() {
            unit.socket = Some(socket_section);
        }
        if timer_section.on_calendar.is_some() || timer_section.on_active_sec.is_some() {
            unit.timer = Some(timer_section);
        }
        if !install_section.wanted_by.is_empty() || !install_section.required_by.is_empty() {
            unit.install = Some(install_section);
        }

        // Extract description from unit section
        unit.description = unit.unit.description.clone();
        unit.documentation = unit.unit.documentation.clone();

        Ok(unit)
    }

    fn detect_type(name: &str) -> String {
        if name.ends_with(".service") { "service".to_string() }
        else if name.ends_with(".socket") { "socket".to_string() }
        else if name.ends_with(".timer") { "timer".to_string() }
        else if name.ends_with(".target") { "target".to_string() }
        else if name.ends_with(".mount") { "mount".to_string() }
        else if name.ends_with(".automount") { "automount".to_string() }
        else if name.ends_with(".swap") { "swap".to_string() }
        else if name.ends_with(".path") { "path".to_string() }
        else if name.ends_with(".slice") { "slice".to_string() }
        else if name.ends_with(".scope") { "scope".to_string() }
        else { "unknown".to_string() }
    }

    fn parse_unit_key(section: &mut UnitSection, key: &str, value: &str) {
        match key {
            "Description" => section.description = Some(value.to_string()),
            "Documentation" => section.documentation = Some(value.to_string()),
            "Requires" => section.requires = Self::parse_list(value),
            "Requisite" => section.requisite = Self::parse_list(value),
            "Wants" => section.wants = Self::parse_list(value),
            "BindsTo" => section.binds_to = Self::parse_list(value),
            "PartOf" => section.part_of = Self::parse_list(value),
            "Conflicts" => section.conflicts = Self::parse_list(value),
            "Before" => section.before = Self::parse_list(value),
            "After" => section.after = Self::parse_list(value),
            "OnFailure" => section.on_failure = Self::parse_list(value),
            "PropagatesReloadTo" => section.propagates_reload_to = Self::parse_list(value),
            "ReloadPropagatedFrom" => section.reload_propagated_from = Self::parse_list(value),
            "JoinsNamespaceOf" => section.joins_namespace_of = Self::parse_list(value),
            "RequiresMountsFor" => section.requires_mounts_for = Self::parse_list(value),
            k if k.starts_with("Condition") => { section.condition.insert(k.to_string(), value.to_string()); },
            k if k.starts_with("Assert") => { section.assert.insert(k.to_string(), value.to_string()); },
            _ => {}
        }
    }

    fn parse_service_key(section: &mut ServiceSection, key: &str, value: &str) {
        match key {
            "ExecStart" => section.exec_start = Some(value.to_string()),
            "ExecStartPre" => section.exec_start_pre.push(value.to_string()),
            "ExecStartPost" => section.exec_start_post.push(value.to_string()),
            "ExecReload" => section.exec_reload = Some(value.to_string()),
            "ExecStop" => section.exec_stop = Some(value.to_string()),
            "ExecStopPost" => section.exec_stop_post.push(value.to_string()),
            "Restart" => section.restart = Some(value.to_string()),
            "RestartSec" => section.restart_sec = Some(value.to_string()),
            "TimeoutStartSec" => section.timeout_start_sec = Some(value.to_string()),
            "TimeoutStopSec" => section.timeout_stop_sec = Some(value.to_string()),
            "TimeoutSec" => section.timeout_sec = Some(value.to_string()),
            "WatchdogSec" => section.watchdog_sec = Some(value.to_string()),
            "User" => section.user = Some(value.to_string()),
            "Group" => section.group = Some(value.to_string()),
            "SupplementaryGroups" => section.supplementary_groups = Self::parse_list(value),
            "WorkingDirectory" => section.working_directory = Some(value.to_string()),
            "RootDirectory" => section.root_directory = Some(value.to_string()),
            "Environment" => {
                for pair in value.split_whitespace() {
                    if let Some(eq) = pair.find('=') {
                        section.environment.insert(pair[..eq].to_string(), pair[eq+1..].to_string());
                    }
                }
            }
            "EnvironmentFile" => section.environment_file.push(value.to_string()),
            "UMask" => section.umask = Some(value.to_string()),
            "LimitCPU" => section.limit_cpu = Some(value.to_string()),
            "LimitFSIZE" => section.limit_fsize = Some(value.to_string()),
            "LimitDATA" => section.limit_data = Some(value.to_string()),
            "LimitSTACK" => section.limit_stack = Some(value.to_string()),
            "LimitCORE" => section.limit_core = Some(value.to_string()),
            "LimitRSS" => section.limit_rss = Some(value.to_string()),
            "LimitNOFILE" => section.limit_nofile = Some(value.to_string()),
            "LimitAS" => section.limit_as = Some(value.to_string()),
            "LimitNPROC" => section.limit_nproc = Some(value.to_string()),
            "LimitMEMLOCK" => section.limit_memlock = Some(value.to_string()),
            "LimitLOCKS" => section.limit_locks = Some(value.to_string()),
            "LimitSIGPENDING" => section.limit_sigpending = Some(value.to_string()),
            "LimitMSGQUEUE" => section.limit_msgqueue = Some(value.to_string()),
            "LimitNICE" => section.limit_nice = Some(value.to_string()),
            "LimitRTPRIO" => section.limit_rtprio = Some(value.to_string()),
            "LimitRTTIME" => section.limit_rttime = Some(value.to_string()),
            "CPUs" => section.cpus = Some(value.to_string()),
            "CPUAffinity" => section.cpu_affinity = Some(value.to_string()),
            "CPUQuota" => section.cpu_quota = Some(value.to_string()),
            "CPUShares" => section.cpu_shares = Some(value.to_string()),
            "MemoryLimit" => section.memory_limit = Some(value.to_string()),
            "MemorySwapLimit" => section.memory_swap_limit = Some(value.to_string()),
            "TasksMax" => section.tasks_max = Some(value.to_string()),
            "IOWeight" => section.io_weight = Some(value.to_string()),
            "IOReadBandwidthMax" => section.io_read_bandwidth_max = Some(value.to_string()),
            "IOWriteBandwidthMax" => section.io_write_bandwidth_max = Some(value.to_string()),
            "StandardInput" => section.standard_input = Some(value.to_string()),
            "StandardOutput" => section.standard_output = Some(value.to_string()),
            "StandardError" => section.standard_error = Some(value.to_string()),
            "TTYPath" => section.tty_path = Some(value.to_string()),
            "TTYReset" => section.tty_reset = Some(value.parse().unwrap_or(false)),
            "TTYVHangup" => section.ttyv_hangup = Some(value.parse().unwrap_or(false)),
            "TTYVDisallocate" => section.ttyv_disallocate = Some(value.parse().unwrap_or(false)),
            "SyslogIdentifier" => section.syslog_identifier = Some(value.to_string()),
            "SyslogFacility" => section.syslog_facility = Some(value.to_string()),
            "SyslogLevel" => section.syslog_level = Some(value.to_string()),
            "LogLevelMax" => section.log_level_max = Some(value.to_string()),
            "LogRateLimitIntervalSec" => section.log_rate_limit_interval_sec = Some(value.to_string()),
            "LogRateLimitBurst" => section.log_rate_limit_burst = Some(value.to_string()),
            "OOMScoreAdjust" => section.oom_score_adjust = Some(value.to_string()),
            "Nice" => section.nice = Some(value.to_string()),
            "ProtectSystem" => section.protect_system = Some(value.to_string()),
            "ProtectHome" => section.protect_home = Some(value.to_string()),
            "NoNewPrivileges" => section.no_new_privileges = Some(value.parse().unwrap_or(false)),
            "CapabilityBoundingSet" => section.capability_bounding_set = Self::parse_list(value),
            "AmbientCapabilities" => section.ambient_capabilities = Self::parse_list(value),
            "SecureBits" => section.secure_bits = Self::parse_list(value),
            "SELinuxContext" => section.se_linux_context = Some(value.to_string()),
            "AppArmorProfile" => section.app_armor_profile = Some(value.to_string()),
            "SystemCallFilter" => section.system_call_filter = Self::parse_list(value),
            "SystemCallErrorNumber" => section.system_call_error_number = Some(value.to_string()),
            "SystemCallArchitectures" => section.system_call_architectures = Self::parse_list(value),
            "RestrictAddressFamilies" => section.restrict_address_families = Some(value.to_string()),
            "RestrictNamespaces" => section.restrict_namespaces = Some(value.parse().unwrap_or(false)),
            "RestrictRealtime" => section.restrict_realtime = Some(value.parse().unwrap_or(false)),
            "RestrictSUIDSGID" => section.restrict_suid_sgid = Some(value.parse().unwrap_or(false)),
            "RemoveIPC" => section.remove_ipc = Some(value.parse().unwrap_or(false)),
            "PrivateMounts" => section.private_mounts = Some(value.parse().unwrap_or(false)),
            "MountFlags" => section.mount_flags = Some(value.to_string()),
            "ReadOnlyPaths" => section.read_only_paths = Self::parse_list(value),
            "ReadWritePaths" => section.read_write_paths = Self::parse_list(value),
            "InaccessiblePaths" => section.inaccessible_paths = Self::parse_list(value),
            "ExecPaths" => section.exec_paths = Self::parse_list(value),
            _ => {}
        }
    }

    fn parse_socket_key(section: &mut SocketSection, key: &str, value: &str) {
        match key {
            "ListenStream" => section.listen_stream.push(value.to_string()),
            "ListenDatagram" => section.listen_datagram.push(value.to_string()),
            "ListenSequentialPacket" => section.listen_sequential_packet.push(value.to_string()),
            "ListenFIFO" => section.listen_fifo.push(value.to_string()),
            "ListenSpecial" => section.listen_special.push(value.to_string()),
            "ListenNetlink" => section.listen_netlink.push(value.to_string()),
            "ListenMessageQueue" => section.listen_message_queue.push(value.to_string()),
            "ListenUSBFunction" => section.listen_usb_function.push(value.to_string()),
            "SocketProtocol" => section.socket_protocol = Some(value.to_string()),
            "BindIPv6Only" => section.bind_i_pv6_only = Some(value.to_string()),
            "Backlog" => section.backlog = Some(value.to_string()),
            "BindToDevice" => section.bind_to_device = Some(value.to_string()),
            "SocketUser" => section.socket_user = Some(value.to_string()),
            "SocketGroup" => section.socket_group = Some(value.to_string()),
            "SocketMode" => section.socket_mode = Some(value.to_string()),
            "Service" => section.service = Some(value.to_string()),
            "RemoveOnStop" => section.remove_on_stop = Some(value.parse().unwrap_or(false)),
            "Symlinks" => section.symlinks = Self::parse_list(value),
            "FileDescriptorName" => section.file_descriptor_name = Some(value.to_string()),
            _ => {}
        }
    }

    fn parse_timer_key(section: &mut TimerSection, key: &str, value: &str) {
        match key {
            "OnActiveSec" => section.on_active_sec = Some(value.to_string()),
            "OnBootSec" => section.on_boot_sec = Some(value.to_string()),
            "OnStartupSec" => section.on_startup_sec = Some(value.to_string()),
            "OnUnitActiveSec" => section.on_unit_active_sec = Some(value.to_string()),
            "OnUnitInactiveSec" => section.on_unit_inactive_sec = Some(value.to_string()),
            "OnCalendar" => section.on_calendar = Some(value.to_string()),
            "OnClockChange" => section.on_clock_change = Some(value.parse().unwrap_or(false)),
            "OnTimezoneChange" => section.on_timezone_change = Some(value.parse().unwrap_or(false)),
            "AccuracySec" => section.accuracy_sec = Some(value.to_string()),
            "RandomizedDelaySec" => section.randomized_delay_sec = Some(value.to_string()),
            "Persistent" => section.persistent = Some(value.parse().unwrap_or(false)),
            "WakeSystem" => section.wake_system = Some(value.parse().unwrap_or(false)),
            "Unit" => section.unit = Some(value.to_string()),
            _ => {}
        }
    }

    fn parse_install_key(section: &mut InstallSection, key: &str, value: &str) {
        match key {
            "WantedBy" => section.wanted_by = Self::parse_list(value),
            "RequiredBy" => section.required_by = Self::parse_list(value),
            "Also" => section.also = Self::parse_list(value),
            "Alias" => section.alias = Self::parse_list(value),
            _ => {}
        }
    }

    fn parse_list(value: &str) -> Vec<String> {
        value.split_whitespace()
            .map(|s| s.to_string())
            .collect()
    }

    /// List all available units
    pub async fn list_units(&self) -> Result<Vec<String>> {
        let mut units = Vec::new();
        
        for dir in &self.unit_dirs {
            if dir.exists() {
                for entry in WalkDir::new(dir).max_depth(1) {
                    let entry = entry?;
                    if entry.file_type().is_file() {
                        if let Some(name) = entry.file_name().to_str() {
                            if name.ends_with(".service") || name.ends_with(".socket") || name.ends_with(".timer") {
                                units.push(name.to_string());
                            }
                        }
                    }
                }
            }
        }
        
        units.sort();
        units.dedup();
        Ok(units)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_parser() {
        let dir = tempdir().unwrap();
        let unit_file = dir.path().join("test.service");
        
        let content = r#"
[Unit]
Description=Test Service
After=network.target
Requires=network.target

[Service]
Type=simple
ExecStart=/usr/bin/test-daemon
Restart=on-failure
RestartSec=5
User=testuser
Environment=VAR1=value1 VAR2=value2

[Install]
WantedBy=multi-user.target
"#;
        
        tokio::fs::write(&unit_file, content).await.unwrap();
        
        let parser = SystemdUnitParser::new(vec![dir.path().to_path_buf()]);
        let unit = parser.parse_unit("test.service").await.unwrap();
        
        assert_eq!(unit.name, "test.service");
        assert_eq!(unit.unit_type, "service");
        assert_eq!(unit.description, Some("Test Service".to_string()));
        assert!(unit.service.is_some());
        
        let service = unit.service.unwrap();
        assert_eq!(service.exec_start, Some("/usr/bin/test-daemon".to_string()));
        assert_eq!(service.restart, Some("on-failure".to_string()));
        assert_eq!(service.user, Some("testuser".to_string()));
        assert_eq!(service.environment.get("VAR1"), Some(&"value1".to_string()));
    }
}