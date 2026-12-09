//! Landlock LSM integration for filesystem sandboxing.

use std::path::Path;
use std::process::Command;
use portable_core::{Error, Result, LandlockProfile, LandlockRule, LandlockAccess, LandlockRuleType, LandlockAction};

/// Landlock sandbox
pub struct LandlockSandbox;

impl LandlockSandbox {
    pub fn new() -> Self {
        Self
    }

    /// Check if Landlock is available
    pub fn is_available() -> bool {
        #[cfg(target_os = "linux")]
        {
            // Check kernel version >= 5.13
            if let Ok(output) = Command::new("uname").args(["-r"]).output() {
                if let Ok(version) = String::from_utf8(output.stdout) {
                    let parts: Vec<&str> = version.trim().split('.').collect();
                    if parts.len() >= 2 {
                        let major: u32 = parts[0].parse().unwrap_or(0);
                        let minor: u32 = parts[1].parse().unwrap_or(0);
                        return major > 5 || (major == 5 && minor >= 13);
                    }
                }
            }
        }
        false
    }

    /// Apply Landlock profile to current process
    pub fn apply_profile(&self, profile: &LandlockProfile) -> Result<LandlockHandle> {
        #[cfg(target_os = "linux")]
        {
            use landlock::{Ruleset, RulesetAttr, AccessFs, PathBeneath};

            // Determine default access
            let default_access = Self::landlock_action_to_access(profile.default_fs_action);
            
            let mut ruleset = Ruleset::default()
                .handle_access(default_access)
                .create()
                .map_err(|e| Error::Internal(format!("Failed to create Landlock ruleset: {}", e)))?;

            // Add path rules
            for rule in &profile.rules {
                let path = std::fs::canonicalize(&rule.path)
                    .map_err(|e| Error::Internal(format!("Failed to canonicalize path: {}", e)))?;

                let access = Self::landlock_access_to_access(rule.access);
                ruleset.add_rule(PathBeneath::new(&path, access))
                    .map_err(|e| Error::Internal(format!("Failed to add Landlock rule: {}", e)))?;
            }

            // Apply ruleset
            let ruleset_created = ruleset
                .create()
                .map_err(|e| Error::Internal(format!("Failed to apply Landlock ruleset: {}", e)))?;

            Ok(LandlockHandle {
                rules_fd: ruleset_created.ruleset_fd().as_raw_fd(),
            })
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(LandlockHandle { rules_fd: -1 })
        }
    }

    /// Apply Landlock profile to command
    pub fn apply_to_command(&self, profile: &LandlockProfile, command: &mut Command) -> Result<()> {
        // Landlock is applied to the current process and inherited by children
        // We can't directly apply to a Command, but we can set up the environment
        // The actual application happens when the process starts
        
        // For now, we'll set an environment variable to indicate the profile
        // A wrapper or the application itself would apply the profile
        command.env("LANDLOCK_PROFILE", serde_json::to_string(profile).unwrap_or_default());
        
        Ok(())
    }

    /// Apply profile to current process (for use in application startup)
    pub fn apply_current(&self, profile: &LandlockProfile) -> Result<LandlockHandle> {
        self.apply_profile(profile)
    }

    fn landlock_action_to_access(action: LandlockAction) -> landlock::AccessFs {
        match action {
            LandlockAction::Deny => landlock::AccessFs::empty(),
            LandlockAction::AllowRead => landlock::AccessFs::READ,
            LandlockAction::AllowReadWrite => landlock::AccessFs::READ | landlock::AccessFs::WRITE,
            LandlockAction::AllowAll => landlock::AccessFs::all(),
        }
    }

    fn landlock_access_to_access(access: LandlockAccess) -> landlock::AccessFs {
        match access {
            LandlockAccess::Read => landlock::AccessFs::READ,
            LandlockAccess::Write => landlock::AccessFs::WRITE,
            LandlockAccess::ReadWrite => landlock::AccessFs::READ | landlock::AccessFs::WRITE,
            LandlockAccess::Execute => landlock::AccessFs::EXECUTE,
            LandlockAccess::All => landlock::AccessFs::all(),
        }
    }
}

/// Landlock handle
#[derive(Debug, Clone)]
pub struct LandlockHandle {
    pub rules_fd: i32,
}

impl LandlockHandle {
    /// Get the ruleset file descriptor
    pub fn rules_fd(&self) -> i32 {
        self.rules_fd
    }
}

/// Landlock rule builder for easier profile creation
pub struct LandlockRuleBuilder {
    rules: Vec<LandlockRule>,
    default_fs_action: LandlockAction,
    default_net_action: LandlockAction,
}

