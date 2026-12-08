//! Service migration from systemd to runit

pub mod parser;
pub mod converter;
pub mod analyzer;

pub use parser::{SystemdUnit, UnitType, UnitSection, UnitParser};
pub use converter::{SystemdToRunit, ConversionResult, ConversionOptions};
pub use analyzer::{MigrationAnalyzer, MigrationReport, ServiceMapping};

use runit_core::{Error, Result, Service, ServiceType, RunScript, FinishScript, ResourceLimits, RestartPolicy, HealthCheck, Condition, NotifyType, StdioConfig};
use runit_template::ServiceTemplate;
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::Arc;
use tracing::{debug, info, warn};
use regex::Regex;

/// Systemd to runit migration tool
pub struct MigrationTool {
    /// Systemd unit directories
    systemd_dirs: Vec<PathBuf>,
    /// Output directory for runit services
    output_dir: PathBuf,
    /// Conversion options
    options: ConversionOptions,
    /// Parser
    parser: UnitParser,
    /// Converter
    converter: SystemdToRunit,
    /// Analyzer
    analyzer: MigrationAnalyzer,
}

impl MigrationTool {
    /// Create a new migration tool
    pub fn new(systemd_dirs: Vec<PathBuf>, output_dir: PathBuf, options: ConversionOptions) -> Self {
        Self {
            systemd_dirs,
            output_dir,
            options,
            parser: UnitParser::new(),
            converter: SystemdToRunit::new(options.clone()),
            analyzer: MigrationAnalyzer::new(),
        }
    }

    /// Scan systemd units
    pub fn scan_units(&self) -> Result<Vec<SystemdUnit>> {
        let mut units = Vec::new();
        
        for dir in &self.systemd_dirs {
            if !dir.exists() {
                continue;
            }
            
            for entry in std::fs::read_dir(dir)? {
                let entry = entry?;
                let path = entry.path();
                
                if path.extension().map_or(false, |e| e == "service" || e == "socket" || e == "timer" || e == "target") {
                    if let Ok(unit) = self.parser.parse_file(&path) {
                        units.push(unit);
                    }
                }
            }
        }
        
        Ok(units)
    }

    /// Analyze migration
    pub fn analyze(&self, units: &[SystemdUnit]) -> MigrationReport {
        self.analyzer.analyze(units)
    }

    /// Convert units to runit services
    pub fn convert(&self, units: &[SystemdUnit]) -> Result<ConversionResult> {
        self.converter.convert(units, &self.output_dir)
    }

    /// Generate service templates for parameterized units
    pub fn generate_templates(&self, units: &[SystemdUnit]) -> Result<Vec<ServiceTemplate>> {
        self.converter.generate_templates(units)
    }

    /// Migrate a single unit file
    pub fn migrate_file(&self, unit_path: &Path) -> Result<Service> {
        let unit = self.parser.parse_file(unit_path)?;
        let service = self.converter.convert_unit(&unit)?;
        Ok(service)
    }
}

/// Conversion options
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ConversionOptions {
    /// Output directory
    pub output_dir: PathBuf,
    /// Create templates for parameterized services
    pub create_templates: bool,
    /// Preserve systemd-specific features as comments
    pub preserve_comments: bool,
    /// Convert socket activation
    pub convert_sockets: bool,
    /// Convert timers
    pub convert_timers: bool,
    /// Convert resource limits
    pub convert_limits: bool,
    /// Convert health checks
    pub convert_health: bool,
    /// Default restart policy
    pub default_restart: RestartPolicy,
    /// Override service directory
    pub service_dir_override: Option<PathBuf>,
    /// User for services
    pub default_user: Option<String>,
    /// Group for services
    pub default_group: Option<String>,
}

impl Default for ConversionOptions {
    fn default() -> Self {
        Self {
            output_dir: PathBuf::from("/etc/runit/sv"),
            create_templates: true,
            preserve_comments: true,
            convert_sockets: true,
            convert_timers: true,
            convert_limits: true,
            convert_health: true,
            default_restart: RestartPolicy::OnFailure,
            service_dir_override: None,
            default_user: None,
            default_group: None,
        }
    }
}

