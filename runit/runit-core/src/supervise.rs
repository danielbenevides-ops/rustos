//! Service supervision and process management

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, Mutex, RwLock, broadcast};
use tokio::time::{interval, timeout, sleep};
use tracing::{debug, error, info, warn, instrument};

#[cfg(unix)]
use nix::sys::signal::{Signal as NixSignal, kill};
#[cfg(unix)]
use nix::unistd::Pid;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::{
    Error, Result, Service, ServiceState, ServiceStatus, ServiceEvent, RunScript, FinishScript,
    RestartPolicy, HealthCheck, NotifyType, StdioConfig, ResourceLimits, ControlCommand,
    service::Condition,
};

/// Supervised service instance
pub struct SupervisedService {
    /// Service definition
    service: Arc<RwLock<Service>>,
    /// Current state
    state: Arc<RwLock<ServiceState>>,
    /// Process handle
    process: Arc<Mutex<Option<Child>>>,
    /// Process ID
    pid: Arc<RwLock<Option<u32>>>,
    /// Start time
    started_at: Arc<RwLock<Option<DateTime<Utc>>>>,
    /// Exit code
    exit_code: Arc<RwLock<Option<i32>>>,
    /// Restart count
    restart_count: Arc<RwLock<u32>>,
    /// Health check failure count
    health_failures: Arc<RwLock<u32>>,
    /// Last health check time
    last_health_check: Arc<RwLock<Option<Instant>>>,
    /// Event sender
    event_tx: broadcast::Sender<ServiceEvent>,
    /// Control receiver
    control_rx: Arc<Mutex<Option<mpsc::Receiver<ControlCommand>>>>,
    /// Shutdown signal
    shutdown: Arc<Mutex<bool>>,
    /// Supervisor reference (weak)
    supervisor: Weak<Supervisor>,
}

impl SupervisedService {
    /// Create a new supervised service
    pub fn new(
        service: Service,
        event_tx: broadcast::Sender<ServiceEvent>,
        supervisor: Weak<Supervisor>,
    ) -> Self {
        let (control_tx, control_rx) = mpsc::channel(32);
        
        Self {
            service: Arc::new(RwLock::new(service)),
            state: Arc::new(RwLock::new(ServiceState::Down)),
            process: Arc::new(Mutex::new(None)),
            pid: Arc::new(RwLock::new(None)),
            started_at: Arc::new(RwLock::new(None)),
            exit_code: Arc::new(RwLock::new(None)),
            restart_count: Arc::new(RwLock::new(0)),
            health_failures: Arc::new(RwLock::new(0)),
            last_health_check: Arc::new(RwLock::new(None)),
            event_tx,
            control_rx: Arc::new(Mutex::new(Some(control_rx))),
            shutdown: Arc::new(Mutex::new(false)),
            supervisor,
        }
    }

    /// Get service name
    pub fn name(&self) -> String {
        self.service.blocking_read().name.clone()
    }

    /// Get current state
    pub async fn state(&self) -> ServiceState {
        *self.state.read().await
    }

    /// Get process ID
    pub async fn pid(&self) -> Option<u32> {
        *self.pid.read().await
    }

    /// Get status
    pub async fn status(&self) -> ServiceStatus {
        let service = self.service.read().await;
        let state = *self.state.read().await;
        let pid = *self.pid.read().await;
        let exit_code = *self.exit_code.read().await;
        let started_at = *self.started_at.read().await;
        let restart_count = *self.restart_count.read().await;
        let enabled = service.enabled;

        let uptime = started_at.map(|start| {
            (Utc::now() - start).num_seconds().max(0) as u64
        });

        ServiceStatus {
            name: service.name.clone(),
            state,
            pid,
            exit_code,
            started_at,
            uptime,
            restart_count,
            enabled,
            supervised: true,
            dependencies: service.all_dependencies(),
            resource_usage: None, // TODO: implement resource monitoring
        }
    }

    /// Start the service
    #[instrument(skip(self))]
    pub async fn start(&self) -> Result<()> {
        let mut state = self.state.write().await;
        if state.is_active() {
            return Err(Error::AlreadyRunning(self.name()));
        }
        
        *state = ServiceState::Starting;
        drop(state);

        // Check conditions
        self.check_conditions().await?;

        // Start dependencies first
        self.start_dependencies().await?;

        // Spawn the process
        self.spawn_process().await?;

        // Wait for readiness notification
        self.wait_for_ready().await?;

        // Start health checks if configured
        if self.service.read().await.run.health_check.is_some() {
            self.start_health_checks().await;
        }

        info!("Service {} started", self.name());
        Ok(())
    }

