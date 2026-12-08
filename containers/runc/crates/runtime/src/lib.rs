//! Core runtime logic for rustos-runc
//! Container lifecycle, OCI hooks, exec, checkpoint/restore

pub mod container;
pub mod state;
pub mod hooks;
pub mod exec;
pub mod checkpoint;
pub mod spec;
pub mod signal;
pub mod console;

use oci_spec::runtime::{Spec, Process, Root, Mount, Linux, LinuxNamespace, LinuxNamespaceType};
use rustos_runc_spec::{RustOSContainerSpec, validate_spec, SpecError};
use rustos_runc_namespace::NamespaceManager;
use rustos_runc_cgroup::CgroupManager;
use rustos_runc_rootless::{RootlessConfig, configure_uid_gid_maps};
use nix::unistd::{Pid, fork, ForkResult, getpid, setsid, setuid, setgid};
use nix::sys::signal::{Signal, kill};
use nix::sys::wait::{waitpid, WaitStatus};
use nix::pty::{forkpty, Winsize};
use std::os::unix::io::{AsRawFd, FromRawFd, IntoRawFd};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{debug, info, warn, error};
use thiserror::Error;
use anyhow::Result as AnyResult;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("Container not found: {0}")]
    NotFound(String),
    
    #[error("Container already exists: {0}")]
    AlreadyExists(String),
    
    #[error("Invalid container state: {0}")]
    InvalidState(String),
    
    #[error("Spec validation failed: {0}")]
    SpecValidation(#[from] SpecError),
    
    #[error("Namespace error: {0}")]
    Namespace(#[from] rustos_runc_namespace::NamespaceError),
    
    #[error("Cgroup error: {0}")]
    Cgroup(#[from] rustos_runc_cgroup::CgroupError),
    
    #[error("Rootless error: {0}")]
    Rootless(#[from] rustos_runc_rootless::RootlessError),
    
    #[error("Process error: {0}")]
    Process(String),
    
    #[error("Hook error: {0}")]
    Hook(String),
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Nix error: {0}")]
    Nix(#[from] nix::Error),
}

pub type Result<T> = std::result::Result<T, RuntimeError>;

/// Container ID type
pub type ContainerId = String;

/// Runtime instance managing containers
pub struct Runtime {
    root_path: PathBuf,
    containers: Arc<Mutex<std::collections::HashMap<ContainerId, container::Container>>>,
    rootless: bool,
    rootless_config: RootlessConfig,
}

impl Runtime {
    pub fn new(root_path: PathBuf, rootless: bool) -> Self {
        Self {
            root_path,
            containers: Arc::new(Mutex::new(std::collections::HashMap::new())),
            rootless,
            rootless_config: RootlessConfig::default(),
        }
    }
    
    /// Create a new container from OCI spec
    pub async fn create(&self, container_id: &str, spec: &Spec) -> Result<container::Container> {
        // Validate spec
        validate_spec(spec)?;
        
        // Check if container already exists
        let mut containers = self.containers.lock().await;
        if containers.contains_key(container_id) {
            return Err(RuntimeError::AlreadyExists(container_id.to_string()));
        }
        
        // Create container directory
        let container_dir = self.root_path.join(container_id);
        std::fs::create_dir_all(&container_dir)?;
        
        // Save spec
        let spec_path = container_dir.join("config.json");
        let spec_json = serde_json::to_string_pretty(spec)?;
        std::fs::write(&spec_path, spec_json)?;
        
        // Create container object
        let container = container::Container::new(
            container_id.to_string(),
            container_dir,
            spec.clone(),
            self.rootless,
            self.rootless_config.clone(),
        )?;
        
        containers.insert(container_id.to_string(), container.clone());
        
        // Run prestart hooks
        self.run_hooks(&container, &spec, "prestart").await?;
        
        info!("Created container: {}", container_id);
        Ok(container)
    }
    
    /// Start a created container
    pub async fn start(&self, container_id: &str) -> Result<()> {
        let mut containers = self.containers.lock().await;
        let container = containers.get_mut(container_id)
            .ok_or_else(|| RuntimeError::NotFound(container_id.to_string()))?;
        
        container.start().await?;
        
        // Run poststart hooks
        let spec = container.spec();
        drop(containers);
        self.run_hooks(container, spec, "poststart").await?;
        
        info!("Started container: {}", container_id);
        Ok(())
    }
    
    /// Run a container (create + start)
    pub async fn run(&self, container_id: &str, spec: &Spec) -> Result<()> {
        let container = self.create(container_id, spec).await?;
        let spec = container.spec().clone();
        let container_id = container.id().to_string();
        
        // Start in background
        let containers = self.containers.clone();
        let runtime = self.clone();
        tokio::spawn(async move {
            if let Err(e) = runtime.start(&container_id).await {
                error!("Failed to start container {}: {}", container_id, e);
                let mut containers = containers.lock().await;
                if let Some(c) = containers.get_mut(&container_id) {
                    c.set_state(container::ContainerState::Stopped(e.to_string()));
                }
            }
        });
        
        Ok(())
    }
    
    /// Exec a process in a running container
    pub async fn exec(
        &self,
        container_id: &str,
        process: &Process,
        detach: bool,
    ) -> Result<exec::ExecInstance> {
        let containers = self.containers.lock().await;
        let container = containers.get(container_id)
            .ok_or_else(|| RuntimeError::NotFound(container_id.to_string()))?;
        
        if !container.is_running() {
            return Err(RuntimeError::InvalidState("Container not running".to_string()));
        }
        
        let exec_instance = container.exec(process, detach).await?;
        Ok(exec_instance)
    }
    
    /// Kill a container
    pub async fn kill(&self, container_id: &str, signal: Signal) -> Result<()> {
        let mut containers = self.containers.lock().await;
        let container = containers.get_mut(container_id)
            .ok_or_else(|| RuntimeError::NotFound(container_id.to_string()))?;
        
        container.kill(signal).await?;
        Ok(())
    }
    
    /// Delete a container
    pub async fn delete(&self, container_id: &str, force: bool) -> Result<()> {
        let mut containers = self.containers.lock().await;
        let container = containers.get(container_id)
            .ok_or_else(|| RuntimeError::NotFound(container_id.to_string()))?;
        
        if container.is_running() && !force {
            return Err(RuntimeError::InvalidState("Container is running, use force".to_string()));
        }
        
        // Run poststop hooks
        let spec = container.spec();
        self.run_hooks(container, spec, "poststop").await?;
        
        container.cleanup().await?;
        containers.remove(container_id);
        
        info!("Deleted container: {}", container_id);
        Ok(())
    }
    
    /// Get container state
    pub async fn state(&self, container_id: &str) -> Result<container::ContainerState> {
        let containers = self.containers.lock().await;
        let container = containers.get(container_id)
            .ok_or_else(|| RuntimeError::NotFound(container_id.to_string()))?;
        
        Ok(container.state())
    }
    
    /// List containers
    pub async fn list(&self) -> Vec<container::ContainerSummary> {
        let containers = self.containers.lock().await;
        containers.values().map(|c| c.summary()).collect()
    }
    
    /// Run OCI hooks
    async fn run_hooks(
        &self,
        container: &container::Container,
        spec: &Spec,
        stage: &str,
    ) -> Result<()> {
        if let Some(linux) = spec.linux() {
            if let Some(hooks) = linux.hooks() {
                let hook_list = match stage {
                    "prestart" => hooks.prestart(),
                    "poststart" => hooks.poststart(),
                    "poststop" => hooks.poststop(),
                    _ => return Ok(()),
                };
                
                for hook in hook_list {
                    hooks::run_hook(container, hook, spec).await
                        .map_err(|e| RuntimeError::Hook(e.to_string()))?;
                }
            }
        }
        Ok(())
    }
    
    /// Checkpoint a container (CRIU)
    pub async fn checkpoint(&self, container_id: &str, path: &Path) -> Result<()> {
        let containers = self.containers.lock().await;
        let container = containers.get(container_id)
            .ok_or_else(|| RuntimeError::NotFound(container_id.to_string()))?;
        
        if !container.is_running() {
            return Err(RuntimeError::InvalidState("Container not running".to_string()));
        }
        
        checkpoint::checkpoint_container(container, path).await?;
        Ok(())
    }
    
    /// Restore a container from checkpoint
    pub async fn restore(&self, container_id: &str, path: &Path) -> Result<()> {
        let container = checkpoint::restore_container(container_id, path, self.rootless).await?;
        
        let mut containers = self.containers.lock().await;
        containers.insert(container_id.to_string(), container);
        
        Ok(())
    }
}

impl Clone for Runtime {
    fn clone(&self) -> Self {
        Self {
            root_path: self.root_path.clone(),
            containers: self.containers.clone(),
            rootless: self.rootless,
            rootless_config: self.rootless_config.clone(),
        }
    }
}

/// Container process management
pub mod process {
    use super::*;
    use nix::unistd::{Pid, fork, ForkResult, execvp, setsid, setuid, setgid, chdir};
    use nix::fcntl::{open, OFlag};
    use nix::sys::stat::Mode;
    use std::ffi::CString;
    use std::os::unix::io::{AsRawFd, FromRawFd};
    
    /// Spawn a new process in container namespaces
    pub fn spawn_container_process(
        spec: &Spec,
        rootfs: &Path,
        console_socket: Option<&Path>,
        rootless: bool,
    ) -> Result<Pid> {
        let process = spec.process().ok_or_else(|| RuntimeError::Process("No process config".to_string()))?;
        
        // Fork the process
        match unsafe { fork() }? {
            ForkResult::Parent { child } => {
                Ok(child)
            }
            ForkResult::Child => {
                // Child process - setup and exec
                setup_child_process(spec, rootfs, console_socket, rootless)?;
                unreachable!("execvp should not return");
            }
        }
    }
    
    fn setup_child_process(
        spec: &Spec,
        rootfs: &Path,
        console_socket: Option<&Path>,
        rootless: bool,
    ) -> Result<()> {
        // Create new session
        setsid().map_err(|e| RuntimeError::Process(format!("setsid failed: {}", e)))?;
        
        // Setup rootfs
        chdir(rootfs).map_err(|e| RuntimeError::Process(format!("chdir failed: {}", e)))?;
        
        // Setup console if provided
        if let Some(socket) = console_socket {
            setup_console(socket)?;
        }
        
        // Setup user/group if rootless
        if rootless {
            if let Some(user) = spec.process().and_then(|p| p.user()) {
                if let Some(uid) = user.uid() {
                    setuid(Uid::from_raw(uid)).map_err(|e| RuntimeError::Process(format!("setuid failed: {}", e)))?;
                }
                if let Some(gid) = user.gid() {
                    setgid(Gid::from_raw(gid)).map_err(|e| RuntimeError::Process(format!("setgid failed: {}", e)))?;
                }
                if let Some(additional_gids) = user.additional_gids() {
                    nix::unistd::setgroups(additional_gids.iter().map(|g| Gid::from_raw(*g)).collect::<Vec<_>>().as_slice())
                        .map_err(|e| RuntimeError::Process(format!("setgroups failed: {}", e)))?;
                }
            }
        }
        
        // Setup environment
        if let Some(env) = spec.process().and_then(|p| p.env()) {
            for var in env {
                if let Some(eq) = var.find('=') {
                    let (key, value) = var.split_at(eq);
                    std::env::set_var(key, &value[1..]);
                }
            }
        }
        
        // Setup working directory
        if let Some(cwd) = spec.process().and_then(|p| p.cwd()) {
            chdir(cwd).map_err(|e| RuntimeError::Process(format!("chdir to cwd failed: {}", e)))?;
        }
        
        // Exec the process
        let args: Vec<CString> = spec.process()
            .and_then(|p| p.args())
            .unwrap_or(&[])
            .iter()
            .map(|s| CString::new(s.as_str()).unwrap())
            .collect();
        
        if args.is_empty() {
            return Err(RuntimeError::Process("No command specified".to_string()));
        }
        
        let cmd = &args[0];
        let args_ref: Vec<&std::ffi::CStr> = args.iter().map(|s| s.as_c_str()).collect();
        
        execvp(cmd, &args_ref).map_err(|e| RuntimeError::Process(format!("execvp failed: {}", e)))?;
        
        Ok(())
    }
    
    fn setup_console(socket_path: &Path) -> Result<()> {
        // Connect to console socket and setup stdio
        // This is a simplified version
        Ok(())
    }
}

/// Signal handling for containers
pub mod signal {
    use nix::sys::signal::{Signal, kill};
    use nix::unistd::Pid;
    
    pub fn forward_signal(pid: Pid, signal: Signal) -> nix::Result<()> {
        kill(pid, signal)
    }
    
    pub fn setup_signal_handlers() {
        // Setup signal forwarding from runtime to container
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oci_spec::runtime::{Spec, RootBuilder, ProcessBuilder, LinuxBuilder};
    use tempfile::TempDir;
    
    #[tokio::test]
    async fn test_runtime_create() {
        let temp_dir = TempDir::new().unwrap();
        let runtime = Runtime::new(temp_dir.path().to_path_buf(), false);
        
        let spec = Spec::default()
            .with_root(RootBuilder::default().path("rootfs").build().unwrap())
            .with_process(ProcessBuilder::default()
                .args(vec!["/bin/sleep", "10"])
                .build()
                .unwrap())
            .with_linux(LinuxBuilder::default().build().unwrap());
        
        let container = runtime.create("test-container", &spec).await;
        assert!(container.is_ok());
    }
}