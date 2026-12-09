//! Migration analysis

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use runit_core::{Error, Result};
use crate::parser::{SystemdUnitParser, ParsedUnit};
use serde::{Serialize, Deserialize};
use tracing::{info, warn};

/// Migration analysis report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisReport {
    /// Total units found
    pub total_units: usize,
    /// Units by type
    pub by_type: HashMap<String, usize>,
    /// Units that can be fully converted
    pub fully_convertible: Vec<String>,
    /// Units with warnings
    pub with_warnings: Vec<UnitWarning>,
    /// Units that cannot be converted
    pub not_convertible: Vec<UnitError>,
    /// Missing features
    pub missing_features: HashSet<String>,
    /// Dependency graph issues
    pub dependency_issues: Vec<DependencyIssue>,
}

/// Unit warning
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitWarning {
    pub unit: String,
    pub warnings: Vec<String>,
}

/// Unit error
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitError {
    pub unit: String,
    pub errors: Vec<String>,
}

/// Dependency issue
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyIssue {
    pub unit: String,
    pub issue: String,
    pub severity: IssueSeverity,
}

/// Issue severity
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IssueSeverity {
    Info,
    Warning,
    Error,
}

/// Migration analyzer
pub struct MigrationAnalyzer {
    known_features: HashSet<String>,
}

impl MigrationAnalyzer {
    /// Create a new analyzer
    pub fn new() -> Self {
        let mut features = HashSet::new();
        features.insert("socket_activation".to_string());
        features.insert("timer_units".to_string());
        features.insert("resource_limits".to_string());
        features.insert("security_namespaces".to_string());
        features.insert("capabilities".to_string());
        features.insert("seccomp".to_string());
        features.insert("selinux".to_string());
        features.insert("apparmor".to_string());
        features.insert("cgroups_v2".to_string());
        features.insert("environment_files".to_string());
        features.insert("exec_pre_post".to_string());
        features.insert("watchdog".to_string());
        features.insert("oom_score".to_string());
        features.insert("io_priority".to_string());
        features.insert("cpu_affinity".to_string());
        features.insert("memory_swap".to_string());
        features.insert("tasks_max".to_string());
        features.insert("private_tmp".to_string());
        features.insert("private_devices".to_string());
        features.insert("protect_system".to_string());
        features.insert("no_new_privileges".to_string());
        features.insert("read_only_paths".to_string());
        features.insert("inaccessible_paths".to_string());
        
        Self {
            known_features: features,
        }
    }

    /// Analyze all units
    pub async fn analyze(&self, parser: &SystemdUnitParser) -> Result<AnalysisReport> {
        let units = parser.list_units().await?;
        let mut report = AnalysisReport {
            total_units: units.len(),
            by_type: HashMap::new(),
            fully_convertible: Vec::new(),
            with_warnings: Vec::new(),
            not_convertible: Vec::new(),
            missing_features: HashSet::new(),
            dependency_issues: Vec::new(),
        };

        for unit_name in units {
            if let Ok(unit) = parser.parse_unit(&unit_name).await {
                *report.by_type.entry(unit.unit_type.clone()).or_insert(0) += 1;
                
                let analysis = self.analyze_unit(&unit);
                
                if analysis.errors.is_empty() && analysis.warnings.is_empty() {
                    report.fully_convertible.push(unit_name);
                } else if analysis.errors.is_empty() {
                    report.with_warnings.push(UnitWarning {
                        unit: unit_name,
                        warnings: analysis.warnings.clone(),
                    });
                    report.missing_features.extend(analysis.missing_features);
                } else {
                    report.not_convertible.push(UnitError {
                        unit: unit_name,
                        errors: analysis.errors.clone(),
                    });
                }
                
                report.dependency_issues.extend(analysis.dependency_issues);
            }
        }

        Ok(report)
    }

    /// Analyze a single unit
    fn analyze_unit(&self, unit: &ParsedUnit) -> UnitAnalysis {
        let mut analysis = UnitAnalysis::default();

        // Check service section
        if let Some(service) = &unit.service {
            self.analyze_service_section(&mut analysis, service);
        }

        // Check socket section
        if let Some(socket) = &unit.socket {
            self.analyze_socket_section(&mut analysis, socket);
        }

        // Check timer section
        if let Some(timer) = &unit.timer {
            self.analyze_timer_section(&mut analysis, timer);
        }

        // Check unit dependencies
        if let Some(install) = &unit.install {
            self.analyze_install_section(&mut analysis, install);
        }

        analysis
    }