    /// Stop the service
    #[instrument(skip(self))]
    pub async fn stop(&self, force: bool) -> Result<()> {
        let mut state = self.state.write().await;
        if state.is_terminal() {
            return Err(Error::NotRunning(self.name()));
        }

        *state = ServiceState::Stopping;
        drop(state);

        // Send TERM signal
        if let Some(pid) = *self.pid.read().await {
            let _ = kill(Pid::from_raw(pid as i32), NixSignal::SIGTERM);
        }

        // Wait for process to exit
        let stop_timeout = self.service.read().await.run.stop_timeout;
        let result = timeout(stop_timeout, self.wait_for_exit()).await;

        if result.is_err() || (result.is_ok() && result.unwrap().is_err()) {
            if force {
                // Send KILL signal
                if let Some(pid) = *self.pid.read().await {
                    let _ = kill(Pid::from_raw(pid as i32), NixSignal::SIGKILL);
                }
                let _ = timeout(Duration::from_secs(5), self.wait_for_exit()).await;
            } else {
                return Err(Error::Timeout(format!("Service {} did not stop in time", self.name())));
            }
        }

        // Run finish script
        self.run_finish_script().await?;

        // Update state
        *self.state.write().await = ServiceState::Down;
        *self.pid.write().await = None;
        *self.started_at.write().await = None;
        *self.process.lock().await = None;

        info!("Service {} stopped", self.name());
        Ok(())
    }

    /// Restart the service
    pub async fn restart(&self) -> Result<()> {
        let state = *self.state.read().await;
        if state.is_terminal() {
            return self.start().await;
        }
        
        *self.state.write().await = ServiceState::Restarting;
        self.stop(false).await?;
        self.start().await
    }

    /// Send signal to service
    #[cfg(unix)]
    pub async fn signal(&self, signal: NixSignal) -> Result<()> {
        if let Some(pid) = *self.pid.read().await {
            kill(Pid::from_raw(pid as i32), signal)
                .map_err(|e| Error::Process(crate::error::ProcessError::SendFailed(e.to_string())))?;
        } else {
            return Err(Error::NotRunning(self.name()));
        }
        Ok(())
    }

    /// Send signal to service (Windows stub)
    #[cfg(not(unix))]
    pub async fn signal(&self, _signal: i32) -> Result<()> {
        Err(Error::NotRunning(self.name()))
    }

    /// Pause the service (SIGSTOP)
    #[cfg(unix)]
    pub async fn pause(&self) -> Result<()> {
        let mut state = self.state.write().await;
        if *state != ServiceState::Running {
            return Err(Error::InvalidState("pause".to_string(), state.to_string()));
        }
        self.signal(NixSignal::SIGSTOP).await?;
        *state = ServiceState::Paused;
        Ok(())
    }

    /// Pause the service (Windows stub)
    #[cfg(not(unix))]
    pub async fn pause(&self) -> Result<()> {
        Err(Error::InvalidState("pause".to_string(), "Windows not supported".to_string()))
    }

    /// Resume the service (SIGCONT)
    #[cfg(unix)]
    pub async fn resume(&self) -> Result<()> {
        let mut state = self.state.write().await;
        if *state != ServiceState::Paused {
            return Err(Error::InvalidState("resume".to_string(), state.to_string()));
        }
        self.signal(NixSignal::SIGCONT).await?;
        *state = ServiceState::Running;
        Ok(())
    }

    /// Resume the service (Windows stub)
    #[cfg(not(unix))]
    pub async fn resume(&self) -> Result<()> {
        Err(Error::InvalidState("resume".to_string(), "Windows not supported".to_string()))
    }

    /// Enable the service
    pub async fn enable(&self) -> Result<()> {
        let mut service = self.service.write().await;
        service.enabled = true;
        
        // Create symlink in service directory
        #[cfg(unix)]
        {
            if let Some(path) = &service.path {
                let enabled_dir = path.parent().unwrap().join("enabled");
                std::fs::create_dir_all(&enabled_dir)?;
                let link_path = enabled_dir.join(&service.name);
                if !link_path.exists() {
                    std::os::unix::fs::symlink(path, &link_path)?;
                }
            }
        }

        self.emit_event(ServiceEvent::Enabled {
            name: service.name.clone(),
            timestamp: Utc::now(),
        }).await;
        
        Ok(())
    }

