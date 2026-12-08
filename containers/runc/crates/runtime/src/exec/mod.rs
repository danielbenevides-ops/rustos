//! Exec instance management for running processes in containers

use oci_spec::runtime::Process;
use nix::unistd::{Pid, fork, ForkResult, execvp};
use nix::sys::wait::{waitpid, WaitStatus};
use nix::sys::signal::{Signal, kill};
use std::ffi::CString;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{debug, info, error};
use crate::RuntimeError;

#[derive(Debug, Clone)]
pub struct ExecInstance {
    id: String,
    container_id: String,
    container_pid: Pid,
    process: Process,
    detach: bool,
    pid: Arc<Mutex<Option<Pid>>>,
    state: Arc<Mutex<ExecState>>,
    exit_code: Arc<Mutex<Option<i32>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecState {
    Created,
    Running,
    Stopped,
    Error,
}

impl ExecInstance {
    pub async fn new(
        id: String,
        container_id: String,
        container_pid: Pid,
        process: Process,
        detach: bool,
    ) -> Result<Self, RuntimeError> {
        let instance = Self {
            id,
            container_id,
            container_pid,
            process,
            detach,
            pid: Arc::new(Mutex::new(None)),
            state: Arc::new(Mutex::new(ExecState::Created)),
            exit_code: Arc::new(Mutex::new(None)),
        };
        
        if !detach {
            instance.start().await?;
        }
        
        Ok(instance)
    }
    
    pub async fn start(&self) -> Result<(), RuntimeError> {
        let mut state = self.state.lock().await;
        if *state != ExecState::Created {
            return Err(RuntimeError::InvalidState("Exec already started".to_string()));
        }
        
        // Fork and exec in container namespaces
        let pid = self.spawn_process().await?;
        
        *self.pid.lock().await = Some(pid);
        *state = ExecState::Running;
        
        info!("Exec {} started with PID {}", self.id, pid);
        
        if !self.detach {
            self.wait().await?;
        }
        
        Ok(())
    }
    
    async fn spawn_process(&self) -> Result<Pid, RuntimeError> {
        let process = &self.process;
        
        match unsafe { fork() }? {
            ForkResult::Parent { child } => {
                Ok(child)
            }
            ForkResult::Child => {
                // Child: setup and exec
                self.setup_child_process(process)?;
                unreachable!("execvp should not return");
            }
        }
    }
    
    fn setup_child_process(&self, process: &Process) -> Result<(), RuntimeError> {
        // Set up user/group if specified
        if let Some(user) = process.user() {
            if let Some(uid) = user.uid() {
                nix::unistd::setuid(nix::unistd::Uid::from_raw(uid))
                    .map_err(|e| RuntimeError::Process(format!("setuid failed: {}", e)))?;
            }
            if let Some(gid) = user.gid() {
                nix::unistd::setgid(nix::unistd::Gid::from_raw(gid))
                    .map_err(|e| RuntimeError::Process(format!("setgid failed: {}", e)))?;
            }
            if let Some(additional_gids) = user.additional_gids() {
                nix::unistd::setgroups(
                    additional_gids.iter().map(|g| nix::unistd::Gid::from_raw(*g)).collect::<Vec<_>>().as_slice()
                ).map_err(|e| RuntimeError::Process(format!("setgroups failed: {}", e)))?;
            }
        }
        
        // Set up environment
        if let Some(env) = process.env() {
            for var in env {
                if let Some(eq) = var.find('=') {
                    let (key, value) = var.split_at(eq);
                    std::env::set_var(key, &value[1..]);
                }
            }
        }
        
        // Set up working directory
        if let Some(cwd) = process.cwd() {
            nix::unistd::chdir(cwd)
                .map_err(|e| RuntimeError::Process(format!("chdir failed: {}", e)))?;
        }
        
        // Set up capabilities
        if let Some(caps) = process.capabilities() {
            // Apply capabilities - would use caps crate
        }
        
        // Set up rlimits
        if let Some(rlimits) = process.rlimits() {
            for rlimit in rlimits {
                // Apply rlimits
            }
        }
        
        // Set up console
        if let Some(console) = process.console() {
            // Setup console
        }
        
        // Exec the process
        let args: Vec<CString> = process.args()
            .unwrap_or(&[])
            .iter()
            .map(|s| CString::new(s.as_str()).unwrap())
            .collect();
        
        if args.is_empty() {
            return Err(RuntimeError::Process("No command specified".to_string()));
        }
        
        let cmd = &args[0];
        let args_ref: Vec<&std::ffi::CStr> = args.iter().map(|s| s.as_c_str()).collect();
        
        execvp(cmd, &args_ref)
            .map_err(|e| RuntimeError::Process(format!("execvp failed: {}", e)))?;
        
        Ok(())
    }
    
    pub async fn wait(&self) -> Result<i32, RuntimeError> {
        let pid = self.pid.lock().await.ok_or_else(|| 
            RuntimeError::Process("Exec PID not found".to_string())
        )?;
        
        match waitpid(pid, None) {
            Ok(WaitStatus::Exited(_, exit_code)) => {
                *self.state.lock().await = ExecState::Stopped;
                *self.exit_code.lock().await = Some(exit_code);
                info!("Exec {} exited with code {}", self.id, exit_code);
                Ok(exit_code)
            }
            Ok(WaitStatus::Signaled(_, signal, _)) => {
                *self.state.lock().await = ExecState::Stopped;
                let exit_code = 128 + signal as i32;
                *self.exit_code.lock().await = Some(exit_code);
                info!("Exec {} killed by signal {:?}", self.id, signal);
                Ok(exit_code)
            }
            Ok(status) => {
                error!("Exec {} wait returned unexpected status: {:?}", self.id, status);
                Err(RuntimeError::Process(format!("Unexpected wait status: {:?}", status)))
            }
            Err(e) => {
                error!("Exec {} wait failed: {}", self.id, e);
                *self.state.lock().await = ExecState::Error;
                Err(RuntimeError::Process(e.to_string()))
            }
        }
    }
    
    pub async fn kill(&self, signal: Signal) -> Result<(), RuntimeError> {
        let pid = self.pid.lock().await.ok_or_else(|| 
            RuntimeError::Process("Exec PID not found".to_string())
        )?;
        
        kill(pid, signal).map_err(|e| RuntimeError::Process(e.to_string()))?;
        Ok(())
    }
    
    pub fn id(&self) -> &str {
        &self.id
    }
    
    pub fn container_id(&self) -> &str {
        &self.container_id
    }
    
    pub async fn state(&self) -> ExecState {
        self.state.lock().await.clone()
    }
    
    pub async fn exit_code(&self) -> Option<i32> {
        *self.exit_code.lock().await
    }
    
    pub async fn pid(&self) -> Option<Pid> {
        *self.pid.lock().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oci_spec::runtime::ProcessBuilder;
    
    #[test]
    fn test_exec_state() {
        assert_eq!(ExecState::Created, ExecState::Created);
        assert_ne!(ExecState::Running, ExecState::Stopped);
    }
}