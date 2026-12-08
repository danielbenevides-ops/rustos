//! Container representation and lifecycle management

pub mod state;

use oci_spec::runtime::{Spec, Process, Root, Mount, Linux, LinuxNamespace, LinuxNamespaceType, LinuxResources};
use rustos_runc_namespace::NamespaceManager;
use rustos_runc_cgroup::CgroupManager;
use rustos_runc_rootless::RootlessConfig;
use crate::process::spawn_container_process;
use crate::hooks;
use crate::RuntimeError;
use nix::unistd::{Pid, getpid};
use nix::sys::wait::{waitpid, WaitStatus};
use nix::sys::signal::{Signal, kill};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use tokio::sync::Mutex as AsyncMutex;
use tracing::{debug, info, warn, error};
use anyhow::Result as AnyResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerState {
    Created,
    Running,
    Stopped(String), // exit reason
    Paused,
    Checkpointed,
    Error(String),
}

impl ContainerState {
    pub fn is_running(&self) -> bool {
        matches!(self, ContainerState::Running)
    }
    
    pub fn is_stopped(&self) -> bool {
        matches!(self, ContainerState::Stopped(_))
    }
}

#[derive(Debug, Clone)]
pub struct ContainerSummary {
    pub id: String,
    pub state: ContainerState,
    pub pid: Option<u32>,
    pub created_at: std::time::SystemTime,
    pub bundle: PathBuf,
}

pub struct Container {
    id: String,
    bundle: PathBuf,
    spec: Spec,
    state: Arc<AsyncMutex<ContainerState>>,
    pid: Arc<AsyncMutex<Option<Pid>>>,
    namespace_manager: Arc<Mutex<NamespaceManager>>,
    cgroup_manager: Arc<Mutex<Option<CgroupManager>>>,
    rootless: bool,
    rootless_config: RootlessConfig,
    created_at: std::time::SystemTime,
    exec_instances: Arc<AsyncMutex<HashMap<String, crate::exec::ExecInstance>>>,
}

impl Container {
    pub fn new(
        id: String,
        bundle: PathBuf,
        spec: Spec,
        rootless: bool,
        rootless_config: RootlessConfig,
    ) -> Result<Self, RuntimeError> {
        let namespace_manager = NamespaceManager::new(rootless);
        let state = ContainerState::Created;
        let created_at = std::time::SystemTime::now();
        
        Ok(Self {
            id,
            bundle,
            spec,
            state: Arc::new(AsyncMutex::new(state)),
            pid: Arc::new(AsyncMutex::new(None)),
            namespace_manager: Arc::new(Mutex::new(namespace_manager)),
            cgroup_manager: Arc::new(Mutex::new(None)),
            rootless,
            rootless_config,
            created_at,
            exec_instances: Arc::new(AsyncMutex::new(HashMap::new())),
        })
    }
    
    pub fn id(&self) -> &str {
        &self.id
    }
    
    pub fn bundle(&self) -> &Path {
        &self.bundle
    }
    
    pub fn spec(&self) -> &Spec {
        &self.spec
    }
    
    pub fn rootless(&self) -> bool {
        self.rootless
    }
    
    pub async fn state(&self) -> ContainerState {
        self.state.lock().await.clone()
    }
    
    pub fn is_running(&self) -> bool {
        // This is a synchronous check - for async use state().await
        false // Placeholder
    }
    
    pub async fn start(&self) -> Result<(), RuntimeError> {
        let mut state = self.state.lock().await;
        if *state != ContainerState::Created {
            return Err(RuntimeError::InvalidState(format!(
                "Cannot start container in state: {:?}", *state
            )));
        }
        
        // Setup namespaces
        if let Some(linux) = self.spec.linux() {
            if let Some(namespaces) = linux.namespaces() {
                self.namespace_manager.lock().unwrap()
                    .create_namespaces(namespaces)?;
            }
        }
        
        // Setup cgroups
        let cgroup_manager = CgroupManager::new(&self.id, None, self.rootless)?;
        if let Some(linux) = self.spec.linux() {
            if let Some(resources) = linux.resources() {
                cgroup_manager.apply_resources(resources)?;
            }
        }
        
        // Store cgroup manager
        *self.cgroup_manager.lock().unwrap() = Some(cgroup_manager);
        
        // Setup rootless uid/gid maps
        if self.rootless {
            rustos_runc_rootless::configure_uid_gid_maps()?;
        }
        
        // Spawn container process
        let rootfs = self.bundle.join(self.spec.root().map(|r| r.path()).unwrap_or("rootfs"));
        let pid = spawn_container_process(&self.spec, &rootfs, None, self.rootless)?;
        
        // Add process to cgroup
        if let Some(cgroup) = self.cgroup_manager.lock().unwrap().as_ref() {
            cgroup.add_process(pid)?;
        }
        
        *self.pid.lock().await = Some(pid);
        *state = ContainerState::Running;
        
        info!("Container {} started with PID {}", self.id, pid);
        
        // Wait for process in background
        let pid_clone = pid;
        let state_clone = self.state.clone();
        let cgroup_clone = self.cgroup_manager.clone();
        let id_clone = self.id.clone();
        
        tokio::spawn(async move {
            Self::wait_process(pid_clone, state_clone, cgroup_clone, id_clone).await;
        });
        
        Ok(())
    }
    