    /// Disable the service
    pub async fn disable(&self) -> Result<()> {
        let mut service = self.service.write().await;
        service.enabled = false;
        
        // Remove symlink
        if let Some(path) = &service.path {
            let enabled_dir = path.parent().unwrap().join("enabled");
            let link_path = enabled_dir.join(&service.name);
            if link_path.exists() {
                std::fs::remove_file(&link_path)?;
            }
        }

        self.emit_event(ServiceEvent::Disabled {
            name: service.name.clone(),
            timestamp: Utc::now(),
        }).await;
        
        Ok(())
    }

    /// Reload service configuration
    pub async fn reload(&self) -> Result<()> {
        if let Some(path) = &self.service.read().await.path {
            let new_service = Service::load_from_dir(path)?;
            new_service.validate()?;
            
            let mut service = self.service.write().await;
            let old_run = std::mem::replace(&mut service.run, new_service.run);
            let old_finish = std::mem::replace(&mut service.finish, new_service.finish);
            service.metadata = new_service.metadata;
            service.enabled = new_service.enabled;
            service.static_service = new_service.static_service;
            service.aliases = new_service.aliases;
            
            // If running, may need to restart to apply changes
            if service.run.command != old_run.command || service.run.args != old_run.args {
                drop(service);
                self.restart().await?;
            }
        }
        
        self.emit_event(ServiceEvent::ConfigChanged {
            name: self.name(),
            timestamp: Utc::now(),
        }).await;
        
        Ok(())
    }

    /// Run health check
    pub async fn health_check(&self) -> Result<bool> {
        let health_check = {
            let service = self.service.read().await;
            service.run.health_check.clone()
        };

        if let Some(hc) = health_check {
            *self.state.write().await = ServiceState::HealthChecking;
            
            let result = self.run_health_check(&hc).await;
            
            match result {
                Ok(healthy) => {
                    if healthy {
                        *self.health_failures.write().await = 0;
                        *self.state.write().await = ServiceState::Running;
                    } else {
                        let mut failures = self.health_failures.write().await;
                        *failures += 1;
                        if *failures >= hc.retries && hc.restart_on_failure {
                            drop(failures);
                            warn!("Health check failed {} times, restarting service {}", hc.retries, self.name());
                            self.emit_event(ServiceEvent::HealthCheckFailed {
                                name: self.name(),
                                reason: "Health check failed".to_string(),
                                timestamp: Utc::now(),
                            }).await;
                            return self.restart().await.map(|_| false);
                        }
                        *self.state.write().await = ServiceState::Running;
                    }
                    Ok(healthy)
                }
                Err(e) => {
                    *self.state.write().await = ServiceState::Running;
                    Err(e)
                }
            }
        } else {
            Ok(true) // No health check configured = healthy
        }
    }

    // Private methods

    async fn check_conditions(&self) -> Result<()> {
        let condition = {
            let service = self.service.read().await;
            service.run.condition.clone()
        };

        if let Some(cond) = condition {
            if !self.evaluate_condition(&cond).await? {
                return Err(Error::Config(crate::error::ConfigError::ValidationFailed(
                    format!("Condition not met: {:?}", cond)
                )));
            }
        }
        Ok(())
    }

