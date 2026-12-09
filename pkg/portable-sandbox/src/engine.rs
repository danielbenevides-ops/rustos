//! Sandbox engine for applying and managing sandbox profiles.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use portable_core::{Error, Result, SandboxProfile as CoreSandboxProfile, SandboxInstance as CoreSandboxInstance};
use serde::{Deserialize, Serialize};
use crate::{SandboxProfile, LandlockSandbox, SeccompSandbox, AppArmorSandbox};

/// Sandbox configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxConfig {
    /// Enable Landlock
    pub enable_landlock: bool,
    /// Enable seccomp
    pub enable_seccomp: bool,
    /// Enable AppArmor
    pub enable_apparmor: bool,
    /// Default profile name
    pub default_profile: Option<String>,
    /// Profile directory
    pub profile_dir: PathBuf,
    /// Log sandbox events
    pub log_events: bool,
    /// Audit mode (log but don't enforce)
    pub audit_mode: bool,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            enable_landlock: true,
            enable_seccomp: true,
            enable_apparmor: false,
            default_profile: None,
            profile_dir: PathBuf::from("/etc/portable/sandbox"),
            log_events: true,
            audit_mode: false,
        }
    }
}

/// Sandbox engine
pub struct SandboxEngine {
    config: SandboxConfig,
    profiles: HashMap<String, SandboxProfile>,
    active_instances: HashMap<String, SandboxInstance>,
    landlock: LandlockSandbox,
    seccomp: SeccompSandbox,
    apparmor: AppArmorSandbox,
}

impl SandboxEngine {
    pub fn new(config: SandboxConfig) -> Self {
        Self {
            config,
            profiles: HashMap::new(),
            active_instances: HashMap::new(),
            landlock: LandlockSandbox::new(),
            seccomp: SeccompSandbox::new(),
            apparmor: AppArmorSandbox::new(),
        }
    }

    /// Load profiles from directory
    pub async fn load_profiles(&mut self) -> Result<()> {
        let mut entries = tokio::fs::read_dir(&self.config.profile_dir).await?;
        
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("toml") {
                if let Ok(profile) = SandboxProfile::from_file(&path) {
                    self.profiles.insert(profile.name.clone(), profile);
                }
            }
        }
        
        Ok(())
    }

    /// Register a profile
    pub fn register_profile(&mut self, profile: SandboxProfile) {
        self.profiles.insert(profile.name.clone(), profile);
    }

    /// Get profile by name
    pub fn get_profile(&self, name: &str) -> Option<&SandboxProfile> {
        self.profiles.get(name)
    }

    /// Apply sandbox profile to current process
    pub fn apply(&self, profile_name: &str) -> Result<SandboxInstance> {
        let profile = self.profiles.get(profile_name)
            .ok_or_else(|| Error::NotFound(format!("Profile not found: {}", profile_name)))?;

        let core_profile = profile.to_core();
        let instance = core_profile.apply()?;
        
        Ok(SandboxInstance {
            profile_name: profile_name.to_string(),
            core_instance: instance,
            landlock_handle: None,
            seccomp_handle: None,
            apparmor_handle: None,
        })
    }

    /// Apply sandbox profile to child process
    pub fn apply_to_command(&self, profile_name: &str, command: &mut Command) -> Result<()> {
        let profile = self.profiles.get(profile_name)
            .ok_or_else(|| Error::NotFound(format!("Profile not found: {}", profile_name)))?;

        // Apply Landlock rules
        if self.config.enable_landlock {
            self.landlock.apply_to_command(&profile.landlock, command)?;
        }

        // Apply seccomp filter
        if self.config.enable_seccomp {
            self.seccomp.apply_to_command(&profile.seccomp, command)?;
        }

        // Apply AppArmor profile
        if self.config.enable_apparmor {
            self.apparmor.apply_to_command(&profile, command)?;
        }

        // Set environment variables
        for (key, rule) in &profile.environment {
            match rule.action {
                crate::SandboxAction::Allow => {
                    if let Some(value) = &rule.value {
                        command.env(key, value);
                    }
                }
                crate::SandboxAction::Deny => {
                    command.env_remove(key);
                }
                crate::SandboxAction::Log => {
                    // Would log access
                }
            }
        }

        // Set resource limits
        self.apply_resource_limits(command, &profile.resources)?;

        // Set capabilities
        self.apply_capabilities(command, profile)?;

        Ok(())
    }

    /// Run command with sandbox profile
    pub async fn run(&self, profile_name: &str, program: &str, args: &[String]) -> Result<i32> {
        let mut command = Command::new(program);
        command.args(args);
        
        self.apply_to_command(profile_name, &mut command)?;
        
        let status = command.status()
            .map_err(|e| Error::Internal(format!("Failed to run command: {}", e)))?;
        
        Ok(status.code().unwrap_or(-1))
    }

    /// Run command with sandbox profile and capture output
    pub async fn run_with_output(&self, profile_name: &str, program: &str, args: &[String]) -> Result<CommandOutput> {
        let mut command = Command::new(program);
        command.args(args);
        command.stdout(std::process::Stdio::piped());
        command.stderr(std::process::Stdio::piped());
        
        self.apply_to_command(profile_name, &mut command)?;
        
        let output = command.output()
            .map_err(|e| Error::Internal(format!("Failed to run command: {}", e)))?;
        
        Ok(CommandOutput {
            status: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        })
    }

    fn apply_resource_limits(&self, command: &mut Command, limits: &portable_core::ResourceLimits) -> Result<()> {
        // On Linux, use prlimit or setrlimit
        #[cfg(target_os = "linux")]
        {
            if let Some(cpu) = limits.cpu_time {
                // Would use prlimit
            }
            if let Some(mem) = limits.memory {
                // Would use prlimit
            }
        }
        Ok(())
    }

    fn apply_capabilities(&self, command: &mut Command, profile: &SandboxProfile) -> Result<()> {
        // Set ambient capabilities
        #[cfg(target_os = "linux")]
        {
            use caps::CapSet;
            
            // Drop capabilities
            for cap_str in &profile.drop_capabilities {
                if let Ok(cap) = cap_str.parse::<caps::Capability>() {
                    // Would drop capability
                }
            }
        }
        Ok(())
    }

    /// Get active instances
    pub fn active_instances(&self) -> Vec<&SandboxInstance> {
        self.active_instances.values().collect()
    }

    /// Get instance by ID
    pub fn get_instance(&self, id: &str) -> Option<&SandboxInstance> {
        self.active_instances.get(id)
    }
}

/// Sandbox instance
#[derive(Debug, Clone)]
pub struct SandboxInstance {
    pub profile_name: String,
    pub core_instance: CoreSandboxInstance,
    pub landlock_handle: Option<LandlockHandle>,
    pub seccomp_handle: Option<SeccompHandle>,
    pub apparmor_handle: Option<AppArmorHandle>,
}

impl SandboxInstance {
    pub fn is_active(&self) -> bool {
        self.core_instance.is_active()
    }

    pub fn profile_name(&self) -> &str {
        &self.profile_name
    }
}

/// Command output
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandOutput {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Landlock handle
#[derive(Debug, Clone)]
pub struct LandlockHandle {
    pub rules_fd: i32,
}

/// Seccomp handle
#[derive(Debug, Clone)]
pub struct SeccompHandle {
    pub filter_loaded: bool,
}

/// AppArmor handle
#[derive(Debug, Clone)]
pub struct AppArmorHandle {
    pub profile_name: String,
}