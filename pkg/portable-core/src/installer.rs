//! Package installer with hooks and progress reporting.

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use crate::{Error, Result, Package, PackageMetadata, Manifest, ManifestEntry, SandboxProfile, DesktopIntegration};
use crate::manifest::FileMode;

/// Install configuration
#[derive(Clone, Serialize, Deserialize)]
pub struct InstallConfig {
    /// Target installation root
    pub root: PathBuf,
    /// Package destination (relative to root)
    pub dest: PathBuf,
    /// Whether to create sandbox profile
    pub sandbox: bool,
    /// Sandbox profile to use
    pub sandbox_profile: Option<String>,
    /// Whether to integrate with desktop
    pub desktop_integration: bool,
    /// Whether to verify signatures
    pub verify_signatures: bool,
    /// Whether to check dependencies
    pub check_dependencies: bool,
    /// Whether to backup modified files
    pub backup: bool,
    /// Custom install hooks
    pub hooks: Vec<InstallHook>,
    /// Progress reporter
    #[serde(skip)]
    pub progress: Option<Arc<dyn ProgressReporter>>,
    /// Force overwrite
    pub force: bool,
    /// Dry run
    pub dry_run: bool,
}

impl InstallConfig {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            dest: PathBuf::from("opt"),
            sandbox: true,
            sandbox_profile: None,
            desktop_integration: true,
            verify_signatures: true,
            check_dependencies: true,
            backup: true,
            hooks: Vec::new(),
            progress: None,
            force: false,
            dry_run: false,
        }
    }

    pub fn with_dest(mut self, dest: PathBuf) -> Self {
        self.dest = dest;
        self
    }

    pub fn with_sandbox(mut self, enabled: bool) -> Self {
        self.sandbox = enabled;
        self
    }

    pub fn with_desktop_integration(mut self, enabled: bool) -> Self {
        self.desktop_integration = enabled;
        self
    }

    pub fn with_progress(mut self, progress: Arc<dyn ProgressReporter>) -> Self {
        self.progress = Some(progress);
        self
    }

    pub fn add_hook(&mut self, hook: InstallHook) {
        self.hooks.push(hook);
    }
}

/// Install progress
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallProgress {
    /// Current stage
    pub stage: InstallStage,
    /// Total bytes
    pub total_bytes: u64,
    /// Bytes processed
    pub processed_bytes: u64,
    /// Current file
    pub current_file: Option<String>,
    /// Files total
    pub files_total: usize,
    /// Files processed
    pub files_processed: usize,
    /// Start time
    pub start_time: DateTime<Utc>,
    /// Stage start time
    pub stage_start_time: DateTime<Utc>,
}

/// Install stage
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallStage {
    Initializing,
    Verifying,
    Extracting,
    InstallingFiles,
    RunningPreInstallHooks,
    RunningPostInstallHooks,
    ConfiguringSandbox,
    ConfiguringDesktop,
    UpdatingDatabases,
    Finalizing,
    Complete,
    Failed,
}

impl fmt::Display for InstallStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InstallStage::Initializing => write!(f, "Initializing"),
            InstallStage::Verifying => write!(f, "Verifying"),
            InstallStage::Extracting => write!(f, "Extracting"),
            InstallStage::InstallingFiles => write!(f, "InstallingFiles"),
            InstallStage::RunningPreInstallHooks => write!(f, "PreInstallHooks"),
            InstallStage::RunningPostInstallHooks => write!(f, "PostInstallHooks"),
            InstallStage::ConfiguringSandbox => write!(f, "ConfiguringSandbox"),
            InstallStage::ConfiguringDesktop => write!(f, "ConfiguringDesktop"),
            InstallStage::UpdatingDatabases => write!(f, "UpdatingDatabases"),
            InstallStage::Finalizing => write!(f, "Finalizing"),
            InstallStage::Complete => write!(f, "Complete"),
            InstallStage::Failed => write!(f, "Failed"),
        }
    }
}

/// Progress reporter trait
pub trait ProgressReporter: Send + Sync {
    fn report(&self, progress: &InstallProgress);
    fn set_stage(&self, stage: InstallStage);
    fn increment_files(&self);
    fn increment_bytes(&self, bytes: u64);
    fn set_current_file(&self, file: String);
    fn finish(&self, success: bool, message: Option<String>);
}

/// Simple console progress reporter
pub struct ConsoleProgressReporter {
    use_colors: bool,
}

impl ConsoleProgressReporter {
    pub fn new(use_colors: bool) -> Self {
        Self { use_colors }
    }
}