    async fn evaluate_condition(&self, condition: &Condition) -> Result<bool> {
        match condition {
            Condition::PathExists { path } => Ok(path.exists()),
            Condition::PathNotExists { path } => Ok(!path.exists()),
            Condition::Executable { path } => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    Ok(path.metadata().map(|m| m.mode() & 0o111 != 0).unwrap_or(false))
                }
                #[cfg(not(unix))]
                Ok(false)
            }
            Condition::UserExists { user } => {
                #[cfg(unix)]
                Ok(nix::unistd::User::from_name(user)?.is_some())
                #[cfg(not(unix))]
                Ok(false)
            }
            Condition::GroupExists { group } => {
                #[cfg(unix)]
                Ok(nix::unistd::Group::from_name(group)?.is_some())
                #[cfg(not(unix))]
                Ok(false)
            }
            Condition::ServiceActive { service } => {
                if let Some(sup) = self.supervisor.upgrade() {
                    Ok(sup.is_active(service).await)
                } else {
                    Ok(false)
                }
            }
            Condition::ServiceInactive { service } => {
                if let Some(sup) = self.supervisor.upgrade() {
                    Ok(!sup.is_active(service).await)
                } else {
                    Ok(true)
                }
            }
            Condition::KernelVersion { min_version } => {
                let version = std::fs::read_to_string("/proc/sys/kernel/osrelease")?;
                Ok(version.trim() >= min_version.as_str())
            }
            Condition::InContainer => {
                Ok(std::path::Path::new("/.dockerenv").exists() || 
                   std::fs::read_to_string("/proc/1/cgroup").map(|c| c.contains("docker")).unwrap_or(false))
            }
            Condition::NotInContainer => {
                Ok(!std::path::Path::new("/.dockerenv").exists() && 
                   !std::fs::read_to_string("/proc/1/cgroup").map(|c| c.contains("docker")).unwrap_or(false))
            }
            Condition::Architecture { arch } => {
                Ok(std::env::consts::ARCH == arch)
            }
            Condition::Capability { cap } => {
                // Check if capability is available
                #[cfg(unix)]
                {
                    use std::os::unix::process::CommandExt;
                    let output = Command::new("capsh").arg("--decode=").arg(cap).output().await?;
                    Ok(output.status.success())
                }
                #[cfg(not(unix))]
                Ok(false)
            }
            Condition::Script { command, args } => {
                let output = Command::new(command).args(args).output().await?;
                Ok(output.status.success())
            }
            Condition::True => Ok(true),
            Condition::False => Ok(false),
        }
    }

    async fn start_dependencies(&self) -> Result<()> {
        let deps = {
            let service = self.service.read().await;
            service.run.requires.clone()
        };

        if let Some(sup) = self.supervisor.upgrade() {
            for dep in deps {
                sup.start_service(&dep).await?;
            }
        }
        Ok(())
    }

    #[instrument(skip(self))]
    async fn spawn_process(&self) -> Result<()> {
        let (service, run) = {
            let service = self.service.read().await;
            (service.clone(), service.run.clone())
        };

        let mut cmd = Command::new(&run.command);
        cmd.args(&run.args);

        // Set working directory
        if let Some(dir) = run.working_dir {
            cmd.current_dir(dir);
        } else if let Some(path) = &service.path {
            cmd.current_dir(path);
        }

        // Set environment
        for (k, v) in &run.env {
            cmd.env(k, v);
        }

        // Set user/group
        #[cfg(unix)]
        {
            if let Some(user) = &run.user {
                // Would need to use setuid via pre-exec
                // For now, document that user should be set via sudo/runuser in script
            }
        }

        // Set stdio
        cmd.stdin(match run.stdin {
            StdioConfig::Inherit => Stdio::inherit(),
            StdioConfig::Null => Stdio::null(),
            StdioConfig::Journal => Stdio::piped(),
            StdioConfig::File { path, append } => {
                let file = std::fs::OpenOptions::new()
                    .create(true)
                    .write(true)
                    .append(append)
                    .open(path)?;
                Stdio::from(file)
            }
            StdioConfig::Pipe => Stdio::piped(),
            StdioConfig::Socket { .. } => Stdio::piped(), // TODO: implement socket
        });

        cmd.stdout(match run.stdout {
            StdioConfig::Inherit => Stdio::inherit(),
            StdioConfig::Null => Stdio::null(),
            StdioConfig::Journal => Stdio::piped(),
            StdioConfig::File { path, append } => {
                let file = std::fs::OpenOptions::new()
                    .create(true)
                    .write(true)
                    .append(append)
                    .open(path)?;
                Stdio::from(file)
            }
            StdioConfig::Pipe => Stdio::piped(),
            StdioConfig::Socket { .. } => Stdio::piped(),
        });

        cmd.stderr(match run.stderr {
            StdioConfig::Inherit => Stdio::inherit(),
            StdioConfig::Null => Stdio::null(),
            StdioConfig::Journal => Stdio::piped(),
            StdioConfig::File { path, append } => {
                let file = std::fs::OpenOptions::new()
                    .create(true)
                    .write(true)
                    .append(append)
                    .open(path)?;
                Stdio::from(file)
            }
            StdioConfig::Pipe => Stdio::piped(),
            StdioConfig::Socket { .. } => Stdio::piped(),
        });

        // Process options
        if run.new_session {
            #[cfg(unix)]
            {
                use std::os::unix::process::CommandExt;
                unsafe {
                    cmd.pre_exec(|| {
                        nix::unistd::setsid().map_err(|e| std::io::Error::other(e))?;
                        Ok(())
                    });
                }
            }
        }

        if run.close_fds {
            // Close all file descriptors except stdio
            #[cfg(unix)]
            {
                use std::os::unix::process::CommandExt;
                unsafe {
                    cmd.pre_exec(|| {
                        for fd in 3..1024 {
                            let _ = nix::unistd::close(fd);
                        }
                        Ok(())
                    });
                }
            }
        }

        // Preserve specific FDs
        for fd in &run.preserve_fds {
            // Would need special handling
        }

        // Set resource limits
        self.apply_resource_limits(&mut cmd, &run.limits).await?;

        // Spawn
        let mut child = cmd.spawn()
            .map_err(|e| Error::Process(crate::error::ProcessError::SpawnFailed(e.to_string())))?;

        let pid = child.id().ok_or_else(|| 
            Error::Process(crate::error::ProcessError::SpawnFailed("Failed to get PID".to_string())))?;

        *self.pid.write().await = Some(pid);
        *self.process.lock().await = Some(child);
        *self.started_at.write().await = Some(Utc::now());
        *self.state.write().await = ServiceState::Running;

        // Emit started event
        self.emit_event(ServiceEvent::Started {
            name: service.name.clone(),
            pid,
            timestamp: Utc::now(),
        }).await;

        // Start process monitor
        self.monitor_process().await;

        Ok(())
    }

    async fn apply_resource_limits(&self, cmd: &mut Command, limits: &ResourceLimits) -> Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            use nix::sys::resource::{setrlimit, Resource};

            if let Some(limit) = limits.max_open_files {
                unsafe {
                    cmd.pre_exec(move || {
                        setrlimit(Resource::RLIMIT_NOFILE, limit, limit).map_err(|e| std::io::Error::other(e))?;
                        Ok(())
                    });
                }
            }

            if let Some(limit) = limits.max_processes {
                unsafe {
                    cmd.pre_exec(move || {
                        setrlimit(Resource::RLIMIT_NPROC, limit, limit).map_err(|e| std::io::Error::other(e))?;
                        Ok(())
                    });
                }
            }

            if let Some(limit) = limits.max_file_size {
                unsafe {
                    cmd.pre_exec(move || {
                        setrlimit(Resource::RLIMIT_FSIZE, limit, limit).map_err(|e| std::io::Error::other(e))?;
                        Ok(())
                    });
                }
            }

            if let Some(limit) = limits.max_core_size {
                unsafe {
                    cmd.pre_exec(move || {
                        setrlimit(Resource::RLIMIT_CORE, limit, limit).map_err(|e| std::io::Error::other(e))?;
                        Ok(())
                    });
                }
            }

            if let Some(limit) = limits.max_data {
                unsafe {
                    cmd.pre_exec(move || {
                        setrlimit(Resource::RLIMIT_DATA, limit, limit).map_err(|e| std::io::Error::other(e))?;
                        Ok(())
                    });
                }
            }

            if let Some(limit) = limits.max_stack {
                unsafe {
                    cmd.pre_exec(move || {
                        setrlimit(Resource::RLIMIT_STACK, limit, limit).map_err(|e| std::io::Error::other(e))?;
                        Ok(())
                    });
                }
            }

            if let Some(limit) = limits.max_rss {
                unsafe {
                    cmd.pre_exec(move || {
                        setrlimit(Resource::RLIMIT_RSS, limit, limit).map_err(|e| std::io::Error::other(e))?;
                        Ok(())
                    });
                }
            }

            if let Some(limit) = limits.max_address_space {
                unsafe {
                    cmd.pre_exec(move || {
                        setrlimit(Resource::RLIMIT_AS, limit, limit).map_err(|e| std::io::Error::other(e))?;
                        Ok(())
                    });
                }
            }

            if let Some(limit) = limits.max_locked_memory {
                unsafe {
                    cmd.pre_exec(move || {
                        setrlimit(Resource::RLIMIT_MEMLOCK, limit, limit).map_err(|e| std::io::Error::other(e))?;
                        Ok(())
                    });
                }
            }
        }
        Ok(())
    }

    async fn wait_for_ready(&self) -> Result<()> {
        let notify = {
            let service = self.service.read().await;
            service.run.notify
        };

        match notify {
            NotifyType::None => Ok(()),
            NotifyType::Systemd => {
                // Wait for READY=1 on notification socket
                // TODO: implement sd_notify listener
                sleep(Duration::from_millis(100)).await;
                Ok(())
            }
            NotifyType::Socket => {
                // Wait for notification on socket
                sleep(Duration::from_millis(100)).await;
                Ok(())
            }
            NotifyType::File { path } => {
                // Wait for file to be created
                let start = Instant::now();
                let timeout = self.service.read().await.run.start_timeout;
                while !path.exists() {
                    if start.elapsed() > timeout {
                        return Err(Error::Timeout("Ready file not created".to_string()));
                    }
                    sleep(Duration::from_millis(50)).await;
                }
                Ok(())
            }
            NotifyType::Exec { command } => {
                // Execute command and wait for success
                let output = Command::new("sh").arg("-c").arg(&command).output().await?;
                if !output.status.success() {
                    return Err(Error::Process(crate::error::ProcessError::Exited {
                        code: output.status.code().unwrap_or(-1),
                        msg: String::from_utf8_lossy(&output.stderr).to_string(),
                    }));
                }
                Ok(())
            }
        }
    }

    async fn monitor_process(&self) {
        let process = self.process.clone();
        let state = self.state.clone();
        let pid = self.pid.clone();
        let exit_code = self.exit_code.clone();
        let started_at = self.started_at.clone();
        let restart_count = self.restart_count.clone();
        let service_name = self.name();
        let service = self.service.clone();
        let event_tx = self.event_tx.clone();
        let supervisor = self.supervisor.clone();
        let shutdown = self.shutdown.clone();

        tokio::spawn(async move {
            let mut child = {
                let mut proc = process.lock().await;
                proc.take()
            };

            if let Some(mut child) = child {
                let wait_result = child.wait().await;
                
                let code = match wait_result {
                    Ok(status) => {
                        if status.success() {
                            0
                        } else {
                            status.code().unwrap_or(-1)
                        }
                    }
                    Err(e) => {
                        error!("Error waiting for service {}: {}", service_name, e);
                        -1
                    }
                };

                *exit_code.write().await = Some(code);
                *pid.write().await = None;
                *process.lock().await = None;

                // Check if we should restart
                let should_restart = {
                    let service = service.read().await;
                    service.run.restart.should_restart(Some(code), None)
                };

                let is_shutdown = *shutdown.lock().await;

                if should_restart && !is_shutdown {
                    // Restart the service
                    *restart_count.write().await += 1;
                    
                    event_tx.send(ServiceEvent::Restarted {
                        name: service_name.clone(),
                        pid: 0, // Will be updated on new spawn
                        timestamp: Utc::now(),
                    }).ok();

                    // Small delay before restart
                    sleep(Duration::from_secs(1)).await;
                    
                    if let Some(sup) = supervisor.upgrade() {
                        let _ = sup.restart_service(&service_name).await;
                    }
                } else {
                    *state.write().await = if code == 0 {
                        ServiceState::Down
                    } else {
                        ServiceState::Failed
                    };
                    
                    event_tx.send(ServiceEvent::Stopped {
                        name: service_name.clone(),
                        exit_code: code,
                        timestamp: Utc::now(),
                    }).ok();
                }
            }
        });
    }

    async fn wait_for_exit(&self) -> Result<()> {
        let mut child = {
            let mut proc = self.process.lock().await;
            proc.take()
        };

        if let Some(mut child) = child {
            child.wait().await
                .map_err(|e| Error::Process(crate::error::ProcessError::WaitFailed(e.to_string())))?;
        }
        Ok(())
    }

    async fn run_finish_script(&self) -> Result<()> {
        let finish = {
            let service = self.service.read().await;
            service.finish.clone()
        };

        if finish.command.is_empty() {
            return Ok();
        }

        let exit_code = *self.exit_code.read().await;
        let signaled = exit_code.map(|c| c < 0).unwrap_or(false);
        let timed_out = false; // TODO: track timeout

        let should_run = (finish.on_normal_exit && exit_code == Some(0)) ||
                         (finish.on_signal && signaled) ||
                         (finish.on_timeout && timed_out);

        if !should_run {
            return Ok();
        }

        let mut cmd = Command::new(&finish.command);
        cmd.args(&finish.args);

        if let Some(dir) = finish.working_dir {
            cmd.current_dir(dir);
        } else if let Some(path) = &self.service.read().await.path {
            cmd.current_dir(path);
        }

        for (k, v) in &finish.env {
            cmd.env(k, v);
        }

        let _ = timeout(finish.timeout, cmd.output()).await;
        Ok(())
    }

    async fn start_health_checks(&self) {
        let health_check = {
            let service = self.service.read().await;
            service.run.health_check.clone()
        };

        if let Some(hc) = health_check {
            let service = self.service.clone();
            let state = self.state.clone();
            let health_failures = self.health_failures.clone();
            let last_check = self.last_health_check.clone();
            let event_tx = self.event_tx.clone();
            let supervisor = self.supervisor.clone();
            let shutdown = self.shutdown.clone();
            let name = self.name();

            tokio::spawn(async move {
                // Wait for start period
                sleep(hc.start_period).await;

                let mut interval = interval(hc.interval);
                
                loop {
                    interval.tick().await;
                    
                    if *shutdown.lock().await {
                        break;
                    }

                    let current_state = *state.read().await;
                    if !current_state.is_active() {
                        break;
                    }

                    *last_check.write().await = Some(Instant::now());
                    
                    // Run health check
                    let result = Self::run_health_check_static(&hc).await;
                    
                    match result {
                        Ok(healthy) => {
                            if healthy {
                                *health_failures.write().await = 0;
                            } else {
                                let mut failures = health_failures.write().await;
                                *failures += 1;
                                if *failures >= hc.retries && hc.restart_on_failure {
                                    drop(failures);
                                    warn!("Health check failed {} times, restarting service {}", hc.retries, name);
                                    event_tx.send(ServiceEvent::HealthCheckFailed {
                                        name: name.clone(),
                                        reason: "Health check failed".to_string(),
                                        timestamp: Utc::now(),
                                    }).ok();
                                    
                                    if let Some(sup) = supervisor.upgrade() {
                                        let _ = sup.restart_service(&name).await;
                                    }
                                    break;
                                }
                            }
                        }
                        Err(e) => {
                            error!("Health check error for {}: {}", name, e);
                        }
                    }
                }
            });
        }
    }

    async fn run_health_check(&self, hc: &HealthCheck) -> Result<bool> {
        Self::run_health_check_static(hc).await
    }

    async fn run_health_check_static(hc: &HealthCheck) -> Result<bool> {
        let mut cmd = Command::new(&hc.command);
        cmd.args(&hc.args);
        
        let output = timeout(hc.timeout, cmd.output()).await
            .map_err(|_| Error::Timeout("Health check timed out".to_string()))?;
        
        Ok(output.status.success())
    }

    async fn emit_event(&self, event: ServiceEvent) {
        let _ = self.event_tx.send(event);
    }
}

