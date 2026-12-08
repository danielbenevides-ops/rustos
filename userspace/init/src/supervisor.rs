//! Service supervisor

use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use nix::sys::signal::{self, Signal};
use nix::unistd::Pid;
use tokio::process::Command as TokioCommand;
use tokio::time::{sleep, timeout};
use tracing::{info, warn, error, debug};

use crate::service::{Service, ServiceState, ServiceStatus, ServiceType, RestartPolicy};

pub struct Supervisor {
    services: Arc<Mutex<HashMap<String, SupervisedService>>>,
    children: Arc<Mutex<HashMap<u32, String>>>, // pid -> service name
}

struct SupervisedService {
    service: Service,
    state: ServiceState,
    child: Option<Child>,
}

impl Supervisor {
    pub fn new() -> Self {
        Self {
            services: Arc::new(Mutex::new(HashMap::new())),
            children: Arc::new(Mutex::new(HashMap::new())),
        }
    }
    
    pub async fn start_service(&self, service: Service) -> Result<()> {
        let name = service.name.clone();
        
        info!("Starting service: {}", name);
        
        // Check dependencies
        self.check_dependencies(&service).await?;
        
        // Update state
        {
            let mut services = self.services.lock().unwrap();
            if let Some(supervised) = services.get_mut(&name) {
                supervised.state.status = ServiceStatus::Activating;
                supervised.service = service.clone();
            } else {
                services.insert(name.clone(), SupervisedService {
                    service: service.clone(),
                    state: ServiceState {
                        status: ServiceStatus::Activating,
                        ..Default::default()
                    },
                    child: None,
                });
            }
        }
        
        // Start the service
        match service.service_type {
            ServiceType::Simple => self.start_simple(&service).await,
            ServiceType::Forking => self.start_forking(&service).await,
            ServiceType::Oneshot => self.start_oneshot(&service).await,
            ServiceType::Notify => self.start_notify(&service).await,
            ServiceType::Dbus => self.start_dbus(&service).await,
            ServiceType::Idle => self.start_idle(&service).await,
        }
    }
    
    async fn check_dependencies(&self, service: &Service) -> Result<()> {
        for dep in &service.dependencies {
            let services = self.services.lock().unwrap();
            if let Some(dep_service) = services.get(dep) {
                if dep_service.state.status != ServiceStatus::Active {
                    return Err(anyhow::anyhow!("Dependency {} not active", dep));
                }
            } else {
                return Err(anyhow::anyhow!("Dependency {} not found", dep));
            }
        }
        Ok(())
    }
    