/// Conversion result
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ConversionResult {
    /// Converted services
    pub services: Vec<Service>,
    /// Generated templates
    pub templates: Vec<ServiceTemplate>,
    /// Warnings
    pub warnings: Vec<String>,
    /// Errors
    pub errors: Vec<String>,
    /// Unmapped units
    pub unmapped: Vec<String>,
}

impl ConversionResult {
    pub fn new() -> Self {
        Self {
            services: Vec::new(),
            templates: Vec::new(),
            warnings: Vec::new(),
            errors: Vec::new(),
            unmapped: Vec::new(),
        }
    }
}

/// Systemd to runit converter
pub struct SystemdToRunit {
    options: ConversionOptions,
}

impl SystemdToRunit {
    pub fn new(options: ConversionOptions) -> Self {
        Self { options }
    }

    pub fn convert(&self, units: &[SystemdUnit], output_dir: &Path) -> Result<ConversionResult> {
        let mut result = ConversionResult::new();
        
        for unit in units {
            match self.convert_unit(unit) {
                Ok(service) => {
                    result.services.push(service);
                }
                Err(e) => {
                    result.errors.push(format!("Failed to convert {}: {}", unit.name, e));
                    result.unmapped.push(unit.name.clone());
                }
            }
        }
        
        // Generate templates if enabled
        if self.options.create_templates {
            result.templates = self.generate_templates(units)?;
        }
        
        Ok(result)
    }

    pub fn convert_unit(&self, unit: &SystemdUnit) -> Result<Service> {
        let mut service = Service::new(unit.name.trim_end_matches(".service").trim_end_matches(".socket").trim_end_matches(".timer"));
        
        // Set service type based on unit type
        service.service_type = match unit.unit_type {
            UnitType::Service => ServiceType::Longrun,
            UnitType::Socket => ServiceType::Socket,
            UnitType::Timer => ServiceType::Timer,
            UnitType::Target => ServiceType::Bundle,
            _ => ServiceType::Longrun,
        };

        // Convert [Unit] section
        if let Some(unit_section) = unit.sections.get("Unit") {
            self.convert_unit_section(&mut service, unit_section)?;
        }

        // Convert [Service] section
        if let Some(service_section) = unit.sections.get("Service") {
            self.convert_service_section(&mut service, service_section)?;
        }

        // Convert [Socket] section
        if let Some(socket_section) = unit.sections.get("Socket") {
            self.convert_socket_section(&mut service, socket_section)?;
        }

        // Convert [Timer] section
        if let Some(timer_section) = unit.sections.get("Timer") {
            self.convert_timer_section(&mut service, timer_section)?;
        }

        // Convert [Install] section
        if let Some(install_section) = unit.sections.get("Install") {
            self.convert_install_section(&mut service, install_section)?;
        }

        service.validate()?;
        Ok(service)
    }

