//! Cgroup manager implementation

use crate::{CgroupConfig, CgroupController, CgroupScope};
use runit_core::{Error, Result, Service};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use cgroups::v2::Manager as CgroupsManager;
use tracing::{debug, info};

impl CgroupManager {
    /// Create a new cgroup controller for a service
    pub fn controller(&self, service: &str) -> Result<CgroupController> {
        let cgroups = self.service_cgroups.blocking_read();
        if let Some(path) = cgroups.get(service) {
            let manager = self.manager.load_cgroup(path)?;
            Ok(CgroupController::new(service.to_string(), manager))
        } else {
            Err(Error::ServiceNotFound(service.to_string()))
        }
    }

    /// Get cgroup scope for a service
    pub fn scope(&self, service: &str) -> Result<CgroupScope> {
        let cgroups = self.service_cgroups.blocking_read();
        if let Some(path) = cgroups.get(service) {
            Ok(CgroupScope::new(service.to_string(), path.clone()))
        } else {
            Err(Error::ServiceNotFound(service.to_string()))
        }
    }
}