/// Supervision tree managing multiple services
pub struct Supervisor {
    /// Services by name
    services: Arc<RwLock<HashMap<String, Arc<SupervisedService>>>>,
    /// Event broadcaster
    event_tx: broadcast::Sender<ServiceEvent>,
    /// Service directory
    service_dir: PathBuf,
    /// Enabled services directory
    enabled_dir: PathBuf,
    /// Shutdown flag
    shutdown: Arc<Mutex<bool>>,
}

impl Supervisor {
    /// Create a new supervisor
    pub fn new(service_dir: PathBuf) -> Self {
        let (event_tx, _) = broadcast::channel(1024);
        let enabled_dir = service_dir.join("enabled");
        
        Self {
            services: Arc::new(RwLock::new(HashMap::new())),
            event_tx,
            service_dir,
            enabled_dir,
            shutdown: Arc::new(Mutex::new(false)),
        }
    }

    /// Get event receiver
    pub fn subscribe(&self) -> broadcast::Receiver<ServiceEvent> {
        self.event_tx.subscribe()
    }

    /// Load all services from directory
    pub async fn load_services(&self) -> Result<()> {
        let mut services = self.services.write().await;
        
        for entry in std::fs::read_dir(&self.service_dir)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_dir() {
                if let Ok(service) = Service::load_from_dir(&path) {
                    if service.validate().is_ok() {
                        let supervised = Arc::new(SupervisedService::new(
                            service,
                            self.event_tx.clone(),
                            Arc::downgrade(&self.into()), // This won't work, need different approach
                        ));
                        services.insert(supervised.name(), supervised);
                    }
                }
            }
        }
        
