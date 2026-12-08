//! Template registry

use crate::{ServiceTemplate, TemplateSource};
use runit_core::{Error, Result};
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use notify::{Watcher, RecursiveMode, Event, EventKind};
use tracing::{debug, info, warn};

/// Template registry
pub struct TemplateRegistry {
    template_dir: PathBuf,
    templates: Arc<RwLock<HashMap<String, ServiceTemplate>>>,
    watcher: Option<notify::RecommendedWatcher>,
}

impl TemplateRegistry {
    pub fn new(template_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&template_dir)?;
        
        Ok(Self {
            template_dir,
            templates: Arc::new(RwLock::new(HashMap::new())),
            watcher: None,
        })
    }

    pub async fn scan(&self) -> Result<()> {
        let mut templates = self.templates.write().await;
        templates.clear();

        for entry in std::fs::read_dir(&self.template_dir)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_dir() && path.file_name().map_or(false, |n| n.to_string_lossy().ends_with('@')) {
                if let Ok(template) = ServiceTemplate::from_dir(&path) {
                    templates.insert(template.name.clone(), template);
                }
            }
        }

        info!("Loaded {} templates", templates.len());
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<ServiceTemplate> {
        self.templates.blocking_read().get(name).cloned()
    }

    pub fn list(&self) -> Vec<String> {
        self.templates.blocking_read().keys().cloned().collect()
    }

    pub async fn add(&self, template: ServiceTemplate) -> Result<()> {
        self.templates.write().await.insert(template.name.clone(), template);
        Ok(())
    }

    pub async fn remove(&self, name: &str) {
        self.templates.write().await.remove(name);
    }

    pub async fn start_watching(&mut self) -> Result<()> {
        let template_dir = self.template_dir.clone();
        let templates = self.templates.clone();
        
        let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            if let Ok(event) = res {
                if matches!(event.kind, EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)) {
                    for path in event.paths {
                        if path.is_dir() && path.file_name().map_or(false, |n| n.to_string_lossy().ends_with('@')) {
                            if let Ok(template) = ServiceTemplate::from_dir(&path) {
                                templates.blocking_write().insert(template.name.clone(), template);
                            }
                        }
                    }
                }
            }
        })?;
        
        watcher.watch(&template_dir, RecursiveMode::NonRecursive)?;
        self.watcher = Some(watcher);
        Ok(())
    }
}

/// Template source
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TemplateSource {
    /// Local filesystem
    Local(PathBuf),
    /// Git repository
    Git { url: String, branch: Option<String> },
    /// HTTP URL
    Http(String),
    /// Built-in
    Builtin,
}