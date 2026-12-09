//! Unit converter from systemd to runit

use std::collections::HashMap;
use std::path::PathBuf;
use runit_core::{Error, Result, Service, ServiceType, RunScript, FinishScript, RestartPolicy, ResourceLimits, StdioConfig, NotifyType};
use crate::parser::{ParsedUnit, ServiceSection, UnitSection, InstallSection, SocketSection, TimerSection};
use tracing::{debug, warn};
use crate::timer::TimerSpec;

/// Conversion options
#[derive(Debug, Clone)]
pub struct ConversionOptions {
    /// Output directory
    pub output_dir: PathBuf,
    /// Overwrite existing services
    pub overwrite: bool,
    /// Convert dependencies
    pub convert_deps: bool,
    /// Convert resource limits
    pub convert_limits: bool,
    /// Convert environment
    pub convert_env: bool,
    /// Convert socket activation
    pub convert_sockets: bool,
    /// Convert timers
    pub convert_timers: bool,
    /// Generate run scripts
    pub generate_scripts: bool,
    /// Default user for services
    pub default_user: Option<String>,
    /// Default group for services
    pub default_group: Option<String>,
}

impl Default for ConversionOptions {
    fn default() -> Self {
        Self {
            output_dir: PathBuf::from("/etc/runit/sv"),
            overwrite: false,
            convert_deps: true,
            convert_limits: true,
            convert_env: true,
            convert_sockets: true,
            convert_timers: true,
            generate_scripts: true,
            default_user: None,
            default_group: None,
        }
    }
}

/// Conversion result
#[derive(Debug, Clone)]
pub struct ConversionResult {
    /// Original unit name
    pub unit_name: String,
    /// Converted service name
    pub service_name: String,
    /// Service directory path
    pub service_path: PathBuf,
    /// Warnings during conversion
    pub warnings: Vec<String>,
    /// Errors during conversion
    pub errors: Vec<String>,
    /// Whether conversion succeeded
    pub success: bool,
    /// Generated files
    pub generated_files: Vec<PathBuf>,
}

/// Unit converter
pub struct UnitConverter {
    output_dir: PathBuf,
}

impl UnitConverter {
    /// Create a new converter
    pub fn new(output_dir: PathBuf) -> Self {
        Self { output_dir }
    }

    /// Convert a systemd unit to runit service
    pub async fn convert(&self, unit: &ParsedUnit, options: ConversionOptions) -> Result<ConversionResult> {
        let mut result = ConversionResult {
            unit_name: unit.name.clone(),
            service_name: Self::unit_to_service_name(&unit.name),
            service_path: PathBuf::new(),
            warnings: Vec::new(),
            errors: Vec::new(),
            success: false,
            generated_files: Vec::new(),
        };

        // Create service
        let mut service = Service::new(&result.service_name);

        // Set metadata
        service.metadata.description = unit.description.clone().unwrap_or_default();
        service.metadata.documentation = unit.documentation.clone().unwrap_or_default();

        // Determine service type
        service.service_type = Self::determine_service_type(unit);

        // Convert service section
        if let Some(sysd_service) = &unit.service {
            Self::convert_service_section(&mut service, sysd_service, &options, &mut result)?;
        }

        // Convert socket section
        if let Some(socket) = &unit.socket {
            if options.convert_sockets {
                Self::convert_socket_section(&mut service, socket, &options, &mut result)?;
            }
        }

        // Convert timer section
        if let Some(timer) = &unit.timer {
            if options.convert_timers {
                Self::convert_timer_section(&mut service, timer, &options, &mut result)?;
            }
        }

        // Convert dependencies
        if options.convert_deps {
            Self::convert_dependencies(&mut service, &unit.unit, &unit.install, &mut result);
        }

        // Convert install section
        if let Some(install) = &unit.install {
            Self::convert_install_section(&mut service, install, &mut result);
        }

        // Validate
        if let Err(e) = service.validate() {
            result.errors.push(e.to_string());
        }

        // Save service
        if result.errors.is_empty() {
            let service_dir = options.output_dir.join(&result.service_name);
            result.service_path = service_dir.clone();
            
            if service_dir.exists() && !options.overwrite {
                result.errors.push(format!("Service directory already exists: {:?}", service_dir));
            } else {
                service.save_to_dir(&service_dir).await?;
                result.generated_files.push(service_dir);
                
                if options.generate_scripts {
                    let script_files = Self::generate_scripts(&service, &service_dir).await?;
                    result.generated_files.extend(script_files);
                }
            }
            
            result.success = true;
        }

        Ok(result)
    }

