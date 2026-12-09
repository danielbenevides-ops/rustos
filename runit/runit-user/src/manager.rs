//! User service manager

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::fs;
use tokio::sync::RwLock;
use tokio::process::Command;
use tracing::{debug, error, info, warn};
use runit_core::{Error, Result, Service, ServiceState, ControlCommand};
use nix::unistd::{Uid, Gid, User, Group};
use crate::session::UserSession;

/// User manager configuration
#[derive(Debug, Clone)]
pub struct UserManagerConfig {
    /// Base directory for user services
    pub base_dir: PathBuf,
    /// Service directory name
    pub service_dir_name: String,
    /// Log directory name
    pub log_dir_name: String,
    /// Runtime directory
    pub runtime_dir: PathBuf,
    /// Enable user services by default
    pub enable_by_default: bool,
    /// Default resource limits
    pub default_limits: Option<runit_core::ResourceLimits>,
    /// Max services per user
    pub max_services: usize,
}

impl Default for UserManagerConfig {
    fn default() -> Self {
        Self {
            base_dir: PathBuf::from("/home"),
            service_dir_name: ".config/runit/sv".to_string(),
            log_dir_name: ".local/log/runit".to_string(),
            runtime_dir: PathBuf::from("/run/user"),
            enable_by_default: false,
            default_limits: None,
            max_services: 100,
        }
    }
}

/// User service manager
pub struct UserServiceManager {
    uid: u32,
    config: UserManagerConfig,
    user: User,
    service_dir: PathBuf,
    log_dir: PathBuf,
    runtime_dir: PathBuf,
    control_socket: PathBuf,
    session: Option<UserSession>,
    services: Arc<RwLock<HashMap<String, UserService>>>,
    running: Arc<RwLock<bool>>,
}

/// User service info
#[derive(Debug, Clone)]
pub struct UserService {
    pub service: Service,
    pub enabled: bool,
    pub state: ServiceState,
    pub pid: Option<u32>,
}

impl UserServiceManager {
    /// Create a new user service manager
    pub async fn new(uid: u32, config: UserManagerConfig) -> Result<Self> {
        let user = User::from_uid(Uid::from_raw(uid))?
            .ok_or_else(|| Error::Other(format!("User {} not found", uid)))?;

        let service_dir = config.base_dir.join(&user.name).join(&config.service_dir_name);
        let log_dir = config.base_dir.join(&user.name).join(&config.log_dir_name);
        let runtime_dir = config.runtime_dir.join(uid.to_string());
        let control_socket = runtime_dir.join("runit/control");

        // Create directories
        fs::create_dir_all(&service_dir).await?;
        fs::create_dir_all(&log_dir).await?;
        fs::create_dir_all(&runtime_dir).await?;
        fs::create_dir_all(control_socket.parent().unwrap()).await?;

        // Set ownership
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let _ = nix::unistd::chown(&service_dir, Some(Uid::from_raw(uid)), Some(Gid::from_raw(user.gid.as_raw())));
            let _ = nix::unistd::chown(&log_dir, Some(Uid::from_raw(uid)), Some(Gid::from_raw(user.gid.as_raw())));
            let _ = nix::unistd::chown(&runtime_dir, Some(Uid::from_raw(uid)), Some(Gid::from_raw(user.gid.as_raw())));
        }