impl ProgressReporter for ConsoleProgressReporter {
    fn report(&self, progress: &InstallProgress) {
        let percent = if progress.total_bytes > 0 {
            (progress.processed_bytes as f64 / progress.total_bytes as f64 * 100.0) as u32
        } else {
            0
        };
        
        let bar_width: usize = 40;
        let filled = (bar_width * percent as usize / 100);
        let bar = "█".repeat(filled) + &"░".repeat(bar_width - filled);
        
        let file_info = progress.current_file.as_deref().unwrap_or("");
        
        if self.use_colors {
            println!("\r\x1b[2K[{}] {}% {} ({}/{}) {}", 
                bar, percent, progress.stage, 
                progress.files_processed, progress.files_total, file_info);
        } else {
            println!("\r[{}] {}% {} ({}/{}) {}", 
                bar, percent, progress.stage, 
                progress.files_processed, progress.files_total, file_info);
        }
    }

    fn set_stage(&self, stage: InstallStage) {
        println!("Stage: {}", stage);
    }

    fn increment_files(&self) {}

    fn increment_bytes(&self, _bytes: u64) {}

    fn set_current_file(&self, file: String) {
        println!("  Installing: {}", file);
    }

    fn finish(&self, success: bool, message: Option<String>) {
        if success {
            println!("\n✓ Installation complete");
        } else {
            println!("\n✗ Installation failed: {}", message.unwrap_or_default());
        }
    }
}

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

/// Installer
pub struct Installer {
    config: InstallConfig,
}

impl Installer {
    pub fn new(config: InstallConfig) -> Self {
        Self { config }
    }

    /// Install a package
    pub async fn install(&self, package: &Package) -> Result<InstallResult> {
        let mut progress = InstallProgress {
            stage: InstallStage::Initializing,
            total_bytes: package.size(),
            processed_bytes: 0,
            current_file: None,
            files_total: package.manifest.len(),
            files_processed: 0,
            start_time: Utc::now(),
            stage_start_time: Utc::now(),
        };

        let reporter = self.config.progress.clone().unwrap_or_else(|| Arc::new(ConsoleProgressReporter::new(true)));

        // Stage: Verifying
        progress.stage = InstallStage::Verifying;
        reporter.set_stage(InstallStage::Verifying);
        self.verify_package(package)?;

        // Stage: Running pre-install hooks
        progress.stage = InstallStage::RunningPreInstallHooks;
        reporter.set_stage(InstallStage::RunningPreInstallHooks);
        self.run_hooks(HookStage::PreInstall, package).await?;

        // Stage: Extracting/Installing files
        progress.stage = InstallStage::InstallingFiles;
        reporter.set_stage(InstallStage::InstallingFiles);
        self.install_files(package, &mut progress, &reporter).await?;

        // Stage: Configuring sandbox
        if self.config.sandbox {
            progress.stage = InstallStage::ConfiguringSandbox;
            reporter.set_stage(InstallStage::ConfiguringSandbox);
            self.configure_sandbox(package).await?;
        }

        // Stage: Configuring desktop integration
        if self.config.desktop_integration {
            progress.stage = InstallStage::ConfiguringDesktop;
            reporter.set_stage(InstallStage::ConfiguringDesktop);
            self.configure_desktop(package).await?;
        }

        // Stage: Updating databases
        progress.stage = InstallStage::UpdatingDatabases;
        reporter.set_stage(InstallStage::UpdatingDatabases);
        self.update_databases(package).await?;

        // Stage: Running post-install hooks
        progress.stage = InstallStage::RunningPostInstallHooks;
        reporter.set_stage(InstallStage::RunningPostInstallHooks);
        self.run_hooks(HookStage::PostInstall, package).await?;

        // Stage: Finalizing
        progress.stage = InstallStage::Finalizing;
        reporter.set_stage(InstallStage::Finalizing);
        self.finalize_install(package).await?;

        progress.stage = InstallStage::Complete;
        reporter.finish(true, Some("Installation successful".into()));

        Ok(InstallResult {
            package_name: package.metadata.name.clone(),
            version: package.metadata.version.to_string(),
            install_path: self.config.root.join(&self.config.dest).join(&package.metadata.name),
            success: true,
            message: "Installation successful".into(),
        })
    }

    /// Uninstall a package
    pub async fn uninstall(&self, package_name: &str) -> Result<UninstallResult> {
        // Run pre-remove hooks
        // Remove files
        // Remove sandbox profile
        // Remove desktop integration
        // Run post-remove hooks
        Ok(UninstallResult {
            package_name: package_name.to_string(),
            success: true,
            message: "Uninstallation successful".into(),
        })
    }

    /// Upgrade a package
    pub async fn upgrade(&self, old_package: &Package, new_package: &Package) -> Result<InstallResult> {
        // Run pre-upgrade hooks
        // Backup current installation
        // Install new version
        // Run post-upgrade hooks
        // Cleanup backup on success
        self.install(new_package).await
    }

    fn verify_package(&self, package: &Package) -> Result<()> {
        package.verify()?;
        
        if self.config.verify_signatures {
            package.metadata.verify_signatures(&crate::VerificationPolicy::default())?;
        }
        
        Ok(())
    }