    fn unit_to_service_name(unit_name: &str) -> String {
        unit_name
            .strip_suffix(".service")
            .or_else(|| unit_name.strip_suffix(".socket"))
            .or_else(|| unit_name.strip_suffix(".timer"))
            .unwrap_or(unit_name)
            .to_string()
    }

    fn determine_service_type(unit: &ParsedUnit) -> ServiceType {
        if unit.socket.is_some() {
            ServiceType::Socket
        } else if unit.timer.is_some() {
            ServiceType::Timer
        } else {
            ServiceType::Longrun
        }
    }

    fn convert_service_section(
        service: &mut Service,
        sysd_service: &ServiceSection,
        options: &ConversionOptions,
        result: &mut ConversionResult,
    ) -> Result<()> {
        // Command
        if let Some(exec_start) = &sysd_service.exec_start {
            service.run.command = exec_start.clone();
            
            // Parse command and args
            let parts: Vec<&str> = exec_start.split_whitespace().collect();
            if parts.len() > 1 {
                service.run.args = parts[1..].iter().map(|s| s.to_string()).collect();
            }
        } else {
            result.warnings.push("No ExecStart found".to_string());
        }

        // Environment
        if options.convert_env {
            for (k, v) in &sysd_service.environment {
                service.run.env.insert(k.clone(), v.clone());
            }
            
            // Environment files would need to be read
            for env_file in &sysd_service.environment_file {
                result.warnings.push(format!("EnvironmentFile not automatically converted: {}", env_file));
            }
        }

        // User/Group
        if let Some(user) = &sysd_service.user {
            service.run.user = Some(user.clone());
        } else if let Some(default_user) = &options.default_user {
            service.run.user = Some(default_user.clone());
        }

        if let Some(group) = &sysd_service.group {
            service.run.group = Some(group.clone());
        } else if let Some(default_group) = &options.default_group {
            service.run.group = Some(default_group.clone());
        }

        if !sysd_service.supplementary_groups.is_empty() {
            service.run.supplementary_groups = sysd_service.supplementary_groups.clone();
        }

        // Working directory
        if let Some(dir) = &sysd_service.working_directory {
            service.run.working_dir = Some(PathBuf::from(dir));
        }

        // Restart policy
        if let Some(restart) = &sysd_service.restart {
            service.run.restart = Self::parse_restart_policy(restart);
        }

        // Timeouts
        if let Some(timeout) = &sysd_service.timeout_start_sec {
            if let Ok(secs) = Self::parse_duration(timeout) {
                service.run.start_timeout = secs;
            }
        }

        if let Some(timeout) = &sysd_service.timeout_stop_sec {
            if let Ok(secs) = Self::parse_duration(timeout) {
                service.run.stop_timeout = secs;
            }
        }

        // Resource limits
        if options.convert_limits {
            Self::convert_limits(&mut service.run.limits, sysd_service, result);
        }

        // UMask
        if let Some(umask) = &sysd_service.umask {
            if let Ok(val) = u32::from_str_radix(umask.trim_start_matches('0'), 8) {
                service.run.umask = Some(val);
            }
        }

        // Nice
        if let Some(nice) = &sysd_service.nice {
            if let Ok(val) = nice.parse() {
                service.run.nice = Some(val);
            }
        }

        // CPU affinity
        if let Some(affinity) = &sysd_service.cpu_affinity {
            service.run.cpu_affinity = Some(
                affinity.split_whitespace()
                    .filter_map(|s| s.parse().ok())
                    .collect()
            );
        }

        // CPU quota/shares
        if let Some(quota) = &sysd_service.cpu_quota {
            if let Ok(val) = Self::parse_cpu_quota(quota) {
                service.run.limits.cpu_quota = Some(val.0);
                service.run.limits.cpu_period = Some(val.1);
            }
        }

        // Memory limit
        if let Some(mem) = &sysd_service.memory_limit {
            if let Ok(bytes) = Self::parse_memory(mem) {
                service.run.limits.memory_limit = Some(bytes);
            }
        }

        // Standard I/O
        service.run.stdin = Self::parse_stdio(&sysd_service.standard_input);
        service.run.stdout = Self::parse_stdio(&sysd_service.standard_output);
        service.run.stderr = Self::parse_stdio(&sysd_service.standard_error);

        // NoNewPrivileges
        if sysd_service.no_new_privileges == Some(true) {
            result.warnings.push("NoNewPrivileges not directly supported in runit".to_string());
        }

        // Capabilities
        if !sysd_service.capabilities.is_empty() {
            result.warnings.push("Capabilities not directly converted".to_string());
        }

        // Security features
        if sysd_service.private_tmp == Some(true) {
            result.warnings.push("PrivateTmp not directly supported".to_string());
        }
        if sysd_service.private_devices == Some(true) {
            result.warnings.push("PrivateDevices not directly supported".to_string());
        }
        if sysd_service.protect_system.is_some() {
            result.warnings.push("ProtectSystem not directly supported".to_string());
        }

        Ok(())
    }

