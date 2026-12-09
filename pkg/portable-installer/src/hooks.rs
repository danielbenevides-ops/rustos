//! Install hooks.

use std::collections::HashMap;
use std::path::PathBuf;
use portable_core::{Error, Result};
use serde::{Deserialize, Serialize};

/// Install hook
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallHook {
    /// Hook name
    pub name: String,
    /// Stage to run at
    pub stage: HookStage,
    /// Command to execute
    pub command: String,
    /// Arguments
    pub args: Vec<String>,
    /// Working directory
    pub working_dir: Option<PathBuf>,
    /// Environment variables
    pub env: HashMap<String, String>,
    /// Timeout in seconds
    pub timeout: u64,
    /// Whether failure should abort installation
    pub abort_on_failure: bool,
    /// Run as root (requires sudo)
    pub run_as_root: bool,
    /// Only run for specific package formats
    pub formats: Vec<portable_core::PackageFormat>,
    /// Only run for specific architectures
    pub architectures: Vec<portable_core::Architecture>,
}

impl InstallHook {
    pub fn new(name: String, stage: HookStage, command: String) -> Self {
        Self {
            name,
            stage,
            command,
            args: Vec::new(),
            working_dir: None,
            env: HashMap::new(),
            timeout: 300,
            abort_on_failure: true,
            run_as_root: false,
            formats: Vec::new(),
            architectures: Vec::new(),
        }
    }

    pub fn with_args(mut self, args: Vec<String>) -> Self {
        self.args = args;
        self
    }

    pub fn with_working_dir(mut self, dir: PathBuf) -> Self {
        self.working_dir = Some(dir);
        self
    }

    pub fn with_env(mut self, key: String, value: String) -> Self {
        self.env.insert(key, value);
        self
    }

    pub fn with_timeout(mut self, timeout: u64) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn with_abort_on_failure(mut self, abort: bool) -> Self {
        self.abort_on_failure = abort;
        self
    }

    pub fn with_run_as_root(mut self, run_as_root: bool) -> Self {
        self.run_as_root = run_as_root;
        self
    }

    pub fn for_format(mut self, format: portable_core::PackageFormat) -> Self {
        self.formats.push(format);
        self
    }

    pub fn for_architecture(mut self, arch: portable_core::Architecture) -> Self {
        self.architectures.push(arch);
        self
    }

    /// Check if hook should run for given package
    pub fn should_run(&self, package: &portable_core::Package) -> bool {
        if !self.formats.is_empty() && !self.formats.contains(&package.metadata.format) {
            return false;
        }
        if !self.architectures.is_empty() && !self.architectures.contains(&package.metadata.architecture) {
            return false;
        }
        true
    }
}

/// Hook stage
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HookStage {
    PreInstall,
    PostInstall,
    PreUpgrade,
    PostUpgrade,
    PreRemove,
    PostRemove,
    PreTrans,
    PostTrans,
}

/// Hook context passed to hooks
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookContext {
    /// Package being installed/upgraded/removed
    pub package: HookPackageInfo,
    /// Operation type
    pub operation: HookOperation,
    /// Installation root
    pub install_root: PathBuf,
    /// Package installation path
    pub package_path: PathBuf,
    /// Temporary directory for hook use
    pub temp_dir: PathBuf,
    /// Hook-specific data
    pub data: std::collections::HashMap<String, serde_json::Value>,
}

/// Package info for hooks
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookPackageInfo {
    pub name: String,
    pub version: String,
    pub architecture: portable_core::Architecture,
    pub format: portable_core::PackageFormat,
    pub description: String,
}

/// Hook operation type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HookOperation {
    Install,
    Upgrade,
    Remove,
}

/// Hook runner
pub struct HookRunner {
    hooks: Vec<InstallHook>,
}

impl HookRunner {
    pub fn new(hooks: Vec<InstallHook>) -> Self {
        Self { hooks }
    }

    pub fn add_hook(&mut self, hook: InstallHook) {
        self.hooks.push(hook);
    }

    /// Run hooks for stage
    pub async fn run_stage(
        &self,
        stage: HookStage,
        context: &HookContext,
    ) -> Result<()> {
        for hook in &self.hooks {
            if hook.stage == stage && hook.should_run(&context.package.into()) {
                self.run_hook(hook, context).await?;
            }
        }
        Ok(())
    }

