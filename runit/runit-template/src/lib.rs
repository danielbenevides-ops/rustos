//! Service templates with @ instantiation for runit

pub mod template;
pub mod instance;
pub mod registry;

pub use template::{ServiceTemplate, TemplateConfig, TemplateParameter};
pub use instance::{TemplateInstance, InstanceManager};
pub use registry::{TemplateRegistry, TemplateSource};

use runit_core::{Error, Result, Service, ServiceType, RunScript, FinishScript, ResourceLimits, RestartPolicy, HealthCheck, Condition, NotifyType, StdioConfig};
use runit_template::ServiceTemplate;
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};
use heck::ToKebabCase;
use notify::{Watcher, RecursiveMode, Event, EventKind};

/// Template manager for runit
pub struct TemplateManager {
    /// Template registry
    registry: Arc<TemplateRegistry>,
    /// Instance manager
    instances: Arc<InstanceManager>,
    /// Template directory
    template_dir: PathBuf,
    /// Enabled instances directory
    enabled_dir: PathBuf,
}

impl TemplateManager {
    /// Create a new template manager
    pub fn new(template_dir: PathBuf, enabled_dir: PathBuf) -> Result<Self> {
        let registry = Arc::new(TemplateRegistry::new(template_dir.clone())?);
        let instances = Arc::new(InstanceManager::new(enabled_dir.clone()));
        
        Ok(Self {
            registry,
            instances,
            template_dir,
            enabled_dir,
        })
    }

    /// Load all templates from directory
    pub async fn load_templates(&self) -> Result<()> {
        self.registry.scan().await
    }

    /// Instantiate a template
    pub async fn instantiate(&self, template_name: &str, instance_name: &str, params: HashMap<String, String>) -> Result<Service> {
        let template = self.registry.get(template_name)
            .ok_or_else(|| Error::ServiceNotFound(format!("Template not found: {}", template_name)))?;

        let instance = template.instantiate(instance_name, params)?;
        
        // Register instance
        self.instances.register(instance_name, instance.clone()).await;
        
        info!("Instantiated template {} as {}", template_name, instance_name);
        Ok(instance)
    }

    /// Get an instance
    pub async fn get_instance(&self, instance_name: &str) -> Option<Service> {
        self.instances.get(instance_name).await
    }

    /// List all instances
    pub async fn list_instances(&self) -> Vec<String> {
        self.instances.list().await
    }

    /// Enable an instance (create symlink)
    pub async fn enable_instance(&self, instance_name: &str) -> Result<()> {
        self.instances.enable(instance_name, &self.enabled_dir).await
    }

    /// Disable an instance (remove symlink)
    pub async fn disable_instance(&self, instance_name: &str) -> Result<()> {
        self.instances.disable(instance_name, &self.enabled_dir).await
    }

    /// Remove an instance
    pub async fn remove_instance(&self, instance_name: &str) -> Result<()> {
        self.instances.remove(instance_name).await;
        Ok(())
    }

    /// Parse template@instance name
    pub fn parse_template_instance(name: &str) -> Option<(&str, &str)> {
        if let Some(at_pos) = name.find('@') {
            let template = &name[..at_pos];
            let instance = &name[at_pos + 1..];
            if !template.is_empty() && !instance.is_empty() {
                return Some((template, instance));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use std::collections::HashMap;

    #[test]
    fn test_parse_template_instance() {
        assert_eq!(TemplateManager::parse_template_instance("nginx@web1"), Some(("nginx", "web1")));
        assert_eq!(TemplateManager::parse_template_instance("redis@cache"), Some(("redis", "cache")));
        assert_eq!(TemplateManager::parse_template_instance("simple"), None);
        assert_eq!(TemplateManager::parse_template_instance("@instance"), None);
        assert_eq!(TemplateManager::parse_template_instance("template@"), None);
    }

    #[test]
    fn test_template_substitution() {
        let template = ServiceTemplate {
            name: "test".to_string(),
            description: "Test".to_string(),
            version: "1.0".to_string(),
            parameters: vec![],
            base_service: Service::new("test@"),
            metadata: runit_template::TemplateMetadata::default(),
        };

        let mut params = HashMap::new();
        params.insert("PORT".to_string(), "8080".to_string());
        params.insert("HOST".to_string(), "localhost".to_string());

        let result = template.substitute("server ${HOST}:${PORT}", &params);
        assert_eq!(result, "server localhost:8080");

        let result = template.substitute("server $HOST:$PORT", &params);
        assert_eq!(result, "server localhost:8080");
    }
}