    fn convert_unit_section(&self, service: &mut Service, section: &UnitSection) -> Result<()> {
        service.metadata.description = section.get("Description").unwrap_or(&String::new()).clone();
        
        // Dependencies
        if let Some(after) = section.get("After") {
            service.run.after = self.parse_list(after);
        }
        if let Some(before) = section.get("Before") {
            service.run.before = self.parse_list(before);
        }
        if let Some(requires) = section.get("Requires") {
            service.run.requires = self.parse_list(requires);
        }
        if let Some(wants) = section.get("Wants") {
            service.run.wants = self.parse_list(wants);
        }
        if let Some(conflicts) = section.get("Conflicts") {
            service.run.conflicts = self.parse_list(conflicts);
        }
        
        // Conditions
        if let Some(condition) = section.get("ConditionPathExists") {
            service.run.condition = Some(Condition::PathExists { path: PathBuf::from(condition) });
        } else if let Some(condition) = section.get("ConditionPathExistsGlob") {
            // Multiple paths - use first for now
            for path in self.parse_list(condition) {
                service.run.condition = Some(Condition::PathExists { path: PathBuf::from(path) });
                break;
            }
        } else if let Some(condition) = section.get("ConditionFileIsExecutable") {
            service.run.condition = Some(Condition::Executable { path: PathBuf::from(condition) });
        } else if let Some(condition) = section.get("ConditionUser") {
            service.run.condition = Some(Condition::UserExists { user: condition.clone() });
        } else if let Some(condition) = section.get("ConditionGroup") {
            service.run.condition = Some(Condition::GroupExists { group: condition.clone() });
        } else if let Some(condition) = section.get("ConditionKernelVersion") {
            service.run.condition = Some(Condition::KernelVersion { min_version: condition.clone() });
        } else if let Some(_) = section.get("ConditionVirtualization") {
            service.run.condition = Some(Condition::InContainer);
        }

        Ok(())
    }