    fn analyze_service_section(&self, analysis: &mut UnitAnalysis, service: &crate::parser::ServiceSection) {
        // Check for unsupported features
        if service.exec_start_pre.is_empty() || service.exec_start_post.is_empty() || service.exec_reload.is_some() || service.exec_stop.is_some() || service.exec_stop_post.is_empty() {
            analysis.warnings.push("ExecStartPre/Post, ExecReload, ExecStop not directly supported in runit scripts".to_string());
            analysis.missing_features.insert("exec_pre_post".to_string());
        }

        if service.watchdog_sec.is_some() {
            analysis.warnings.push("WatchdogSec not supported".to_string());
            analysis.missing_features.insert("watchdog".to_string());
        }

        if service.tty_path.is_some() || service.tty_reset.is_some() || service.ttyv_hangup.is_some() || service.ttyv_disallocate.is_some() {
            analysis.warnings.push("TTY settings not directly supported".to_string());
        }

        if service.syslog_identifier.is_some() || service.syslog_facility.is_some() || service.syslog_level.is_some() {
            analysis.warnings.push("Syslog settings handled by svlogd".to_string());
        }

        if service.oom_score_adjust.is_some() {
            analysis.warnings.push("OOMScoreAdjust not directly supported".to_string());
            analysis.missing_features.insert("oom_score".to_string());
        }

        if service.cgroup_ns.is_some() || service.ipc_ns.is_some() || service.mount_ns.is_some() 
            || service.network_ns.is_some() || service.pid_ns.is_some() || service.user_ns.is_some() || service.uts_ns.is_some() {
            analysis.warnings.push("Namespace isolation not directly supported".to_string());
            analysis.missing_features.insert("security_namespaces".to_string());
        }

        if service.protect_system.is_some() || service.protect_home.is_some() 
            || service.protect_kernel_tunables.is_some() || service.protect_kernel_modules.is_some()
            || service.protect_control_groups.is_some() || service.protect_kernel_logs.is_some() {
            analysis.warnings.push("Filesystem protection not directly supported".to_string());
            analysis.missing_features.insert("protect_system".to_string());
        }

        if service.private_tmp == Some(true) {
            analysis.warnings.push("PrivateTmp not directly supported".to_string());
            analysis.missing_features.insert("private_tmp".to_string());
        }

        if service.private_devices == Some(true) {
            analysis.warnings.push("PrivateDevices not directly supported".to_string());
            analysis.missing_features.insert("private_devices".to_string());
        }

        if service.private_network == Some(true) || service.private_users == Some(true) {
            analysis.warnings.push("Network/Users isolation not directly supported".to_string());
        }

        if service.protect_proc.is_some() || service.proc_subset.is_some() {
            analysis.warnings.push("Proc protection not directly supported".to_string());
        }

        if service.protect_clock == Some(true) || service.protect_hostname == Some(true) {
            analysis.warnings.push("Clock/Hostname protection not directly supported".to_string());
        }

        if service.restrict_address_families.is_some() || service.restrict_namespaces == Some(true)
            || service.restrict_realtime == Some(true) || service.restrict_suid_sgid == Some(true)
            || service.remove_ipc == Some(true) || service.private_mounts == Some(true) {
            analysis.warnings.push("Security restrictions not directly supported".to_string());
            analysis.missing_features.insert("security_namespaces".to_string());
        }

        if service.mount_flags.is_some() {
            analysis.warnings.push("MountFlags not directly supported".to_string());
        }

        if !service.read_only_paths.is_empty() || !service.read_write_paths.is_empty() 
            || !service.inaccessible_paths.is_empty() || !service.exec_paths.is_empty() {
            analysis.warnings.push("Path access controls not directly supported".to_string());
            analysis.missing_features.insert("read_only_paths".to_string());
            analysis.missing_features.insert("inaccessible_paths".to_string());
        }

        if service.no_new_privileges == Some(true) {
            analysis.warnings.push("NoNewPrivileges not directly supported".to_string());
            analysis.missing_features.insert("no_new_privileges".to_string());
        }

        if !service.capabilities.is_empty() || !service.capability_bounding_set.is_empty() 
            || !service.ambient_capabilities.is_empty() || !service.secure_bits.is_empty() {
            analysis.warnings.push("Capabilities not directly supported".to_string());
            analysis.missing_features.insert("capabilities".to_string());
        }

        if service.se_linux_context.is_some() {
            analysis.warnings.push("SELinux context not directly supported".to_string());
            analysis.missing_features.insert("selinux".to_string());
        }

        if service.app_armor_profile.is_some() {
            analysis.warnings.push("AppArmor profile not directly supported".to_string());
            analysis.missing_features.insert("apparmor".to_string());
        }

        if !service.system_call_filter.is_empty() || service.system_call_error_number.is_some() 
            || !service.system_call_architectures.is_empty() {
            analysis.warnings.push("Seccomp filters not directly supported".to_string());
            analysis.missing_features.insert("seccomp".to_string());
        }

        if service.restrict_address_families.is_some() || service.restrict_namespaces == Some(true)
            || service.lock_personality == Some(true) || service.memory_deny_write_execute == Some(true)
            || service.restrict_realtime == Some(true) || service.restrict_suid_sgid == Some(true) {
            analysis.warnings.push("Additional security features not directly supported".to_string());
        }

        if service.io_weight.is_some() || service.io_read_bandwidth_max.is_some() 
            || service.io_write_bandwidth_max.is_some() {
            analysis.missing_features.insert("io_priority".to_string());
        }

        if service.cpu_affinity.is_some() {
            analysis.missing_features.insert("cpu_affinity".to_string());
        }

        if service.memory_swap_limit.is_some() {
            analysis.missing_features.insert("memory_swap".to_string());
        }

        if service.tasks_max.is_some() {
            analysis.missing_features.insert("tasks_max".to_string());
        }

        if service.environment_file.is_empty() {
            // OK
        } else {
            analysis.warnings.push("EnvironmentFile needs manual conversion".to_string());
            analysis.missing_features.insert("environment_files".to_string());
        }
    }