    async fn install_files(&self, package: &Package, progress: &mut InstallProgress, reporter: &Arc<dyn ProgressReporter>) -> Result<()> {
        let install_root = self.config.root.join(&self.config.dest).join(&package.metadata.name);
        
        // Create directory structure
        for entry in package.manifest.all_entries() {
            if matches!(entry, ManifestEntry::Directory(_)) {
                let dir_path = install_root.join(entry.path());
                if !self.config.dry_run {
                    std::fs::create_dir_all(&dir_path)?;
                    // Set permissions
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let mut perms = std::fs::metadata(&dir_path)?.permissions();
                        perms.set_mode(entry.mode().bits() & 0o777);
                        std::fs::set_permissions(&dir_path, perms)?;
                    }
                }
            }
        }

        // Extract and install files
        // This is simplified - real implementation would extract from package data
        for entry in &package.manifest.files {
            progress.current_file = Some(entry.path.to_string_lossy().to_string());
            reporter.set_current_file(entry.path.to_string_lossy().to_string());
            
            let file_path = install_root.join(&entry.path);
            
            if !self.config.dry_run {
                // Write file (from package data)
                // Set permissions
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut perms = std::fs::metadata(&file_path)?.permissions();
                    perms.set_mode(entry.mode.bits() & 0o777);
                    std::fs::set_permissions(&file_path, perms)?;
                }
                
                // Set owner
                // #[cfg(unix)] std::os::unix::fs::chown(&file_path, Some(entry.uid), Some(entry.gid))?;
            }
            
            progress.files_processed += 1;
            progress.processed_bytes += entry.size;
            reporter.increment_files();
            reporter.increment_bytes(entry.size);
            reporter.report(progress);
        }

        // Create symlinks
        for entry in &package.manifest.symlinks {
            let link_path = install_root.join(&entry.path);
            if !self.config.dry_run {
                if link_path.exists() { std::fs::remove_file(&link_path)?; }
                #[cfg(unix)]
                {
                    std::os::unix::fs::symlink(&entry.target, &link_path)?;
                }
                #[cfg(not(unix))]
                {
                    // On Windows, copy the target file instead of creating a symlink
                    std::fs::copy(&entry.target, &link_path)?;
                }
            }
        }

        Ok(())
    }

    async fn configure_sandbox(&self, package: &Package) -> Result<()> {
        // Generate sandbox profile based on package metadata
        let profile = SandboxProfile::standard(format!("{}-sandbox", package.metadata.name));
        
        // Save profile
        let sandbox_dir = self.config.root.join("etc/portable/sandbox");
        std::fs::create_dir_all(&sandbox_dir)?;
        let profile_path = sandbox_dir.join(format!("{}.toml", package.metadata.name));
        
        // Would serialize profile to TOML
        // std::fs::write(profile_path, toml::to_string(&profile)?)?;
        
        Ok(())
    }

    async fn configure_desktop(&self, package: &Package) -> Result<()> {
        // Check if package has desktop integration
        if let Some(desktop) = package.metadata.custom.get("desktop") {
            if let Ok(integration) = serde_json::from_value::<DesktopIntegration>(desktop.clone()) {
                integration.install(false)?; // User-level install
            }
        }
        Ok(())
    }

    async fn update_databases(&self, _package: &Package) -> Result<()> {
        // Update package database
        // Update file database
        Ok(())
    }

    async fn run_hooks(&self, stage: HookStage, package: &Package) -> Result<()> {
        for hook in &self.config.hooks {
            if hook.stage == stage {
                self.run_hook(hook, package).await?;
            }
        }
        Ok(())
    }

    async fn run_hook(&self, hook: &InstallHook, _package: &Package) -> Result<()> {
        let mut cmd = tokio::process::Command::new(&hook.command);
        cmd.args(&hook.args);
        
        if let Some(dir) = &hook.working_dir {
            cmd.current_dir(dir);
        }
        
        for (k, v) in &hook.env {
            cmd.env(k, v);
        }
        
        // Set package-specific env vars
        cmd.env("PORTABLE_PACKAGE_NAME", "package_name"); // Would use actual name
        cmd.env("PORTABLE_PACKAGE_VERSION", "version");
        cmd.env("PORTABLE_INSTALL_ROOT", &self.config.root);
        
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

    async fn finalize_install(&self, _package: &Package) -> Result<()> {
        // Final steps: update caches, trigger reloads, etc.
        Ok(())
    }
}

/// Install result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallResult {
    pub package_name: String,
    pub version: String,
    pub install_path: PathBuf,
    pub success: bool,
    pub message: String,
}

/// Uninstall result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UninstallResult {
    pub package_name: String,
    pub success: bool,
    pub message: String,
}