    fn convert_service_section(&self, service: &mut Service, section: &UnitSection) -> Result<()> {
        // ExecStart
        if let Some(exec_start) = section.get("ExecStart") {
            let (cmd, args) = self.parse_exec(exec_start);
            service.run.command = cmd;
            service.run.args = args;
        }

        // ExecStartPre/Post
        // Could be combined into a wrapper script

        // ExecStop
        if let Some(exec_stop) = section.get("ExecStop") {
            let (cmd, args) = self.parse_exec(exec_stop);
            service.finish.command = cmd;
            service.finish.args = args;
        }

        // ExecStopPost
        // Could be added to finish script

        // ExecReload
        // Not directly supported, could use HUP signal

        // Type
        if let Some(type_str) = section.get("Type") {
            service.run.notify = match type_str.as_str() {
                "notify" => NotifyType::Systemd,
                "forking" => NotifyType::None, // Parent exits, child continues
                "oneshot" => {
                    service.service_type = ServiceType::Oneshot;
                    NotifyType::None
                }
                "dbus" => NotifyType::None,
                "idle" => NotifyType::None,
                _ => NotifyType::None,
            };
        }

        // Restart
        if let Some(restart) = section.get("Restart") {
            service.run.restart = match restart.as_str() {
                "no" => RestartPolicy::Never,
                "on-success" => RestartPolicy::Never, // Only on success exit (0)
                "on-failure" => RestartPolicy::OnFailure,
                "on-abnormal" => RestartPolicy::OnAbnormal,
                "on-abort" => RestartPolicy::OnAbnormal,
                "on-watchdog" => RestartPolicy::OnFailure,
                "always" => RestartPolicy::Always,
                _ => self.options.default_restart,
            };
        }

        // RestartSec
        if let Some(restart_sec) = section.get("RestartSec") {
            // Could be used for restart delay
        }

        // TimeoutStartSec
        if let Some(timeout) = section.get("TimeoutStartSec") {
            service.run.start_timeout = self.parse_duration(timeout);
        }

        // TimeoutStopSec
        if let Some(timeout) = section.get("TimeoutStopSec") {
            service.run.stop_timeout = self.parse_duration(timeout);
        }

        // TimeoutSec
        if let Some(timeout) = section.get("TimeoutSec") {
            service.run.start_timeout = self.parse_duration(timeout);
            service.run.stop_timeout = self.parse_duration(timeout);
        }

        // User/Group
        if let Some(user) = section.get("User") {
            service.run.user = Some(user.clone());
        } else if let Some(user) = &self.options.default_user {
            service.run.user = Some(user.clone());
        }

        if let Some(group) = section.get("Group") {
            service.run.group = Some(group.clone());
        } else if let Some(group) = &self.options.default_group {
            service.run.group = Some(group.clone());
        }

        // SupplementaryGroups
        if let Some(groups) = section.get("SupplementaryGroups") {
            service.run.supplementary_groups = self.parse_list(groups);
        }

        // WorkingDirectory
        if let Some(dir) = section.get("WorkingDirectory") {
            service.run.working_dir = Some(PathBuf::from(dir));
        }

        // Environment
        if let Some(env) = section.get("Environment") {
            for pair in self.parse_list(env) {
                if let Some((k, v)) = pair.split_once('=') {
                    service.run.env.insert(k.to_string(), v.to_string());
                }
            }
        }

        // EnvironmentFile
        // Would need to read file

        // Resource limits
        if self.options.convert_limits {
            let mut limits = ResourceLimits::default();
            
            if let Some(limit) = section.get("LimitCPU") {
                // CPU time limit - convert to quota
            }
            if let Some(limit) = section.get("LimitFSIZE") {
                limits.max_file_size = self.parse_size(limit);
            }
            if let Some(limit) = section.get("LimitDATA") {
                limits.max_data = self.parse_size(limit);
            }
            if let Some(limit) = section.get("LimitSTACK") {
                limits.max_stack = self.parse_size(limit);
            }
            if let Some(limit) = section.get("LimitCORE") {
                limits.max_core_size = self.parse_size(limit);
            }
            if let Some(limit) = section.get("LimitRSS") {
                limits.max_rss = self.parse_size(limit);
            }
            if let Some(limit) = section.get("LimitNOFILE") {
                limits.max_open_files = self.parse_size(limit).map(|v| v as u64);
            }
            if let Some(limit) = section.get("LimitNPROC") {
                limits.max_processes = self.parse_size(limit).map(|v| v as u64);
            }
            if let Some(limit) = section.get("LimitMEMLOCK") {
                limits.max_locked_memory = self.parse_size(limit);
            }
            if let Some(limit) = section.get("LimitAS") {
                limits.max_address_space = self.parse_size(limit);
            }
            
            service.run.limits = limits;
        }

        // Capabilities
        // Would need special handling

        // Nice
        if let Some(nice) = section.get("Nice") {
            service.run.nice = nice.parse().ok();
        }

        // CPUAffinity
        if let Some(affinity) = section.get("CPUAffinity") {
            service.run.cpu_affinity = Some(affinity.split_whitespace().filter_map(|s| s.parse().ok()).collect());
        }

        // UMask
        if let Some(umask) = section.get("UMask") {
            service.run.umask = u32::from_str_radix(umask.trim_start_matches("0"), 8).ok();
        }

        // StandardInput/Output/Error
        if let Some(stdin) = section.get("StandardInput") {
            service.run.stdin = self.parse_stdio(stdin);
        }
        if let Some(stdout) = section.get("StandardOutput") {
            service.run.stdout = self.parse_stdio(stdout);
        }
        if let Some(stderr) = section.get("StandardError") {
            service.run.stderr = self.parse_stdio(stderr);
        }

        // PIDFile
        if let Some(pid) = section.get("PIDFile") {
            service.run.pid_file = Some(PathBuf::from(pid));
        }

        // NonBlocking
        // Not directly applicable

        // NotifyAccess
        // Already handled by Type

        // WatchdogSec
        if let Some(watchdog) = section.get("WatchdogSec") {
            // Could convert to health check
            if self.options.convert_health {
                service.run.health_check = Some(HealthCheck {
                    command: "systemd-watchdog".to_string(),
                    args: vec![],
                    interval: self.parse_duration(watchdog),
                    timeout: Duration::from_secs(10),
                    retries: 3,
                    start_period: Duration::from_secs(0),
                    restart_on_failure: true,
                });
            }
        }

        Ok(())
    }

    fn convert_socket_section(&self, service: &mut Service, section: &UnitSection) -> Result<()> {
        // Socket activation configuration would go here
        // This is complex and would need socket files
        Ok(())
    }

    fn convert_timer_section(&self, service: &mut Service, section: &UnitSection) -> Result<()> {
        // Timer configuration would go here
        Ok(())
    }