    fn analyze_socket_section(&self, analysis: &mut UnitAnalysis, socket: &crate::parser::SocketSection) {
        if !socket.listen_stream.is_empty() || !socket.listen_datagram.is_empty() 
            || !socket.listen_sequential_packet.is_empty() || !socket.listen_fifo.is_empty()
            || !socket.listen_special.is_empty() || !socket.listen_netlink.is_empty()
            || !socket.listen_message_queue.is_empty() || !socket.listen_usb_function.is_empty() {
            analysis.missing_features.insert("socket_activation".to_string());
            analysis.warnings.push("Socket activation requires runit-activator".to_string());
        }

        if socket.socket_mode.is_some() || socket.socket_user.is_some() || socket.socket_group.is_some() {
            analysis.warnings.push("Socket permissions need manual configuration".to_string());
        }

        if socket.remove_on_stop == Some(true) {
            analysis.warnings.push("RemoveOnStop handled by activator".to_string());
        }

        if !socket.symlinks.is_empty() {
            analysis.warnings.push("Symlinks need manual creation".to_string());
        }

        if socket.file_descriptor_name.is_some() {
            analysis.warnings.push("FileDescriptorName not directly supported".to_string());
        }
    }

    fn analyze_timer_section(&self, analysis: &mut UnitAnalysis, timer: &crate::parser::TimerSection) {
        if timer.on_calendar.is_some() || timer.on_active_sec.is_some() 
            || timer.on_boot_sec.is_some() || timer.on_startup_sec.is_some()
            || timer.on_unit_active_sec.is_some() || timer.on_unit_inactive_sec.is_some() {
            analysis.missing_features.insert("timer_units".to_string());
            analysis.warnings.push("Timer units require runit-timer".to_string());
        }

        if timer.accuracy_sec.is_some() || timer.randomized_delay_sec.is_some() {
            analysis.warnings.push("AccuracySec/RandomizedDelaySec not directly supported".to_string());
        }

        if timer.persistent == Some(true) {
            analysis.warnings.push("Persistent timers need manual handling".to_string());
        }

        if timer.wake_system == Some(true) {
            analysis.warnings.push("WakeSystem not supported".to_string());
        }
    }

    fn analyze_install_section(&self, analysis: &mut UnitAnalysis, install: &crate::parser::InstallSection) {
        if !install.also.is_empty() {
            analysis.warnings.push("Also directive not directly supported".to_string());
        }
    }
}

/// Internal analysis result
#[derive(Debug, Clone, Default)]
struct UnitAnalysis {
    warnings: Vec<String>,
    errors: Vec<String>,
    missing_features: HashSet<String>,
    dependency_issues: Vec<DependencyIssue>,
}

impl Default for MigrationAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_analyzer() {
        let dir = tempdir().unwrap();
        let unit_file = dir.path().join("test.service");
        
        let content = r#"
[Unit]
Description=Test Service

[Service]
ExecStart=/usr/bin/test-daemon
PrivateTmp=true
NoNewPrivileges=true
CapabilityBoundingSet=CAP_NET_BIND_SERVICE

[Install]
WantedBy=multi-user.target
"#;
        
        tokio::fs::write(&unit_file, content).await.unwrap();
        
        let parser = SystemdUnitParser::new(vec![dir.path().to_path_buf()]);
        let analyzer = MigrationAnalyzer::new();
        
        let report = analyzer.analyze(&parser).await.unwrap();
        
        assert_eq!(report.total_units, 1);
        assert!(!report.with_warnings.is_empty());
        assert!(report.missing_features.contains("private_tmp"));
        assert!(report.missing_features.contains("no_new_privileges"));
        assert!(report.missing_features.contains("capabilities"));
    }
}