    fn convert_limits(limits: &mut ResourceLimits, sysd_service: &ServiceSection, result: &mut ConversionResult) {
        if let Some(limit) = &sysd_service.limit_nofile {
            if let Ok(val) = limit.parse() {
                limits.max_open_files = Some(val);
            }
        }
        if let Some(limit) = &sysd_service.limit_nproc {
            if let Ok(val) = limit.parse() {
                limits.max_processes = Some(val);
            }
        }
        if let Some(limit) = &sysd_service.limit_fsize {
            if let Ok(val) = limit.parse() {
                limits.max_file_size = Some(val);
            }
        }
        if let Some(limit) = &sysd_service.limit_data {
            if let Ok(val) = limit.parse() {
                limits.max_data = Some(val);
            }
        }
        if let Some(limit) = &sysd_service.limit_stack {
            if let Ok(val) = limit.parse() {
                limits.max_stack = Some(val);
            }
        }
        if let Some(limit) = &sysd_service.limit_core {
            if let Ok(val) = limit.parse() {
                limits.max_core_size = Some(val);
            }
        }
        if let Some(limit) = &sysd_service.limit_rss {
            if let Ok(val) = limit.parse() {
                limits.max_rss = Some(val);
            }
        }
        if let Some(limit) = &sysd_service.limit_as {
            if let Ok(val) = limit.parse() {
                limits.max_address_space = Some(val);
            }
        }
        if let Some(limit) = &sysd_service.limit_memlock {
            if let Ok(val) = limit.parse() {
                limits.max_locked_memory = Some(val);
            }
        }
        if let Some(limit) = &sysd_service.tasks_max {
            if let Ok(val) = limit.parse() {
                limits.max_processes = Some(val);
            }
        }
        if let Some(weight) = &sysd_service.io_weight {
            if let Ok(val) = weight.parse() {
                limits.io_weight = Some(val);
            }
        }
    }

