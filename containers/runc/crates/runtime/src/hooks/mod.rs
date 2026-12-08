//! OCI Runtime Hooks implementation

use oci_spec::runtime::{Hook, LinuxHook, Process};
use std::path::Path;
use std::process::Command;
use std::collections::HashMap;
use tracing::{debug, info, warn, error};
use crate::RuntimeError;
use crate::container::Container;

/// Run an OCI hook
pub async fn run_hook(
    container: &Container,
    hook: &Hook,
    spec: &oci_spec::runtime::Spec,
) -> Result<(), RuntimeError> {
    let hook_path = Path::new(&hook.path());
    
    if !hook_path.exists() {
        return Err(RuntimeError::Hook(format!("Hook not found: {}", hook_path.display())));
    }
    
    // Build environment for hook
    let mut env = HashMap::new();
    
    // Standard OCI hook environment variables
    env.insert("OCI_HOOK_VERSION".to_string(), "1.0.0".to_string());
    env.insert("OCI_CONTAINER_ID".to_string(), container.id().to_string());
    env.insert("OCI_CONTAINER_BUNDLE".to_string(), container.bundle().to_string_lossy().to_string());
    env.insert("OCI_CONTAINER_STATE".to_string(), format!("{:?}", container.state().await));
    
    // Add custom env from hook config
    if let Some(hook_env) = hook.env() {
        for var in hook_env {
            if let Some(eq) = var.find('=') {
                let (key, value) = var.split_at(eq);
                env.insert(key.to_string(), value[1..].to_string());
            }
        }
    }
    
    // Set timeout
    let timeout = hook.timeout().unwrap_or(30) as u64;
    
    debug!("Running hook: {} with timeout {}s", hook_path.display(), timeout);
    
    // Execute hook with timeout
    let output = tokio::time::timeout(
        std::time::Duration::from_secs(timeout),
        tokio::task::spawn_blocking(move || {
            let mut cmd = Command::new(hook_path);
            
            if let Some(args) = hook.args() {
                cmd.args(args);
            }
            
            cmd.envs(&env)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .output()
        })
    ).await;
    
    match output {
        Ok(Ok(result)) => {
            if !result.status.success() {
                let stderr = String::from_utf8_lossy(&result.stderr);
                error!("Hook {} failed with exit code {:?}: {}", 
                    hook_path.display(), result.status.code(), stderr);
                return Err(RuntimeError::Hook(format!(
                    "Hook failed with exit code {:?}: {}", 
                    result.status.code(), stderr
                )));
            }
            
            let stdout = String::from_utf8_lossy(&result.stdout);
            debug!("Hook {} succeeded: {}", hook_path.display(), stdout);
            Ok(())
        }
        Ok(Err(e)) => {
            error!("Hook {} execution error: {}", hook_path.display(), e);
            Err(RuntimeError::Hook(format!("Hook execution error: {}", e)))
        }
        Err(_) => {
            error!("Hook {} timed out after {}s", hook_path.display(), timeout);
            Err(RuntimeError::Hook(format!("Hook timed out after {}s", timeout)))
        }
    }
}

/// Hook manager for running multiple hooks
pub struct HookManager {
    hooks: Vec<Hook>,
}

impl HookManager {
    pub fn new(hooks: Vec<Hook>) -> Self {
        Self { hooks }
    }
    