    async fn start_simple(&self, service: &Service) -> Result<()> {
        let mut cmd = service.to_command();
        
        let mut child = TokioCommand::from(cmd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Failed to spawn service")?;
        
        let pid = child.id().unwrap_or(0);
        
        // Track child
        self.children.lock().unwrap().insert(pid, service.name.clone());
        
        // Update state
        {
            let mut services = self.services.lock().unwrap();
            if let Some(supervised) = services.get_mut(&service.name) {
                supervised.state.pid = Some(pid);
                supervised.state.status = ServiceStatus::Active;
                supervised.state.start_time = Some(std::time::SystemTime::now());
                supervised.child = Some(child.into_std().await);
            }
        }
        
        // Monitor in background
        let name = service.name.clone();
        let services = self.services.clone();
        let children = self.children.clone();
        let restart_policy = service.restart;
        let restart_delay = service.restart_delay;
        
        tokio::spawn(async move {
            // Wait for process to exit
            let mut child = child;
            let status = child.wait().await;
            
            // Remove from children
            children.lock().unwrap().remove(&pid);
            
            // Update state
            let mut services = services.lock().unwrap();
            if let Some(supervised) = services.get_mut(&name) {
                supervised.state.pid = None;
                supervised.child = None;
                
                match status {
                    Ok(exit_status) => {
                        if exit_status.success() {
                            supervised.state.status = ServiceStatus::Inactive;
                        } else {
                            supervised.state.status = ServiceStatus::Failed;
                            error!("Service {} exited with status: {:?}", name, exit_status);
                            
                            // Handle restart
                            if should_restart(restart_policy, exit_status) {
                                supervised.state.restart_count += 1;
                                supervised.state.last_restart = Some(std::time::SystemTime::now());
                                
                                // Restart after delay
                                sleep(restart_delay).await;
                                
                                // Restart logic would go here
                                warn!("Restarting service: {}", name);
                            }
                        }
                    }
                    Err(e) => {
                        supervised.state.status = ServiceStatus::Failed;
                        error!("Service {} failed: {}", name, e);
                    }
                }
            }
        });
        
        Ok(())
    }
    
    async fn start_forking(&self, service: &Service) -> Result<()> {
        // Forking services fork and the parent exits
        // The child continues running
        let mut cmd = service.to_command();
        
        let mut child = TokioCommand::from(cmd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Failed to spawn forking service")?;
        
        let pid = child.id().unwrap_or(0);
        
        // For forking, we wait for the parent to exit, then the child is the daemon
        // This is a simplified implementation
        let status = child.wait().await?;
        
        // The actual daemon would be a child of the forked process
        // In a real implementation, we'd use double-fork or pid files
        
        {
            let mut services = self.services.lock().unwrap();
            if let Some(supervised) = services.get_mut(&service.name) {
                if status.success() {
                    supervised.state.status = ServiceStatus::Active;
                    supervised.state.start_time = Some(std::time::SystemTime::now());
                } else {
                    supervised.state.status = ServiceStatus::Failed;
                }
            }
        }
        
        Ok(())
    }
    
    async fn start_oneshot(&self, service: &Service) -> Result<()> {
        let mut cmd = service.to_command();
        
        let mut child = TokioCommand::from(cmd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Failed to spawn oneshot service")?;
        
        // Wait for completion with timeout
        let result = timeout(service.timeout_start, child.wait()).await;
        
        let mut services = self.services.lock().unwrap();
        if let Some(supervised) = services.get_mut(&service.name) {
            match result {
                Ok(Ok(status)) => {
                    if status.success() {
                        supervised.state.status = ServiceStatus::Inactive;
                    } else {
                        supervised.state.status = ServiceStatus::Failed;
                        error!("Oneshot service {} failed with status: {:?}", service.name, status);
                    }
                }
                Ok(Err(e)) => {
                    supervised.state.status = ServiceStatus::Failed;
                    error!("Oneshot service {} error: {}", service.name, e);
                }
                Err(_) => {
                    supervised.state.status = ServiceStatus::Failed;
                    error!("Oneshot service {} timed out", service.name);
                    // Kill the process
                    if let Some(pid) = supervised.state.pid {
                        let _ = signal::kill(Pid::from_raw(pid as i32), Signal::SIGKILL);
                    }
                }
            }
        }
        
        Ok(())
    }
    
    async fn start_notify(&self, service: &Service) -> Result<()> {
        // Systemd-style notify protocol
        // For now, treat as simple
        self.start_simple(service).await
    }
    
    async fn start_dbus(&self, service: &Service) -> Result<()> {
        // D-Bus activation
        // For now, treat as simple
        self.start_simple(service).await
    }
    
    async fn start_idle(&self, service: &Service) -> Result<()> {
        // Start when system is idle
        // For now, treat as simple
        self.start_simple(service).await
    }
    
    pub async fn stop_service(&self, name: &str) -> Result<()> {
        info!("Stopping service: {}", name);
        
        let mut services = self.services.lock().unwrap();
        if let Some(supervised) = services.get_mut(name) {
            supervised.state.status = ServiceStatus::Deactivating;
            
            if let Some(pid) = supervised.state.pid {
                // Send SIGTERM
                signal::kill(Pid::from_raw(pid as i32), Signal::SIGTERM).ok();
                
                // Wait for graceful shutdown
                let timeout = supervised.service.timeout_stop;
                let start = Instant::now();
                
                while start.elapsed() < timeout {
                    if let Ok(Some(_)) = nix::sys::wait::waitpid(
                        Some(Pid::from_raw(pid as i32)), 
                        Some(nix::sys::wait::WaitPidFlag::WNOHANG)
                    ) {
                        break;
                    }
                    sleep(Duration::from_millis(100)).await;
                }
                
                // Force kill if still running
                let _ = signal::kill(Pid::from_raw(pid as i32), Signal::SIGKILL);
            }
            
            supervised.state.status = ServiceStatus::Inactive;
            supervised.state.pid = None;
        }
        
        Ok(())
    }
    
    pub async fn stop_all(&self) -> Result<()> {
        let names: Vec<String> = self.services.lock().unwrap().keys().cloned().collect();
        
        for name in names {
            self.stop_service(&name).await?;
        }
        
        Ok(())
    }
    
    pub async fn check_services(&self) {
        // Check for dead processes, handle restarts, etc.
        let mut services = self.services.lock().unwrap();
        
        for (name, supervised) in services.iter_mut() {
            if let Some(pid) = supervised.state.pid {
                // Check if process is still alive
                match nix::sys::signal::kill(Pid::from_raw(pid as i32), Signal::SIGCONT) {
                    Ok(_) => {
                        // Process exists
                    }
                    Err(nix::errno::Errno::ESRCH) => {
                        // Process dead
                        warn!("Service {} process {} died", name, pid);
                        supervised.state.pid = None;
                        supervised.child = None;
                        
                        if supervised.state.status == ServiceStatus::Active {
                            supervised.state.status = ServiceStatus::Failed;
                            
                            // Handle restart
                            if should_restart(supervised.service.restart, std::process::ExitStatus::default()) {
                                // Schedule restart
                            }
                        }
                    }
                    Err(e) => {
                        error!("Error checking service {}: {}", name, e);
                    }
                }
            }
        }
    }
    
    pub fn handle_child_exit(&self, pid: Pid) {
        let mut children = self.children.lock().unwrap();
        if let Some(name) = children.remove(&pid.as_raw()) {
            let mut services = self.services.lock().unwrap();
            if let Some(supervised) = services.get_mut(&name) {
                if supervised.state.pid == Some(pid.as_raw() as u32) {
                    supervised.state.pid = None;
                    supervised.child = None;
                }
            }
        }
    }
    
    pub fn has_running_services(&self) -> bool {
        self.services.lock().unwrap().values().any(|s| {
            matches!(s.state.status, ServiceStatus::Active | ServiceStatus::Activating)
        })
    }
    
    pub fn get_service_state(&self, name: &str) -> Option<ServiceState> {
        self.services.lock().unwrap().get(name).map(|s| s.state.clone())
    }
}

fn should_restart(policy: RestartPolicy, exit_status: std::process::ExitStatus) -> bool {
    match policy {
        RestartPolicy::No => false,
        RestartPolicy::Always => true,
        RestartPolicy::OnFailure => !exit_status.success(),
        RestartPolicy::OnAbnormal => {
            // Exited with signal or core dump
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                exit_status.signal().is_some() || exit_status.core_dumped()
            }
            #[cfg(not(unix))]
            {
                !exit_status.success()
            }
        }
        RestartPolicy::OnWatchdog => false, // Would need watchdog integration
        RestartPolicy::OnAbort => {
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                exit_status.signal() == Some(Signal::SIGABRT as i32)
            }
            #[cfg(not(unix))]
            {
                false
            }
        }
    }
}

impl Default for Supervisor {
    fn default() -> Self {
        Self::new()
    }
}