    fn convert_install_section(&self, service: &mut Service, section: &UnitSection) -> Result<()> {
        if let Some(wanted_by) = section.get("WantedBy") {
            // This indicates what targets want this service
            // In runit, this translates to enabling
        }
        if let Some(required_by) = section.get("RequiredBy") {
            // Similar
        }
        if let Some(also) = section.get("Also") {
            // Additional units to enable
        }
        Ok(())
    }

    fn parse_list(&self, value: &str) -> Vec<String> {
        value.split_whitespace().map(|s| s.to_string()).collect()
    }

    fn parse_exec(&self, exec: &str) -> (String, Vec<String>) {
        // Parse systemd exec format: /path/to/exec arg1 arg2
        let parts: Vec<&str> = exec.split_whitespace().collect();
        if parts.is_empty() {
            return (String::new(), Vec::new());
        }
        (parts[0].to_string(), parts[1..].iter().map(|s| s.to_string()).collect())
    }

    fn parse_duration(&self, value: &str) -> std::time::Duration {
        // Parse systemd duration format: 1min 30s, 500ms, etc.
        let mut total = std::time::Duration::from_secs(0);
        let re = Regex::new(r"(\d+)(\w+)").unwrap();
        for cap in re.captures_iter(value) {
            let num: u64 = cap[1].parse().unwrap_or(0);
            let unit = &cap[2];
            match unit {
                "s" | "sec" | "second" | "seconds" => total += std::time::Duration::from_secs(num),
                "ms" | "msec" | "millisecond" | "milliseconds" => total += std::time::Duration::from_millis(num),
                "us" | "usec" | "microsecond" | "microseconds" => total += std::time::Duration::from_micros(num),
                "m" | "min" | "minute" | "minutes" => total += std::time::Duration::from_secs(num * 60),
                "h" | "hour" | "hours" => total += std::time::Duration::from_secs(num * 3600),
                "d" | "day" | "days" => total += std::time::Duration::from_secs(num * 86400),
                _ => {}
            }
        }
        if total.is_zero() {
            std::time::Duration::from_secs(30) // default
        } else {
            total
        }
    }

    fn parse_size(&self, value: &str) -> Option<u64> {
        // Parse systemd size format: 10M, 1G, 512K, etc.
        let value = value.trim();
        if value == "infinity" {
            return None;
        }
        let re = Regex::new(r"^(\d+)([KMGT]?)$").ok()?;
        let cap = re.captures(value)?;
        let num: u64 = cap[1].parse().ok()?;
        let unit = &cap[2];
        let multiplier = match unit {
            "K" => 1024,
            "M" => 1024 * 1024,
            "G" => 1024 * 1024 * 1024,
            "T" => 1024 * 1024 * 1024 * 1024,
            _ => 1,
        };
        Some(num * multiplier)
    }

    fn parse_stdio(&self, value: &str) -> StdioConfig {
        match value {
            "null" => StdioConfig::Null,
            "journal" => StdioConfig::Journal,
            "tty" => StdioConfig::Inherit,
            "socket" => StdioConfig::Socket { path: PathBuf::from("/run/runit/notify") },
            "file:" => {
                let path = value.strip_prefix("file:").unwrap_or("");
                StdioConfig::File { path: PathBuf::from(path), append: true }
            }
            _ => StdioConfig::Journal,
        }
    }

    pub fn generate_templates(&self, units: &[SystemdUnit]) -> Result<Vec<ServiceTemplate>> {
        let mut templates = Vec::new();
        
        for unit in units {
            // Check if unit is parameterized (contains @)
            if unit.name.contains('@') {
                let template_name = unit.name.split('@').next().unwrap_or(&unit.name).to_string();
                let template = self.create_template_from_unit(unit, &template_name)?;
                templates.push(template);
            }
        }
        
        Ok(templates)
    }

