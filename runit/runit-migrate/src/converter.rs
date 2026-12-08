//! Systemd to runit converter

use crate::{SystemdToRunit, ConversionResult, ConversionOptions};
use crate::parser::{SystemdUnit, UnitType};
use runit_core::{Service, ServiceType};
use runit_template::ServiceTemplate;
use std::path::Path;
use std::collections::HashMap;
use anyhow::Result;
use tracing::{debug, info, warn};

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
        
        if self.options.create_templates {
            result.templates = self.generate_templates(units)?;
        }
        
        Ok(result)
    }

    pub fn convert_unit(&self, unit: &SystemdUnit) -> Result<Service> {
        let name = unit.name
            .trim_end_matches(".service")
            .trim_end_matches(".socket")
            .trim_end_matches(".timer")
            .trim_end_matches(".target");
        
        let mut service = Service::new(name);
        
        service.service_type = match unit.unit_type {
            UnitType::Service => ServiceType::Longrun,
            UnitType::Socket => ServiceType::Socket,
            UnitType::Timer => ServiceType::Timer,
            UnitType::Target => ServiceType::Bundle,
            _ => ServiceType::Longrun,
        };

        // Convert sections
        if let Some(section) = unit.sections.get("Unit") {
            self.convert_unit_section(&mut service, section)?;
        }
        
        if let Some(section) = unit.sections.get("Service") {
            self.convert_service_section(&mut service, section)?;
        }
        
        if let Some(section) = unit.sections.get("Socket") {
            self.convert_socket_section(&mut service, section)?;
        }
        
        if let Some(section) = unit.sections.get("Timer") {
            self.convert_timer_section(&mut service, section)?;
        }
        
        if let Some(section) = unit.sections.get("Install") {
            self.convert_install_section(&mut service, section)?;
        }

        service.validate()?;
        Ok(service)
    }

    fn convert_unit_section(&self, service: &mut Service, section: &crate::parser::UnitSection) -> Result<()> {
        service.metadata.description = section.get("Description").unwrap_or(&String::new()).clone();
        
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
        
        Ok(())
    }

    fn convert_service_section(&self, service: &mut Service, section: &crate::parser::UnitSection) -> Result<()> {
        if let Some(exec_start) = section.get("ExecStart") {
            let (cmd, args) = self.parse_exec(exec_start);
            service.run.command = cmd;
            service.run.args = args;
        }

        if let Some(exec_stop) = section.get("ExecStop") {
            let (cmd, args) = self.parse_exec(exec_stop);
            service.finish.command = cmd;
            service.finish.args = args;
        }

        if let Some(restart) = section.get("Restart") {
            service.run.restart = match restart.as_str() {
                "no" => runit_core::RestartPolicy::Never,
                "on-failure" => runit_core::RestartPolicy::OnFailure,
                "always" => runit_core::RestartPolicy::Always,
                _ => self.options.default_restart,
            };
        }

        if let Some(timeout) = section.get("TimeoutStartSec") {
            service.run.start_timeout = self.parse_duration(timeout);
        }
        
        if let Some(timeout) = section.get("TimeoutStopSec") {
            service.run.stop_timeout = self.parse_duration(timeout);
        }

        if let Some(user) = section.get("User") {
            service.run.user = Some(user.clone());
        }
        
        if let Some(group) = section.get("Group") {
            service.run.group = Some(group.clone());
        }

        if let Some(dir) = section.get("WorkingDirectory") {
            service.run.working_dir = Some(std::path::PathBuf::from(dir));
        }

        Ok(())
    }

    fn convert_socket_section(&self, _service: &mut Service, _section: &crate::parser::UnitSection) -> Result<()> {
        Ok(())
    }

    fn convert_timer_section(&self, _service: &mut Service, _section: &crate::parser::UnitSection) -> Result<()> {
        Ok(())
    }

    fn convert_install_section(&self, _service: &mut Service, _section: &crate::parser::UnitSection) -> Result<()> {
        Ok(())
    }

    fn parse_list(&self, value: &str) -> Vec<String> {
        value.split_whitespace().map(|s| s.to_string()).collect()
    }

    fn parse_exec(&self, exec: &str) -> (String, Vec<String>) {
        let parts: Vec<&str> = exec.split_whitespace().collect();
        if parts.is_empty() {
            return (String::new(), Vec::new());
        }
        (parts[0].to_string(), parts[1..].iter().map(|s| s.to_string()).collect())
    }

    fn parse_duration(&self, value: &str) -> std::time::Duration {
        let mut total = std::time::Duration::from_secs(0);
        let re = regex::Regex::new(r"(\d+)(\w+)").unwrap();
        for cap in re.captures_iter(value) {
            let num: u64 = cap[1].parse().unwrap_or(0);
            let unit = &cap[2];
            match unit {
                "s" | "sec" | "second" | "seconds" => total += std::time::Duration::from_secs(num),
                "ms" | "msec" | "millisecond" | "milliseconds" => total += std::time::Duration::from_millis(num),
                "m" | "min" | "minute" | "minutes" => total += std::time::Duration::from_secs(num * 60),
                "h" | "hour" | "hours" => total += std::time::Duration::from_secs(num * 3600),
                "d" | "day" | "days" => total += std::time::Duration::from_secs(num * 86400),
                _ => {}
            }
        }
        if total.is_zero() {
            std::time::Duration::from_secs(30)
        } else {
            total
        }
    }

    pub fn generate_templates(&self, units: &[SystemdUnit]) -> Result<Vec<ServiceTemplate>> {
        let mut templates = Vec::new();
        
        for unit in units {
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