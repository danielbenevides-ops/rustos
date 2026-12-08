//! Template instantiation logic

use std::path::PathBuf;
use std::sync::Arc;
use std::collections::HashMap;
use tokio::sync::RwLock;
use runit_core::{Error, Result, Service, ServiceType};
use tera::Tera;
use serde_json::Value;
use tracing::{debug, info, warn};
use crate::engine::{TemplateEngine, TemplateContext};

/// Instantiation configuration
#[derive(Debug, Clone)]
pub struct InstantiationConfig {
    /// Instance directory
    pub instance_dir: PathBuf,
    /// Override existing instances
    pub overwrite: bool,
    /// Validate after instantiation
    pub validate: bool,
    /// Default parameters
    pub defaults: HashMap<String, Value>,
}

impl Default for InstantiationConfig {
    fn default() -> Self {
        Self {
            instance_dir: PathBuf::from("/etc/runit/sv"),
            overwrite: false,
            validate: true,
            defaults: HashMap::new(),
        }
    }
}

/// Template instantiator
pub struct TemplateInstantiator {
    engine: Arc<TemplateEngine>,
    registry: Arc<crate::registry::TemplateRegistry>,
    config: InstantiationConfig,
    instances: Arc<RwLock<HashMap<String, InstantiatedService>>>,
}