impl LandlockRuleBuilder {
    pub fn new() -> Self {
        Self {
            rules: Vec::new(),
            default_fs_action: LandlockAction::Deny,
            default_net_action: LandlockAction::Deny,
        }
    }

    pub fn allow_read(mut self, path: impl Into<PathBuf>) -> Self {
        self.rules.push(LandlockRule {
            rule_type: LandlockRuleType::Path,
            path: path.into(),
            access: LandlockAccess::Read,
        });
        self
    }

    pub fn allow_write(mut self, path: impl Into<PathBuf>) -> Self {
        self.rules.push(LandlockRule {
            rule_type: LandlockRuleType::Path,
            path: path.into(),
            access: LandlockAccess::Write,
        });
        self
    }

    pub fn allow_read_write(mut self, path: impl Into<PathBuf>) -> Self {
        self.rules.push(LandlockRule {
            rule_type: LandlockRuleType::Path,
            path: path.into(),
            access: LandlockAccess::ReadWrite,
        });
        self
    }

    pub fn allow_execute(mut self, path: impl Into<PathBuf>) -> Self {
        self.rules.push(LandlockRule {
            rule_type: LandlockRuleType::Path,
            path: path.into(),
            access: LandlockAccess::Execute,
        });
        self
    }

    pub fn allow_all(mut self, path: impl Into<PathBuf>) -> Self {
        self.rules.push(LandlockRule {
            rule_type: LandlockRuleType::Path,
            path: path.into(),
            access: LandlockAccess::All,
        });
        self
    }

    pub fn default_fs_action(mut self, action: LandlockAction) -> Self {
        self.default_fs_action = action;
        self
    }

    pub fn default_net_action(mut self, action: LandlockAction) -> Self {
        self.default_net_action = action;
        self
    }

    pub fn build(self) -> LandlockProfile {
        LandlockProfile {
            rules: self.rules,
            default_fs_action: self.default_fs_action,
            default_net_action: self.default_net_action,
        }
    }
}

impl Default for LandlockRuleBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Predefined Landlock profiles
pub mod presets {
    use super::{LandlockProfile, LandlockRuleBuilder, LandlockAction, LandlockAccess};
    use std::path::PathBuf;

    /// Minimal profile - only allow reading system directories
    pub fn minimal() -> LandlockProfile {
        LandlockRuleBuilder::new()
            .default_fs_action(LandlockAction::Deny)
            .allow_read("/usr")
            .allow_read("/lib")
            .allow_read("/lib64")
            .allow_read("/etc")
            .build()
    }

    /// Standard profile - allow reading system dirs and writing to temp
    pub fn standard() -> LandlockProfile {
        LandlockRuleBuilder::new()
            .default_fs_action(LandlockAction::AllowRead)
            .allow_read("/usr")
            .allow_read("/lib")
            .allow_read("/lib64")
            .allow_read("/etc")
            .allow_read_write("/tmp")
            .allow_read_write("/var/tmp")
            .allow_read_write(std::env::var("HOME").unwrap_or_default())
            .allow_read_write(std::env::var("XDG_RUNTIME_DIR").unwrap_or_default())
            .build()
    }

    /// Permissive profile - allow all access
    pub fn permissive() -> LandlockProfile {
        LandlockRuleBuilder::new()
            .default_fs_action(LandlockAction::AllowAll)
            .allow_all("/")
            .build()
    }

    /// Browser profile - network access, restricted filesystem
    pub fn browser() -> LandlockProfile {
        LandlockRuleBuilder::new()
            .default_fs_action(LandlockAction::AllowRead)
            .allow_read("/usr")
            .allow_read("/lib")
            .allow_read("/lib64")
            .allow_read("/etc")
            .allow_read_write("/tmp")
            .allow_read_write("/var/tmp")
            .allow_read_write(std::env::var("HOME").unwrap_or_default())
            .allow_read_write(std::env::var("XDG_RUNTIME_DIR").unwrap_or_default())
            .allow_read_write(std::env::var("HOME").unwrap_or_default() + "/.cache")
            .allow_read_write(std::env::var("HOME").unwrap_or_default() + "/.config")
            .build()
    }

    /// Development profile - read/write home, network
    pub fn development() -> LandlockProfile {
        let home = std::env::var("HOME").unwrap_or_default();
        LandlockRuleBuilder::new()
            .default_fs_action(LandlockAction::AllowRead)
            .allow_read("/usr")
            .allow_read("/lib")
            .allow_read("/lib64")
            .allow_read("/etc")
            .allow_read_write("/tmp")
            .allow_read_write("/var/tmp")
            .allow_read_write(&home)
            .allow_read_write(&format!("{}/.cargo", home))
            .allow_read_write(&format!("{}/.local", home))
            .build()
    }
}