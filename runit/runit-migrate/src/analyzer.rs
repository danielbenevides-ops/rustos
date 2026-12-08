//! Migration analyzer

use crate::{MigrationAnalyzer, MigrationReport, ServiceMigrationInfo, ServiceMapping, CompatibilityLevel, MigrationFeature};
use crate::parser::{SystemdUnit, UnitType};
use std::collections::HashMap;
use tracing::{debug, info};

impl MigrationAnalyzer {
    pub fn new() -> Self {
        let mut mappings = HashMap::new();
        
        // Common service mappings
        let common_services = [
            ("network.service", "network", "Network initialization"),
            ("sshd.service", "sshd", "SSH daemon"),
            ("nginx.service", "nginx", "Web server"),
            ("apache2.service", "apache", "Web server"),
            ("postgresql.service", "postgresql", "Database"),
            ("mysql.service", "mysql", "Database"),
            ("redis.service", "redis", "Cache"),
            ("docker.service", "docker", "Container runtime"),
            ("containerd.service", "containerd", "Container runtime"),
            ("kubelet.service", "kubelet", "Kubernetes agent"),
            ("systemd-resolved.service", "resolved", "DNS resolver"),
            ("systemd-timesyncd.service", "timesyncd", "Time sync"),
            ("cron.service", "cron", "Cron daemon"),
            ("rsyslog.service", "rsyslog", "Syslog daemon"),
            ("dbus.service", "dbus", "Message bus"),
        ];
        
        for (sysd, runit, notes) in common_services {
            mappings.insert(sysd.to_string(), ServiceMapping {
                systemd_name: sysd.to_string(),
                runit_name: runit.to_string(),
                compatibility: CompatibilityLevel::Full,
                notes: notes.to_string(),
            });
        }
        
        Self {
            service_mappings: mappings,
        }
    }

    pub fn analyze(&self, units: &[SystemdUnit]) -> MigrationReport {
        let mut report = MigrationReport::default();
        
        for unit in units {
            let mapping = self.service_mappings.get(&unit.name);
            let compatibility = mapping.map(|m| m.compatibility).unwrap_or(CompatibilityLevel::Unknown);
            
            report.services.push(ServiceMigrationInfo {
                systemd_name: unit.name.clone(),
                unit_type: unit.unit_type,
                suggested_runit_name: mapping.map(|m| m.runit_name.clone()).unwrap_or_else(|| 
                    unit.name.trim_end_matches(".service").trim_end_matches(".socket").trim_end_matches(".timer").to_string()
                ),
                compatibility,
                features: self.analyze_features(unit),
                notes: mapping.map(|m| m.notes.clone()).unwrap_or_default(),
            });
        }
        
        report.total_units = units.len();
        report.full_compatible = report.services.iter().filter(|s| s.compatibility == CompatibilityLevel::Full).count();
        report.partial_compatible = report.services.iter().filter(|s| s.compatibility == CompatibilityLevel::Partial).count();
        report.manual_required = report.services.iter().filter(|s| s.compatibility == CompatibilityLevel::Manual).count();
        
        report
    }

    fn analyze_features(&self, unit: &SystemdUnit) -> Vec<MigrationFeature> {
        let mut features = Vec::new();
        
        if let Some(service_section) = unit.sections.get("Service") {
            if service_section.contains_key("ExecStart") {
                features.push(MigrationFeature::ExecStart);
            }
            if service_section.contains_key("Restart") {
                features.push(MigrationFeature::RestartPolicy);
            }
            if service_section.contains_key("User") || service_section.contains_key("Group") {
                features.push(MigrationFeature::UserGroup);
            }
            if service_section.entries.keys().any(|k| k.starts_with("Limit")) {
                features.push(MigrationFeature::ResourceLimits);
            }
            if service_section.contains_key("WatchdogSec") {
                features.push(MigrationFeature::HealthCheck);
            }
            if service_section.contains_key("Type") {
                if let Some(t) = service_section.get("Type") {
                    if t == "notify" {
                        features.push(MigrationFeature::NotifySystemd);
                    }
                }
            }
            if service_section.entries.keys().any(|k| k.starts_with("Capability")) {
                features.push(MigrationFeature::Capabilities);
            }
            if service_section.entries.keys().any(|k| k.contains("Namespace")) {
                features.push(MigrationFeature::Namespaces);
            }
            if service_section.entries.keys().any(|k| k.starts_with("CGroup") || k.starts_with("CPU") || k.starts_with("Memory") || k.starts_with("IO")) {
                features.push(MigrationFeature::Cgroups);
            }
        }
        
        if unit.sections.contains_key("Socket") {
            features.push(MigrationFeature::SocketActivation);
        }
        
        if unit.sections.contains_key("Timer") {
            features.push(MigrationFeature::Timer);
        }
        
        if unit.sections.get("Unit").map(|s| s.entries.keys().any(|k| k.starts_with("After") || k.starts_with("Before") || k.starts_with("Requires") || k.starts_with("Wants") || k.starts_with("Conflicts"))).unwrap_or(false) {
            features.push(MigrationFeature::Dependencies);
        }
        
        if unit.sections.get("Unit").map(|s| s.entries.keys().any(|k| k.starts_with("Condition"))).unwrap_or(false) {
            features.push(MigrationFeature::Conditions);
        }
        
        features
    }
}