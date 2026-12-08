//! User service directory scanning

use crate::{UserServiceDir, UserServiceScanner};
use runit_core::{Error, Result, Service};
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use tracing::{debug, info};

/// User service directory
#[derive(Debug, Clone)]
pub struct UserServiceDir {
    path: PathBuf,
    services: HashMap<String, Service>,
}

impl UserServiceDir {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            services: HashMap::new(),
        }
    }

    pub fn scan(&mut self) -> Result<()> {
        self.services.clear();

        if !self.path.exists() {
            return Ok(());
        }

        for entry in std::fs::read_dir(&self.path)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_dir() {
                if let Ok(service) = Service::load_from_dir(&path) {
                    if service.validate().is_ok() {
                        self.services.insert(service.name.clone(), service);
                    }
                }
            }
        }

        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&Service> {
        self.services.get(name)
    }

    pub fn services(&self) -> Vec<String> {
        self.services.keys().cloned().collect()
    }
}

/// User service scanner
pub struct UserServiceScanner {
    dirs: Vec<PathBuf>,
}

impl UserServiceScanner {
    pub fn new(dirs: Vec<PathBuf>) -> Self {
        Self { dirs }
    }

    pub fn scan_all(&self) -> Result<Vec<Service>> {
        let mut services = Vec::new();
        
        for dir in &self.dirs {
            if !dir.exists() {
                continue;
            }
            
            for entry in std::fs::read_dir(dir)? {
                let entry = entry?;
                let path = entry.path();
                
                if path.is_dir() {
                    if let Ok(service) = Service::load_from_dir(&path) {
                        if service.validate().is_ok() {
                            services.push(service);
                        }
                    }
                }
            }
        }
        
        Ok(services)
    }
}