        Ok(())
    }

    /// Add a service
    pub async fn add_service(&self, service: Service) -> Result<()> {
        service.validate()?;
        let supervised = Arc::new(SupervisedService::new(
            service,
            self.event_tx.clone(),
            // Need weak reference to self - use a different pattern
            std::sync::Weak::new(),
        ));
        
        self.services.write().await.insert(supervised.name(), supervised);
        Ok(())
    }

    /// Remove a service
    pub async fn remove_service(&self, name: &str) -> Result<()> {
        self.services.write().await.remove(name);
        Ok(())
    }

    /// Get a service
    pub async fn get_service(&self, name: &str) -> Option<Arc<SupervisedService>> {
        self.services.read().await.get(name).cloned()
    }

    /// List all services
    pub async fn list_services(&self) -> Vec<String> {
        self.services.read().await.keys().cloned().collect()
    }

    /// Start a service
    pub async fn start_service(&self, name: &str) -> Result<()> {
        if let Some(service) = self.get_service(name).await {
            service.start().await
        } else {
            Err(Error::ServiceNotFound(name.to_string()))
        }
    }

    /// Stop a service
    pub async fn stop_service(&self, name: &str, force: bool) -> Result<()> {
        if let Some(service) = self.get_service(name).await {
            service.stop(force).await
        } else {
            Err(Error::ServiceNotFound(name.to_string()))
        }
    }

    /// Restart a service
    pub async fn restart_service(&self, name: &str) -> Result<()> {
        if let Some(service) = self.get_service(name).await {
            service.restart().await
        } else {
            Err(Error::ServiceNotFound(name.to_string()))
        }
    }

    /// Enable a service
    pub async fn enable_service(&self, name: &str) -> Result<()> {
        if let Some(service) = self.get_service(name).await {
            service.enable().await
        } else {
            Err(Error::ServiceNotFound(name.to_string()))
        }
    }

    /// Disable a service
    pub async fn disable_service(&self, name: &str) -> Result<()> {
        if let Some(service) = self.get_service(name).await {
            service.disable().await
        } else {
            Err(Error::ServiceNotFound(name.to_string()))
        }
    }

    /// Check if service is active
    pub async fn is_active(&self, name: &str) -> bool {
        if let Some(service) = self.get_service(name).await {
            service.state().await.is_active()
        } else {
            false
        }
    }

    /// Get service status
    pub async fn service_status(&self, name: &str) -> Result<ServiceStatus> {
        if let Some(service) = self.get_service(name).await {
            Ok(service.status().await)
        } else {
            Err(Error::ServiceNotFound(name.to_string()))
        }
    }

    /// Start all enabled services
    pub async fn start_all_enabled(&self) -> Result<()> {
        let services = self.list_services().await;
        for name in services {
            if let Some(svc) = self.get_service(&name).await {
                let enabled = svc.service.read().await.enabled;
                if enabled {
                    let _ = svc.start().await;
                }
            }
        }
        Ok(())
    }

    /// Stop all services
    pub async fn stop_all(&self, force: bool) -> Result<()> {
        let services = self.list_services().await;
        for name in services {
            if let Some(svc) = self.get_service(&name).await {
                let _ = svc.stop(force).await;
            }
        }
        Ok(())
    }

    /// Shutdown supervisor
    pub async fn shutdown(&self) -> Result<()> {
        *self.shutdown.lock().await = true;
        self.stop_all(true).await
    }
}