    fn create_template_from_unit(&self, unit: &SystemdUnit, template_name: &str) -> Result<ServiceTemplate> {
        let base_service = self.convert_unit(unit)?;
        
        let mut template = ServiceTemplate {
            name: template_name.to_string(),
            description: base_service.metadata.description.clone(),
            version: "1.0.0".to_string(),
            parameters: Vec::new(),
            base_service,
            metadata: runit_template::TemplateMetadata::default(),
        };

        // Add common parameters for parameterized services
        template.parameters.push(runit_template::TemplateParameter {
            name: "INSTANCE".to_string(),
            description: "Instance name".to_string(),
            param_type: runit_template::ParameterType::String,
            default: None,
            required: true,
            validation: None,
            enum_values: None,
        });

        Ok(template)
    }
}

/// Migration analyzer
pub struct MigrationAnalyzer {
    // Known service mappings
    service_mappings: HashMap<String, ServiceMapping>,
}

impl MigrationAnalyzer {
    pub fn new() -> Self {
        let mut mappings = HashMap::new();
        
        // Common service mappings
        mappings.insert("network.service".to_string(), ServiceMapping {
            systemd_name: "network.service".to_string(),
            runit_name: "network".to_string(),
            compatibility: CompatibilityLevel::Full,
            notes: "Network initialization".to_string(),
        });
        
        mappings.insert("sshd.service".to_string(), ServiceMapping {
            systemd_name: "sshd.service".to_string(),
            runit_name: "sshd".to_string(),
            compatibility: CompatibilityLevel::Full,
            notes: "SSH daemon".to_string(),
        });
        
        // Add more mappings...
        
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
            if service_section.contains_key("Limit") {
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
        }
        
        if unit.sections.contains_key("Socket") {
            features.push(MigrationFeature::SocketActivation);
        }
        
        if unit.sections.contains_key("Timer") {
            features.push(MigrationFeature::Timer);
        }
        
        features
    }
}

/// Migration report
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct MigrationReport {
    pub total_units: usize,
    pub full_compatible: usize,
    pub partial_compatible: usize,
    pub manual_required: usize,
    pub services: Vec<ServiceMigrationInfo>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServiceMigrationInfo {
    pub systemd_name: String,
    pub unit_type: UnitType,
    pub suggested_runit_name: String,
    pub compatibility: CompatibilityLevel,
    pub features: Vec<MigrationFeature>,
    pub notes: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CompatibilityLevel {
    Full,
    Partial,
    Manual,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MigrationFeature {
    ExecStart,
    RestartPolicy,
    UserGroup,
    ResourceLimits,
    HealthCheck,
    NotifySystemd,
    SocketActivation,
    Timer,
    Dependencies,
    Conditions,
    Capabilities,
    Namespaces,
    Cgroups,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServiceMapping {
    pub systemd_name: String,
    pub runit_name: String,
    pub compatibility: CompatibilityLevel,
    pub notes: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_conversion_options_default() {
        let options = ConversionOptions::default();
        assert!(options.create_templates);
        assert!(options.convert_sockets);
        assert!(options.convert_timers);
        assert_eq!(options.default_restart, RestartPolicy::OnFailure);
    }

    #[test]
    fn test_parse_duration() {
        let converter = SystemdToRunit::new(ConversionOptions::default());
        
        assert_eq!(converter.parse_duration("30s"), Duration::from_secs(30));
        assert_eq!(converter.parse_duration("1min"), Duration::from_secs(60));
        assert_eq!(converter.parse_duration("1h"), Duration::from_secs(3600));
        assert_eq!(converter.parse_duration("500ms"), Duration::from_millis(500));
    }

    #[test]
    fn test_parse_size() {
        let converter = SystemdToRunit::new(ConversionOptions::default());
        
        assert_eq!(converter.parse_size("10M"), Some(10 * 1024 * 1024));
        assert_eq!(converter.parse_size("1G"), Some(1024 * 1024 * 1024));
        assert_eq!(converter.parse_size("512K"), Some(512 * 1024));
        assert_eq!(converter.parse_size("infinity"), None);
    }
}