    pub async fn run_all(
        &self,
        container: &Container,
        spec: &oci_spec::runtime::Spec,
        stage: HookStage,
    ) -> Result<(), RuntimeError> {
        let hooks = match stage {
            HookStage::Prestart => self.hooks.iter().filter(|h| h.stage() == Some("prestart")).collect(),
            HookStage::Poststart => self.hooks.iter().filter(|h| h.stage() == Some("poststart")).collect(),
            HookStage::Poststop => self.hooks.iter().filter(|h| h.stage() == Some("poststop")).collect(),
        };
        
        for hook in hooks {
            run_hook(container, hook, spec).await?;
        }
        
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub enum HookStage {
    Prestart,
    Poststart,
    Poststop,
}

/// Network hook helper for CNI integration
pub mod network {
    use super::*;
    use std::process::Command;
    
    /// Run CNI plugin for container network setup
    pub fn run_cni_plugin(
        container_id: &str,
        network_name: &str,
        netns_path: &Path,
        args: &[String],
    ) -> Result<String, RuntimeError> {
        let mut env = HashMap::new();
        env.insert("CNI_COMMAND".to_string(), "ADD".to_string());
        env.insert("CNI_CONTAINERID".to_string(), container_id.to_string());
        env.insert("CNI_NETNS".to_string(), netns_path.to_string_lossy().to_string());
        env.insert("CNI_IFNAME".to_string(), "eth0".to_string());
        env.insert("CNI_PATH".to_string(), "/opt/cni/bin".to_string());
        
        for arg in args {
            if let Some(eq) = arg.find('=') {
                let (key, value) = arg.split_at(eq);
                env.insert(format!("CNI_ARGS_{}", key.to_uppercase()), value[1..].to_string());
            }
        }
        
        // Find CNI plugin
        let plugin_path = format!("/opt/cni/bin/{}", network_name);
        let output = Command::new(&plugin_path)
            .envs(&env)
            .output()
            .map_err(|e| RuntimeError::Hook(format!("Failed to run CNI plugin: {}", e)))?;
        
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(RuntimeError::Hook(format!("CNI plugin failed: {}", stderr)));
        }
        
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(stdout.to_string())
    }
    
    /// Teardown CNI network
    pub fn teardown_cni_plugin(
        container_id: &str,
        network_name: &str,
        netns_path: &Path,
        prev_result: &str,
    ) -> Result<(), RuntimeError> {
        let mut env = HashMap::new();
        env.insert("CNI_COMMAND".to_string(), "DEL".to_string());
        env.insert("CNI_CONTAINERID".to_string(), container_id.to_string());
        env.insert("CNI_NETNS".to_string(), netns_path.to_string_lossy().to_string());
        env.insert("CNI_IFNAME".to_string(), "eth0".to_string());
        env.insert("CNI_PATH".to_string(), "/opt/cni/bin".to_string());
        
        let plugin_path = format!("/opt/cni/bin/{}", network_name);
        let output = Command::new(&plugin_path)
            .envs(&env)
            .stdin(std::process::Stdio::from(std::io::Cursor::new(prev_result)))
            .output()
            .map_err(|e| RuntimeError::Hook(format!("Failed to run CNI plugin: {}", e)))?;
        
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            warn!("CNI teardown failed: {}", stderr);
        }
        
        Ok(())
    }
}

/// Built-in hooks for common operations
pub mod builtin {
    use super::*;
    
    /// Create a prestart hook for setting up mounts
    pub fn mount_hook(mounts: &[oci_spec::runtime::Mount]) -> Hook {
        // This would be implemented as a binary or inline
        Hook::new("/usr/libexec/rustos-runc/hooks/mount")
            .with_args(vec!["setup".to_string()])
            .with_env(mounts.iter().map(|m| format!("MOUNT_{}={}", m.destination(), m.source().unwrap_or(""))).collect())
    }
    
    /// Create a poststart hook for network setup
    pub fn network_hook(network: &str) -> Hook {
        Hook::new("/usr/libexec/rustos-runc/hooks/network")
            .with_args(vec!["setup".to_string(), network.to_string()])
    }
    
    /// Create a poststop hook for cleanup
    pub fn cleanup_hook() -> Hook {
        Hook::new("/usr/libexec/rustos-runc/hooks/cleanup")
            .with_args(vec!["cleanup".to_string()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oci_spec::runtime::HookBuilder;
    
    #[test]
    fn test_hook_builder() {
        let hook = HookBuilder::default()
            .path("/test/hook")
            .args(vec!["arg1".to_string(), "arg2".to_string()])
            .env(vec!["KEY=value".to_string()])
            .timeout(Some(30))
            .build()
            .unwrap();
        
        assert_eq!(hook.path(), "/test/hook");
        assert_eq!(hook.args().unwrap().len(), 2);
    }
}