/// Supervision tree for managing multiple supervisors
pub struct SupervisionTree {
    /// Root supervisor
    root: Arc<Supervisor>,
    /// Child supervision trees
    children: Arc<RwLock<Vec<Arc<SupervisionTree>>>>,
}

impl SupervisionTree {
    /// Create a new supervision tree
    pub fn new(service_dir: PathBuf) -> Self {
        Self {
            root: Arc::new(Supervisor::new(service_dir)),
            children: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Get root supervisor
    pub fn root(&self) -> Arc<Supervisor> {
        self.root.clone()
    }

    /// Add child tree
    pub async fn add_child(&self, tree: Arc<SupervisionTree>) {
        self.children.write().await.push(tree);
    }

    /// Start all services in tree
    pub async fn start_all(&self) -> Result<()> {
        self.root.start_all_enabled().await?;
        for child in self.children.read().await.iter() {
            child.start_all().await?;
        }
        Ok(())
    }

    /// Stop all services in tree
    pub async fn stop_all(&self, force: bool) -> Result<()> {
        let children = self.children.read().await.clone();
        for child in children {
            Box::pin(child.stop_all(force)).await?;
        }
        self.root.stop_all(force).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_supervisor_creation() {
        let dir = tempdir().unwrap();
        let sup = Supervisor::new(dir.path().to_path_buf());
        assert!(sup.list_services().await.is_empty());
    }
}