    fn parse_restart_policy(restart: &str) -> RestartPolicy {
        match restart {
            "no" => RestartPolicy::Never,
            "on-success" => RestartPolicy::OnFailure, // No direct equivalent
            "on-failure" => RestartPolicy::OnFailure,
            "on-abnormal" => RestartPolicy::OnAbnormal,
            "on-watchdog" => RestartPolicy::OnFailure,
            "on-abort" => RestartPolicy::OnFailure,
            "always" => RestartPolicy::Always,
            _ => RestartPolicy::OnFailure,
        }
    }

    fn parse_duration(s: &str) -> Result<std::time::Duration> {
        let s = s.trim();
        let mut duration = std::time::Duration::from_secs(0);
        
        let mut remaining = s;
        while !remaining.is_empty() {
            remaining = remaining.trim_start();
            let end = remaining.find(|c: char| !c.is_ascii_digit()).unwrap_or(remaining.len());
            let num_str = &remaining[..end];
            let num: u64 = num_str.parse().map_err(|_| Error::Other("Invalid number".to_string()))?;
            
            remaining = &remaining[end..];
            remaining = remaining.trim_start();
            
            let unit_end = remaining.find(|c: char| c.is_ascii_digit() || c.is_whitespace()).unwrap_or(remaining.len());
            let unit = &remaining[..unit_end];
            remaining = &remaining[unit_end..];

            match unit.to_lowercase().as_str() {
                "us" | "µs" => duration += std::time::Duration::from_micros(num),
                "ms" => duration += std::time::Duration::from_millis(num),
                "s" | "sec" | "secs" | "second" | "seconds" => duration += std::time::Duration::from_secs(num),
                "m" | "min" | "mins" | "minute" | "minutes" => duration += std::time::Duration::from_secs(num * 60),
                "h" | "hr" | "hrs" | "hour" | "hours" => duration += std::time::Duration::from_secs(num * 3600),
                "d" | "day" | "days" => duration += std::time::Duration::from_secs(num * 86400),
                "w" | "wk" | "wks" | "week" | "weeks" => duration += std::time::Duration::from_secs(num * 604800),
                _ => return Err(Error::Other(format!("Unknown time unit: {}", unit))),
            }
        }

        Ok(duration)
    }

    fn parse_cpu_quota(s: &str) -> Result<(u64, u64)> {
        // Parse percentage like "50%" or "200%"
        let s = s.trim().trim_end_matches('%');
        let percent: f64 = s.parse().map_err(|_| Error::Other("Invalid CPU quota".to_string()))?;
        let period = 100_000u64;
        let quota = (period as f64 * percent / 100.0) as u64;
        Ok((quota.max(1000), period))
    }

    fn parse_memory(s: &str) -> Result<u64> {
        let s = s.trim().to_uppercase();
        let (num_str, unit) = if s.ends_with("KB") || s.ends_with("MB") || s.ends_with("GB") || s.ends_with("TB") || s.ends_with("PB") {
            (&s[..s.len()-2], &s[s.len()-2..])
        } else if s.ends_with('B') || s.ends_with('K') || s.ends_with('M') || s.ends_with('G') || s.ends_with('T') || s.ends_with('P') {
            (&s[..s.len()-1], &s[s.len()-1..])
        } else {
            return Err(Error::Other("Invalid memory format".to_string()));
        };

        let num: f64 = num_str.parse().map_err(|_| Error::Other("Invalid number".to_string()))?;
        let multiplier = match unit {
            "B" => 1.0,
            "K" | "KB" => 1024.0,
            "M" | "MB" => 1024.0 * 1024.0,
            "G" | "GB" => 1024.0 * 1024.0 * 1024.0,
            "T" | "TB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
            "P" | "PB" => 1024.0 * 1024.0 * 1024.0 * 1024.0 * 1024.0,
            _ => return Err(Error::Other("Invalid unit".to_string())),
        };

        Ok((num * multiplier) as u64)
    }