    async fn wait_process(
        pid: Pid,
        state: Arc<AsyncMutex<ContainerState>>,
        cgroup_manager: Arc<Mutex<Option<CgroupManager>>>,
        container_id: String,
    ) {
        match waitpid(pid, None) {
            Ok(WaitStatus::Exited(_, exit_code)) => {
                info!("Container {} exited with code {}", container_id, exit_code);
                *state.lock().await = ContainerState::Stopped(format!("exit code: {}", exit_code));
                
                // Cleanup cgroup
                if let Some(cgroup) = cgroup_manager.lock().unwrap().take() {
                    let _ = cgroup.remove();
                }
            }
            Ok(WaitStatus::Signaled(_, signal, _)) => {
                info!("Container {} killed by signal {:?}", container_id, signal);
                *state.lock().await = ContainerState::Stopped(format!("signal: {:?}", signal));
                
                if let Some(cgroup) = cgroup_manager.lock().unwrap().take() {
                    let _ = cgroup.remove();
                }
            }
            Ok(status) => {
                warn!("Container {} wait returned unexpected status: {:?}", container_id, status);
            }
            Err(e) => {
                error!("Container {} wait failed: {}", container_id, e);
                *state.lock().await = ContainerState::Error(e.to_string());
            }
        }
    }
    
    pub async fn exec(&self, process: &Process, detach: bool) -> Result<crate::exec::ExecInstance, RuntimeError> {
        let state = self.state.lock().await;
        if !state.is_running() {
            return Err(RuntimeError::InvalidState("Container not running".to_string()));
        }
        drop(state);
        
        let pid = self.pid.lock().await.ok_or_else(|| 
            RuntimeError::Process("Container PID not found".to_string())
        )?;
        
        // Enter container namespaces
        self.namespace_manager.lock().unwrap().enter_namespaces()?;
        
        // Create exec instance
        let exec_id = uuid::Uuid::new_v4().to_string();
        let exec_instance = crate::exec::ExecInstance::new(
            exec_id.clone(),
            self.id.clone(),
            pid,
            process.clone(),
            detach,
        ).await?;
        
        self.exec_instances.lock().await.insert(exec_id, exec_instance.clone());
        
        Ok(exec_instance)
    }
    
    pub async fn kill(&self, signal: Signal) -> Result<(), RuntimeError> {
        let pid = self.pid.lock().await.ok_or_else(|| 
            RuntimeError::Process("Container PID not found".to_string())
        )?;
        
        kill(pid, signal).map_err(|e| RuntimeError::Process(e.to_string()))?;
        Ok(())
    }
    
    pub async fn pause(&self) -> Result<(), RuntimeError> {
        let mut state = self.state.lock().await;
        if !state.is_running() {
            return Err(RuntimeError::InvalidState("Container not running".to_string()));
        }
        
        if let Some(cgroup) = self.cgroup_manager.lock().unwrap().as_ref() {
            cgroup.freeze()?;
        }
        
        *state = ContainerState::Paused;
        Ok(())
    }
    
    pub async fn resume(&self) -> Result<(), RuntimeError> {
        let mut state = self.state.lock().await;
        if *state != ContainerState::Paused {
            return Err(RuntimeError::InvalidState("Container not paused".to_string()));
        }
        
        if let Some(cgroup) = self.cgroup_manager.lock().unwrap().as_ref() {
            cgroup.thaw()?;
        }
        
        *state = ContainerState::Running;
        Ok(())
    }
    
    pub async fn cleanup(&self) -> Result<(), RuntimeError> {
        // Cleanup namespaces (they're cleaned up when processes exit)
        // Cleanup cgroup
        if let Some(cgroup) = self.cgroup_manager.lock().unwrap().take() {
            let _ = cgroup.remove();
        }
        
        // Remove bundle directory
        if self.bundle.exists() {
            std::fs::remove_dir_all(&self.bundle)
                .map_err(|e| RuntimeError::Io(e))?;
        }
        
        Ok(())
    }
    
    pub fn summary(&self) -> ContainerSummary {
        ContainerSummary {
            id: self.id.clone(),
            state: ContainerState::Created, // Would need async to get actual state
            pid: None,
            created_at: self.created_at,
            bundle: self.bundle.clone(),
        }
    }
    
    pub fn set_state(&self, state: ContainerState) {
        // This is a hack for testing - in real code use async
        // For now we'll use a blocking approach
        let rt = tokio::runtime::Handle::try_current();
        if let Ok(handle) = rt {
            handle.block_on(async {
                *self.state.lock().await = state;
            });
        }
    }
}

impl Clone for Container {
    fn clone(&self) -> Self {
        Self {
            id: self.id.clone(),
            bundle: self.bundle.clone(),
            spec: self.spec.clone(),
            state: self.state.clone(),
            pid: self.pid.clone(),
            namespace_manager: self.namespace_manager.clone(),
            cgroup_manager: self.cgroup_manager.clone(),
            rootless: self.rootless,
            rootless_config: self.rootless_config.clone(),
            created_at: self.created_at,
            exec_instances: self.exec_instances.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oci_spec::runtime::{Spec, RootBuilder, ProcessBuilder, LinuxBuilder};
    
    #[test]
    fn test_container_state() {
        assert!(ContainerState::Running.is_running());
        assert!(!ContainerState::Created.is_running());
        assert!(ContainerState::Stopped("test".to_string()).is_stopped());
    }
}