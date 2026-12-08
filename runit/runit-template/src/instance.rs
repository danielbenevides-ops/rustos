//! Template instance management

use crate::ServiceTemplate;
use runit_core::{Error, Result, Service};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use std::path::PathBuf;
use tracing::{debug, info};

/// Template instance
#[derive(Debug, Clone)]
pub struct TemplateInstance {
    /// Instance name
    pub name: String,
    /// Template name
    pub template: String,
    /// Instantiated service
    pub service: Service,
    /// Parameters used
    pub parameters: HashMap<String, String>,
    /// Whether enabled
    pub enabled: bool,
    /// Created timestamp
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl TemplateInstance {
    pub fn new(name: String, template: String, service: Service, parameters: HashMap<String, String>) -> Self {
        Self {
            name,
            template,
            service,
            parameters,
            enabled: false,
            created_at: chrono::Utc::now(),
        }
    }
}

/// Instance manager
pub struct InstanceManager {
    instances: Arc<RwLock<HashMap<String, TemplateInstance>>>,
}

impl InstanceManager {
    pub fn new(_enabled_dir: PathBuf) -> Self {
        Self {
            instances: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn register(&self, name: &str, instance: Service) {
        let mut instances = self.instances.write().await;
        let template = instance.template.clone().unwrap_or_default();
        let params = HashMap::new(); // Would extract from instance
        
        instances.insert(name.to_string(), TemplateInstance::new(
            name.to_string(),
            template,
            instance,
            params,
        ));
    }

    pub async fn get(&self, name: &str) -> Option<Service> {
        self.instances.read().await.get(name).map(|i| i.service.clone())
    }

    pub async fn list(&self) -> Vec<String> {
        self.instances.read().await.keys().cloned().collect()
    }

    pub async fn enable(&self, name: &str, enabled_dir: &PathBuf) -> Result<()> {
        let mut instances = self.instances.write().await;
        if let Some(instance) = instances.get_mut(name) {
            instance.enabled = true;
            
            let service_path = instance.service.path.clone().unwrap_or_else(|| PathBuf::new());
            let link_path = enabled_dir.join(name);
            
            if !link_path.exists() {
                std::os::unix::fs::symlink(&service_path, &link_path)?;
            }
        }
        Ok(())
    }

    pub async fn disable(&self, name: &str, enabled_dir: &PathBuf) -> Result<()> {
        let mut instances = self.instances.write().await;
        if let Some(instance) = instances.get_mut(name) {
            instance.enabled = false;
            
            let link_path = enabled_dir.join(name);
            if link_path.exists() {
                std::fs::remove_file(&link_path)?;
            }
        }
        Ok(())
    }

    pub async fn remove(&self, name: &str) {
        self.instances.write().await.remove(name);
    }
}