    fn parse_stdio(s: &Option<String>) -> StdioConfig {
        match s.as_deref() {
            Some("null") => StdioConfig::Null,
            Some("journal") => StdioConfig::Journal,
            Some("tty") => StdioConfig::Inherit,
            Some("socket") => StdioConfig::Socket { path: PathBuf::from("/run/runit/stdio") },
            Some(path) if path.starts_with('/') => StdioConfig::File { path: PathBuf::from(path), append: true },
            _ => StdioConfig::Journal,
        }
    }

    fn convert_socket_section(
        service: &mut Service,
        socket: &SocketSection,
        _options: &ConversionOptions,
        result: &mut ConversionResult,
    ) -> Result<()> {
        service.service_type = ServiceType::Socket;
        result.warnings.push("Socket activation converted - requires runit-activator".to_string());
        
        // Store socket info in environment or metadata
        if !socket.listen_stream.is_empty() {
            service.run.env.insert("LISTEN_STREAM".to_string(), socket.listen_stream.join(" "));
        }
        if !socket.listen_datagram.is_empty() {
            service.run.env.insert("LISTEN_DATAGRAM".to_string(), socket.listen_datagram.join(" "));
        }
        if let Some(service_name) = &socket.service {
            service.run.env.insert("SOCKET_SERVICE".to_string(), service_name.clone());
        }
        Ok(())
    }

    fn convert_timer_section(
        service: &mut Service,
        timer: &TimerSection,
        _options: &ConversionOptions,
        result: &mut ConversionResult,
    ) -> Result<()> {
        service.service_type = ServiceType::Timer;
        result.warnings.push("Timer converted - requires runit-timer".to_string());
        
        if let Some(calendar) = &timer.on_calendar {
            service.run.env.insert("TIMER_CALENDAR".to_string(), calendar.clone());
        }
        if let Some(active) = &timer.on_active_sec {
            service.run.env.insert("TIMER_ON_ACTIVE".to_string(), active.clone());
        }
        if let Some(boot) = &timer.on_boot_sec {
            service.run.env.insert("TIMER_ON_BOOT".to_string(), boot.clone());
        }
        if let Some(unit) = &timer.unit {
            service.run.env.insert("TIMER_UNIT".to_string(), unit.clone());
        } else {
            // Default to service name
            service.run.env.insert("TIMER_UNIT".to_string(), service.name.clone());
        }
        Ok(())
    }

    fn convert_dependencies(
        service: &mut Service,
        unit: &UnitSection,
        install: &Option<InstallSection>,
        result: &mut ConversionResult,
    ) {
        // Requires -> requires
        service.run.requires.extend(unit.requires.clone());
        
        // Wants -> wants
        service.run.wants.extend(unit.wants.clone());
        
        // After -> after
        service.run.after.extend(unit.after.clone());
        
        // Before -> before
        service.run.before.extend(unit.before.clone());
        
        // Conflicts -> conflicts
        service.run.conflicts.extend(unit.conflicts.clone());
        
        // BindsTo -> requires (stronger)
        service.run.requires.extend(unit.binds_to.clone());
        
        // PartOf -> requires (weaker, but no direct equivalent)
        service.run.wants.extend(unit.part_of.clone());
        
        // OnFailure -> would need health check
        if !unit.on_failure.is_empty() {
            result.warnings.push("OnFailure not directly converted".to_string());
        }
        
        // Install section
        if let Some(install) = install {
            service.run.wants.extend(install.wanted_by.clone());
            service.run.requires.extend(install.required_by.clone());
        }
        
        // Clean up - remove self-references
        service.run.requires.retain(|d| d != &service.name);
        service.run.wants.retain(|d| d != &service.name);
        service.run.after.retain(|d| d != &service.name);
        service.run.before.retain(|d| d != &service.name);
        service.run.conflicts.retain(|d| d != &service.name);
    }

    fn convert_install_section(
        service: &mut Service,
        install: &InstallSection,
        result: &mut ConversionResult,
    ) {
        // Aliases
        service.aliases.extend(install.alias.clone());
        
        // Also
        for also in &install.also {
            result.warnings.push(format!("Also not directly converted: {}", also));
        }
        
        // WantedBy/RequiredBy already handled in dependencies
    }