/// Instantiated service info
#[derive(Debug, Clone)]
pub struct InstantiatedService {
    pub template: String,
    pub instance: String,
    pub params: Value,
    pub service: Service,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl TemplateInstantiator {
    /// Create a new instantiator
    pub fn new(
        engine: Arc<TemplateEngine>,
        registry: Arc<crate::registry::TemplateRegistry>,
    ) -> Self {
        Self {
            engine,
            registry,
            config: InstantiationConfig::default(),
            instances: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Set configuration
    pub fn with_config(mut self, config: InstantiationConfig) -> Self {
        self.config = config;
        self
    }

    /// Instantiate a template
    pub async fn instantiate(&self, template: &str, instance: &str, params: Value) -> Result<Service> {
        // Check if instance already exists
        if !self.config.overwrite {
            let instances = self.instances.read().await;
            if instances.contains_key(instance) {
                return Err(Error::Other(format!("Instance {} already exists", instance)));
            }
        }

        // Get template metadata
        let template_meta = self.registry.get(template).await
            .ok_or_else(|| Error::Other(format!("Template {} not found", template)))?;

        // Merge parameters with defaults
        let mut merged_params = self.config.defaults.clone();
        if let Value::Object(template_defaults) = &template_meta.defaults {
            for (k, v) in template_defaults {
                merged_params.entry(k.clone()).or_insert(v.clone());
            }
        }
        if let Value::Object(user_params) = &params {
            for (k, v) in user_params {
                merged_params.insert(k.clone(), v.clone());
            }
        }

        // Create context
        let context = TemplateContext::new(instance.to_string(), merged_params);

        // Render service
        let service = self.engine.render_service(&template_meta.template_file, &context)?;

        // Validate
        if self.config.validate {
            service.validate()?;
        }

        // Set instance name
        let mut service = service;
        service.name = format!("{}@{}", template, instance);
        service.instance = Some(instance.to_string());
        service.template = Some(template.to_string());
        service.service_type = ServiceType::Longrun; // Instantiated templates are longrun

        // Save instance info
        let instantiated = InstantiatedService {
            template: template.to_string(),
            instance: instance.to_string(),
            params,
            service: service.clone(),
            created_at: chrono::Utc::now(),
        };

        self.instances.write().await.insert(instance.to_string(), instantiated);

        // Save to disk
        self.save_instance(&service).await?;

        info!("Instantiated template {} as {}", template, instance);
        Ok(service)
    }

    /// Save instance to disk
    async fn save_instance(&self, service: &Service) -> Result<()> {
        let instance_path = self.config.instance_dir.join(&service.name);
        service.save_to_dir(&instance_path).await?;
        Ok(())
    }

    /// Remove an instance
    pub async fn remove_instance(&self, instance: &str) -> Result<()> {
        // Remove from memory
        self.instances.write().await.remove(instance);

        // Remove from disk
        let instance_path = self.config.instance_dir.join(instance);
        if instance_path.exists() {
            tokio::fs::remove_dir_all(&instance_path).await?;
        }

        info!("Removed instance {}", instance);
        Ok(())
    }

    /// Get instance info
    pub async fn get_instance(&self, instance: &str) -> Option<InstantiatedService> {
        self.instances.read().await.get(instance).cloned()
    }

    /// List all instances
    pub async fn list_instances(&self) -> Vec<InstantiatedService> {
        self.instances.read().await.values().cloned().collect()
    }

    /// List instances for a template
    pub async fn list_for_template(&self, template: &str) -> Vec<InstantiatedService> {
        self.instances.read().await
            .values()
            .filter(|i| i.template == template)
            .cloned()
            .collect()
    }

    /// Update instance parameters
    pub async fn update_instance(&self, instance: &str, params: Value) -> Result<Service> {
        let existing = self.get_instance(instance).await
            .ok_or_else(|| Error::Other(format!("Instance {} not found", instance)))?;

        // Re-instantiate with new params
        self.remove_instance(instance).await?;
        self.instantiate(&existing.template, instance, params).await
    }

    /// Scale instances (create multiple)
    pub async fn scale(&self, template: &str, count: usize, base_params: Value) -> Result<Vec<Service>> {
        let mut services = Vec::new();
        
        for i in 1..=count {
            let instance = format!("{}-{}", template, i);
            let mut params = base_params.clone();
            if let Value::Object(ref mut obj) = params {
                obj.insert("index".to_string(), Value::Number(i.into()));
            }
            let service = self.instantiate(template, &instance, params).await?;
            services.push(service);
        }

        Ok(services)
    }
}

/// Template parameter validation
pub mod validation {
    use super::*;
    use serde_json::Value;

    /// Validate parameters against template schema
    pub fn validate_params(template: &str, params: &Value, schema: &Value) -> Result<()> {
        if let Value::Object(schema_obj) = schema {
            for (key, spec) in schema_obj {
                let required = spec.get("required").and_then(|v| v.as_bool()).unwrap_or(false);
                let param_type = spec.get("type").and_then(|v| v.as_str()).unwrap_or("string");
                let default = spec.get("default");

                let has_param = params.get(key).is_some();

                if required && !has_param {
                    return Err(Error::Other(format!("Required parameter '{}' missing for template {}", key, template)));
                }

                if has_param {
                    let value = params.get(key).unwrap();
                    if !type_matches(value, param_type) {
                        return Err(Error::Other(format!("Parameter '{}' has wrong type (expected {})", key, param_type)));
                    }
                } else if let Some(default_val) = default {
                    // Default will be applied later
                }
            }
        }
        Ok(())
    }

    fn type_matches(value: &Value, expected: &str) -> bool {
        match expected {
            "string" => value.is_string(),
            "number" => value.is_number(),
            "integer" => value.is_i64() || value.is_u64(),
            "boolean" => value.is_boolean(),
            "array" => value.is_array(),
            "object" => value.is_object(),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::TemplateEngine;
    use crate::registry::TemplateRegistry;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_instantiator() {
        let dir = tempdir().unwrap();
        let template_dir = dir.path().join("templates");
        let instance_dir = dir.path().join("sv");
        std::fs::create_dir_all(&template_dir).unwrap();
        
        // Create template
        std::fs::write(
            template_dir.join("web.tmpl"),
            r#"{
                "name": "web@{{ instance }}",
                "command": "{{ params.command | default(value=\"nginx\") }}",
                "args": ["-g", "daemon off;"],
                "env": {{ params.env | default(value={}) }},
                "dependencies": {{ params.deps | default(value=[]) }}
            }"#
        ).unwrap();

        let engine = Arc::new(TemplateEngine::new(template_dir).unwrap());
        let registry = Arc::new(TemplateRegistry::new(dir.path().join("templates")));
        let instantiator = TemplateInstantiator::new(engine, registry)
            .with_config(InstantiationConfig {
                instance_dir: instance_dir,
                ..Default::default()
            });

        let service = instantiator.instantiate("web", "app1", serde_json::json!({
            "command": "nginx",
            "env": {"WORKERS": "4"}
        })).await.unwrap();

        assert_eq!(service.name, "web@app1");
        assert!(service.run.command.contains("nginx"));
    }
}