    async fn run_hook(&self, hook: &InstallHook, context: &HookContext) -> Result<()> {
        let mut cmd = tokio::process::Command::new(&hook.command);
        cmd.args(&hook.args);
        
        if let Some(dir) = &hook.working_dir {
            cmd.current_dir(dir);
        } else {
            cmd.current_dir(&context.package_path);
        }
        
        for (k, v) in &hook.env {
            cmd.env(k, v);
        }
        
        // Set context environment variables
        cmd.env("PORTABLE_HOOK_STAGE", format!("{:?}", hook.stage));
        cmd.env("PORTABLE_HOOK_OPERATION", format!("{:?}", context.operation));
        cmd.env("PORTABLE_PACKAGE_NAME", &context.package.name);
        cmd.env("PORTABLE_PACKAGE_VERSION", &context.package.version);
        cmd.env("PORTABLE_PACKAGE_ARCH", context.package.architecture.to_string());
        cmd.env("PORTABLE_INSTALL_ROOT", &context.install_root);
        cmd.env("PORTABLE_PACKAGE_PATH", &context.package_path);
        cmd.env("PORTABLE_TEMP_DIR", &context.temp_dir);
        
        // Add custom data as env vars
        for (k, v) in &context.data {
            cmd.env(&format!("PORTABLE_HOOK_{}", k.to_uppercase()), v.to_string());
        }
        
        let output = tokio::time::timeout(
            std::time::Duration::from_secs(hook.timeout),
            cmd.output()
        ).await
        .map_err(|_| Error::Installation(format!("Hook '{}' timed out", hook.name)))?
        .map_err(|e| Error::Installation(format!("Hook '{}' failed to execute: {}", hook.name, e)))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if hook.abort_on_failure {
                return Err(Error::Installation(format!("Hook '{}' failed: {}", hook.name, stderr)));
            } else {
                eprintln!("Warning: Hook '{}' failed (non-fatal): {}", hook.name, stderr);
            }
        }
        
        Ok(())
    }
}

impl From<HookPackageInfo> for portable_core::Package {
    fn from(info: HookPackageInfo) -> Self {
        // This is a dummy implementation for the should_run check
        unimplemented!()
    }
}

/// Standard hooks
pub mod standard_hooks {
    use super::{InstallHook, HookStage};
    use std::path::PathBuf;

    /// Hook to update desktop database
    pub fn update_desktop_database() -> InstallHook {
        InstallHook::new(
            "update-desktop-database".to_string(),
            HookStage::PostInstall,
            "update-desktop-database".to_string(),
        )
    }

    /// Hook to update MIME database
    pub fn update_mime_database() -> InstallHook {
        InstallHook::new(
            "update-mime-database".to_string(),
            HookStage::PostInstall,
            "update-mime-database".to_string(),
        )
    }

    /// Hook to update icon cache
    pub fn update_icon_cache() -> InstallHook {
        InstallHook::new(
            "update-icon-cache".to_string(),
            HookStage::PostInstall,
            "gtk-update-icon-cache".to_string(),
        ).with_args(vec!["-f".to_string(), "-t".to_string()])
    }

    /// Hook to run ldconfig
    pub fn run_ldconfig() -> InstallHook {
        InstallHook::new(
            "ldconfig".to_string(),
            HookStage::PostInstall,
            "ldconfig".to_string(),
        )
    }

    /// Hook to update font cache
    pub fn update_font_cache() -> InstallHook {
        InstallHook::new(
            "fc-cache".to_string(),
            HookStage::PostInstall,
            "fc-cache".to_string(),
        ).with_args(vec!["-f".to_string()])
    }

    /// Hook to reload systemd user units
    pub fn reload_systemd_user() -> InstallHook {
        InstallHook::new(
            "systemd-reload".to_string(),
            HookStage::PostInstall,
            "systemctl".to_string(),
        ).with_args(vec!["--user".to_string(), "daemon-reload".to_string()])
    }

    /// Hook to restart a service
    pub fn restart_service(service: String) -> InstallHook {
        InstallHook::new(
            format!("restart-{}", service),
            HookStage::PostInstall,
            "systemctl".to_string(),
        ).with_args(vec!["--user".to_string(), "restart".to_string(), service])
    }

    /// Hook to create symlinks
    pub fn create_symlinks(links: Vec<(String, String)>) -> InstallHook {
        let mut hook = InstallHook::new(
            "create-symlinks".to_string(),
            HookStage::PostInstall,
            "sh".to_string(),
        );
        
        let mut script = String::new();
        for (source, target) in links {
            script.push_str(&format!("ln -sf {} {}\n", source, target));
        }
        
        hook.with_args(vec!["-c".to_string(), script]);
        hook
    }

    /// Hook to set permissions
    pub fn set_permissions(changes: Vec<(String, String)>) -> InstallHook {
        let mut hook = InstallHook::new(
            "set-permissions".to_string(),
            HookStage::PostInstall,
            "sh".to_string(),
        );
        
        let mut script = String::new();
        for (path, mode) in changes {
            script.push_str(&format!("chmod {} {}\n", mode, path));
        }
        
        hook.with_args(vec!["-c".to_string(), script]);
        hook
    }

    /// Hook to run custom script
    pub fn run_script(name: String, script: String) -> InstallHook {
        InstallHook::new(
            name,
            HookStage::PostInstall,
            "sh".to_string(),
        ).with_args(vec!["-c".to_string(), script])
    }
}