    async fn generate_scripts(service: &Service, service_dir: &PathBuf) -> Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        
        // Generate run script
        let run_path = service_dir.join("run");
        let run_content = Self::generate_run_script(service);
        tokio::fs::write(&run_path, run_content).await?;
        
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = tokio::fs::metadata(&run_path).await?.permissions();
            perms.set_mode(0o755);
            tokio::fs::set_permissions(&run_path, perms).await?;
        }
        
        files.push(run_path);

        // Generate finish script if needed
        if service.finish.command.is_empty() && service.run.restart != RestartPolicy::Never {
            let finish_path = service_dir.join("finish");
            let finish_content = Self::generate_finish_script(service);
            tokio::fs::write(&finish_path, finish_content).await?;
            
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = tokio::fs::metadata(&finish_path).await?.permissions();
                perms.set_mode(0o755);
                tokio::fs::set_permissions(&finish_path, perms).await?;
            }
            
            files.push(finish_path);
        }

        Ok(files)
    }

    fn generate_run_script(service: &Service) -> String {
        let mut script = String::new();
        script.push_str("#!/bin/sh\n");
        script.push_str("# Generated from systemd unit\n\n");
        
        // Environment
        for (k, v) in &service.run.env {
            script.push_str(&format!("export {}={}\n", k, shell_escape::escape(v)));
        }
        
        // User/group would be handled by supervisor
        if let Some(user) = &service.run.user {
            script.push_str(&format!("# User: {}\n", user));
        }
        if let Some(group) = &service.run.group {
            script.push_str(&format!("# Group: {}\n", group));
        }
        
        // Working directory
        if let Some(dir) = &service.run.working_dir {
            script.push_str(&format!("cd {}\n", shell_escape::escape(&dir.to_string_lossy())));
        }
        
        // UMask
        if let Some(umask) = service.run.umask {
            script.push_str(&format!("umask {:o}\n", umask));
        }
        
        // Nice
        if let Some(nice) = service.run.nice {
            script.push_str(&format!("nice -n {} ", nice));
        }
        
        // Command
        script.push_str(&service.run.command);
        if !service.run.args.is_empty() {
            script.push(' ');
            script.push_str(&service.run.args.iter()
                .map(|a| shell_escape::escape(a))
                .collect::<Vec<_>>()
                .join(" "));
        }
        script.push_str("\n");
        
        script
    }

    fn generate_finish_script(service: &Service) -> String {
        let mut script = String::new();
        script.push_str("#!/bin/sh\n");
        script.push_str("# Generated finish script\n\n");
        script.push_str("# Handle service cleanup\n");
        script.push_str("exit 0\n");
        script
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::ParsedUnit;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_converter() {
        let dir = tempdir().unwrap();
        let output_dir = dir.path().join("sv");
        
        let unit = ParsedUnit {
            name: "test.service".to_string(),
            unit_type: "service".to_string(),
            description: Some("Test".to_string()),
            documentation: None,
            unit: Default::default(),
            service: Some(crate::parser::ServiceSection {
                exec_start: Some("/usr/bin/test-daemon --arg1".to_string()),
                restart: Some("on-failure".to_string()),
                user: Some("testuser".to_string()),
                environment: {
                    let mut env = HashMap::new();
                    env.insert("VAR1".to_string(), "value1".to_string());
                    env
                },
                ..Default::default()
            }),
            socket: None,
            timer: None,
            install: None,
            raw: String::new(),
            path: PathBuf::new(),
        };
        
        let converter = UnitConverter::new(output_dir.clone());
        let options = ConversionOptions {
            output_dir: output_dir.clone(),
            overwrite: true,
            ..Default::default()
        };
        
        let result = converter.convert(&unit, options).await.unwrap();
        
        assert!(result.success);
        assert_eq!(result.service_name, "test");
        assert!(output_dir.join("test").exists());
    }
}