//! Service template implementation

use crate::{ServiceTemplate, TemplateConfig, TemplateParameter, TemplateMetadata, ParameterType};
use runit_core::{Error, Result, Service, ServiceType, RunScript, FinishScript, ResourceLimits, RestartPolicy, HealthCheck, Condition, NotifyType, StdioConfig};
use std::path::Path;
use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

impl ServiceTemplate {
    /// Save template to directory
    pub fn save_to_dir(&self, path: &Path) -> Result<()> {
        std::fs::create_dir_all(path)?;

        // Save base service
        self.base_service.save_to_dir(path)?;

        // Save template config
        let config = TemplateConfig {
            description: self.description.clone(),
            version: self.version.clone(),
            parameters: self.parameters.clone(),
            metadata: self.metadata.clone(),
        };
        
        let toml = toml::to_string_pretty(&config)?;
        std::fs::write(path.join("template.toml"), toml)?;

        Ok(())
    }

    /// Load template from directory
    pub fn load_from_dir(path: &Path) -> Result<Self> {
        Self::from_dir(path)
    }

    /// Validate template
    pub fn validate(&self) -> Result<()> {
        // Validate base service
        self.base_service.validate()?;

        // Validate parameters
        for param in &self.parameters {
            if param.required && param.default.is_none() {
                // Required parameter without default - that's OK, will be provided at instantiation
            }
            
            if let Some(validation) = &param.validation {
                regex::Regex::new(validation)
                    .map_err(|e| Error::Config(runit_core::error::ConfigError::ValidationFailed(e.to_string())))?;
            }
        }

        Ok(())
    }

    /// Get parameter names
    pub fn parameter_names(&self) -> Vec<String> {
        self.parameters.iter().map(|p| p.name.clone()).collect()
    }

    /// Get required parameters
    pub fn required_parameters(&self) -> Vec<String> {
        self.parameters.iter()
            .filter(|p| p.required && p.default.is_none())
            .map(|p| p.name.clone())
            .collect()
    }
}