//! Service migration from systemd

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

#[cfg(feature = "systemd")]
mod systemd_integration {
    use super::*;
    use systemd::Unit;
    
    /// Load units from systemd
    pub fn load_systemd_units(dirs: &[PathBuf]) -> Result<Vec<SystemdUnit>> {
        let mut units = Vec::new();
        // This would use systemd crate to load units
        // For now, return empty
        Ok(units)
    }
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