        Ok(Self {
            uid,
            config,
            user,
            service_dir,
            log_dir,
            runtime_dir,
            control_socket,
            session: None,
            services: Arc::new(RwLock::new(HashMap::new())),
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Start user service manager
    pub async fn start(&self) -> Result<()> {
        let mut running = self.running.write().await;
        if *running {
            return Ok(());
        }
        *running = true;

        // Load services
        self.load_services().await?;

        // Start enabled services
        self.start_enabled().await?;

        // Start control socket
        self.start_control_socket().await?;

        info!("User service manager started for {}", self.user.name);
        Ok(())
    }

    /// Stop user service manager
    pub async fn stop(&self) -> Result<()> {
        let mut running = self.running.write().await;
        *running = false;

        // Stop all services
        self.stop_all().await?;

        // Remove control socket
        if self.control_socket.exists() {
            fs::remove_file(&self.control_socket).await.ok();
        }

        info!("User service manager stopped for {}", self.user.name);
        Ok(())
    }

    /// Load services from directory
    async fn load_services(&self) -> Result<()> {
        let mut services = self.services.write().await;
        
        if !self.service_dir.exists() {
            return Ok(());
        }

        for entry in fs::read_dir(&self.service_dir).await? {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_dir() {
                if let Ok(service) = Service::load_from_dir(&path) {
                    let enabled = self.is_enabled(&service.name).await;
                    services.insert(service.name.clone(), UserService {
                        service,
                        enabled,
                        state: ServiceState::Down,
                        pid: None,
                    });
                }
            }
        }

        info!("Loaded {} user services for {}", services.len(), self.user.name);
        Ok(())
    }

    /// Check if service is enabled
    async fn is_enabled(&self, name: &str) -> bool {
        let enabled_dir = self.service_dir.join("enabled");
        let link = enabled_dir.join(name);
        link.exists()
    }

    /// Start enabled services
    async fn start_enabled(&self) -> Result<()> {
        let services = self.services.read().await;
        for (name, svc) in services.iter() {
            if svc.enabled {
                self.start_service(name).await?;
            }
        }
        Ok(())
    }

    /// Start a service
    pub async fn start_service(&self, name: &str) -> Result<()> {
        let mut services = self.services.write().await;
        if let Some(svc) = services.get_mut(name) {
            if svc.state.is_active() {
                return Err(Error::AlreadyRunning(name.to_string()));
            }
            
            svc.state = ServiceState::Starting;
            
            // Spawn process as user
            let pid = self.spawn_service(&svc.service).await?;
            
            svc.state = ServiceState::Running;
            svc.pid = Some(pid);
            
            info!("Started user service {} (pid: {})", name, pid);
        }
        Ok(())
    }

    /// Spawn service process as user
    async fn spawn_service(&self, service: &Service) -> Result<u32> {
        let run = &service.run;
        
        let mut cmd = Command::new(&run.command);
        cmd.args(&run.args);
        
        if let Some(dir) = &run.working_dir {
            cmd.current_dir(dir);
        } else {
            cmd.current_dir(&self.service_dir.join(&service.name));
        }

        for (k, v) in &run.env {
            cmd.env(k, v);
        }

        // Set user/group
        cmd.uid(self.uid);
        cmd.gid(self.user.gid.as_raw());
        
        // Set supplementary groups
        // Would need additional setup

        // Set resource limits
        if let Some(limits) = &self.config.default_limits {
            // Apply limits
        }

        let mut child = cmd.spawn()
            .map_err(|e| Error::Other(format!("Failed to spawn: {}", e)))?;

        let pid = child.id().ok_or_else(|| Error::Other("Failed to get PID".to_string()))?;
        
        // Detach (we don't wait)
        tokio::spawn(async move {
            let _ = child.wait().await;
        });

        Ok(pid)
    }

    /// Stop a service
    pub async fn stop_service(&self, name: &str) -> Result<()> {
        let mut services = self.services.write().await;
        if let Some(svc) = services.get_mut(name) {
            if !svc.state.is_active() {
                return Err(Error::NotRunning(name.to_string()));
            }
            
            if let Some(pid) = svc.pid {
                let _ = nix::sys::signal::kill(
                    nix::unistd::Pid::from_raw(pid as i32),
                    nix::sys::signal::Signal::SIGTERM
                );
            }
            
            svc.state = ServiceState::Down;
            svc.pid = None;
        }
        Ok(())
    }

    /// Stop all services
    async fn stop_all(&self) -> Result<()> {
        let services = self.services.read().await;
        for (name, _) in services.iter() {
            self.stop_service(name).await?;
        }
        Ok(())
    }

    /// Enable a service
    pub async fn enable_service(&self, name: &str) -> Result<()> {
        let mut services = self.services.write().await;
        if let Some(svc) = services.get_mut(name) {
            svc.enabled = true;
            
            let enabled_dir = self.service_dir.join("enabled");
            fs::create_dir_all(&enabled_dir).await?;
            
            let service_path = self.service_dir.join(name);
            let link_path = enabled_dir.join(name);
            
            if !link_path.exists() {
                #[cfg(unix)]
                std::os::unix::fs::symlink(&service_path, &link_path)?;
            }
        }
        Ok(())
    }

    /// Disable a service
    pub async fn disable_service(&self, name: &str) -> Result<()> {
        let mut services = self.services.write().await;
        if let Some(svc) = services.get_mut(name) {
            svc.enabled = false;
            
            let link_path = self.service_dir.join("enabled").join(name);
            if link_path.exists() {
                fs::remove_file(&link_path).await?;
            }
        }
        Ok(())
    }

    /// Get service status
    pub async fn service_status(&self, name: &str) -> Result<runit_core::ServiceStatus> {
        let services = self.services.read().await;
        if let Some(svc) = services.get(name) {
            Ok(runit_core::ServiceStatus {
                name: name.to_string(),
                state: svc.state,
                pid: svc.pid,
                exit_code: None,
                started_at: None,
                uptime: None,
                restart_count: 0,
                enabled: svc.enabled,
                supervised: true,
                dependencies: svc.service.all_dependencies(),
                resource_usage: None,
            })
        } else {
            Err(Error::ServiceNotFound(name.to_string()))
        }
    }

    /// List services
    pub async fn list_services(&self) -> Vec<String> {
        self.services.read().await.keys().cloned().collect()
    }

    /// Start control socket
    async fn start_control_socket(&self) -> Result<()> {
        // Would start Unix socket for control
        Ok(())
    }

    /// Get user UID
    pub fn uid(&self) -> u32 {
        self.uid
    }

    /// Get user name
    pub fn user_name(&self) -> &str {
        &self.user.name
    }

    /// Get service directory
    pub fn service_dir(&self) -> &Path {
        &self.service_dir
    }

    /// Get log directory
    pub fn log_dir(&self) -> &Path {
        &self.log_dir
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_user_service_manager() {
        let dir = tempdir().unwrap();
        let config = UserManagerConfig {
            base_dir: dir.path().to_path_buf(),
            runtime_dir: dir.path().join("run"),
            ..Default::default()
        };
        
        // Would need actual user to test fully
    }
}