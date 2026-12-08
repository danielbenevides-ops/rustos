//! Main installation orchestrator

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use anyhow::{Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::{debug, info, warn, error, instrument};
use uuid::Uuid;

use crate::config::*;
use crate::error::*;
use crate::step::*;
use crate::rollback::*;
use crate::logging::*;

/// Main installer orchestrator
pub struct Installer {
    config: InstallConfig,
    root_dir: PathBuf,
    registry: StepRegistry,
    rollback_mgr: RollbackManager,
    dry_run: bool,
    progress_tx: Option<mpsc::Sender<ProgressInfo>>,
    state: InstallationState,
    start_time: Instant,
}

impl Installer {
    /// Create a new installer
    pub fn new(config: InstallConfig, root_dir: PathBuf, dry_run: bool) -> Result<Self> {
        let checkpoint_dir = root_dir.join("var/lib/void-installer/checkpoints");
        let rollback_mgr = RollbackManager::new(dry_run, checkpoint_dir);
        
        let mut installer = Self {
            config: config.clone(),
            root_dir,
            registry: create_default_registry()?,
            rollback_mgr,
            dry_run,
            progress_tx: None,
            state: InstallationState::new(config.clone()),
            start_time: Instant::now(),
        };

        // Set progress callback
        installer.setup_progress_callback();
        
        Ok(installer)
    }

    /// Set progress channel for TUI updates
    pub fn set_progress_channel(&mut self, tx: mpsc::Sender<ProgressInfo>) {
        self.progress_tx = Some(tx);
    }

    fn setup_progress_callback(&mut self) {
        let tx = self.progress_tx.clone();
        // Would set callback on step context
    }

    /// Run the complete installation
    #[instrument(skip(self))]
    pub async fn install(&mut self) -> Result<InstallResult> {
        info!("Starting installation");
        self.state.start_time = chrono::Utc::now();
        
        // Load any existing checkpoints for resume
        self.rollback_mgr.load_checkpoints()?;

        // Resolve step order
        let step_order = self.registry.resolve_order()?;
        let total_steps = step_order.len();

        // Execute each step
        for (step_num, step_id) in step_order.iter().enumerate() {
            self.state.current_step = step_id.clone();
            self.state.last_update = chrono::Utc::now();

            let step = self.registry.get_step(step_id)
                .ok_or_else(|| InstallError::Step(StepError::NotFound { step: step_id.clone() }))?;

            info!("Executing step {}/{}: {}", step_num + 1, total_steps, step.name());

            // Create checkpoint before step
            let checkpoint_idx = self.rollback_mgr.create_checkpoint(
                step_id,
                &format!("Before step: {}", step.name())
            )?;

            // Report progress
            self.report_progress(ProgressInfo {
                current_step: step.name().to_string(),
                step_number: step_num + 1,
                total_steps,
                step_progress: 0.0,
                overall_progress: step_num as f32 / total_steps as f32,
                message: format!("Starting {}", step.name()),
                details: Some(step.description().to_string()),
                eta_seconds: Some(step.estimated_duration().as_secs()),
            }).await;

            // Validate step
            let mut ctx = StepContext::new(
                self.config.clone(),
                self.root_dir.clone(),
                self.dry_run,
            );

            // Restore step data from previous steps
            self.restore_step_data(&mut ctx).await?;

            if let Err(e) = step.validate(&mut ctx).await {
                error!("Step validation failed: {}", e);
                self.state.failed_step = Some(step_id.clone());
                if step.required() {
                    self.rollback_mgr.rollback_to(checkpoint_idx).await?;
                    return Err(e.into());
                } else {
                    warn!("Optional step failed validation, skipping");
                    self.state.completed_steps.push(format!("{} (skipped)", step_id));
                    continue;
                }
            }

            // Execute step
            let result = step.execute(&mut ctx).await;
            
            match result {
                Ok(step_result) => {
                    if step_result.success {
                        info!("Step {} completed: {}", step_id, step_result.message);
                        self.state.completed_steps.push(step_id.clone());
                        
                        // Save step data
                        self.save_step_data(&ctx).await?;
                        
                        // Complete checkpoint
                        self.rollback_mgr.complete_checkpoint().await?;
                        
                        // Report progress
                        self.report_progress(ProgressInfo {
                            current_step: step.name().to_string(),
                            step_number: step_num + 1,
                            total_steps,
                            step_progress: 1.0,
                            overall_progress: (step_num + 1) as f32 / total_steps as f32,
                            message: step_result.message,
                            details: None,
                            eta_seconds: None,
                        }).await;
                    } else {
                        error!("Step {} failed: {}", step_id, step_result.message);
                        self.state.failed_step = Some(step_id.clone());
                        if step.required() {
                            self.rollback_mgr.rollback_to(checkpoint_idx).await?;
                            return Ok(InstallResult {
                                success: false,
                                config: self.config.clone(),
                                duration_seconds: self.start_time.elapsed().as_secs(),
                                packages_installed: 0,
                                errors: vec![step_result.message],
                                warnings: vec![],
                                log_path: None,
                            });
                        } else {
                            warn!("Optional step failed, continuing");
                            self.state.completed_steps.push(format!("{} (failed)", step_id));
                        }
                    }
                }
                Err(e) => {
                    error!("Step {} error: {}", step_id, e);
                    self.state.failed_step = Some(step_id.clone());
                    if step.required() {
                        self.rollback_mgr.rollback_to(checkpoint_idx).await?;
                        return Err(e.into());
                    } else {
                        warn!("Optional step error, continuing");
                        self.state.completed_steps.push(format!("{} (error)", step_id));
                    }
                }
            }
        }

        // Installation complete
        let duration = self.start_time.elapsed().as_secs();
        info!("Installation completed successfully in {}s", duration);

        Ok(InstallResult {
            success: true,
            config: self.config.clone(),
            duration_seconds: duration,
            packages_installed: 0, // Would track actual count
            errors: vec![],
            warnings: vec![],
            log_path: None,
        })
    }

    /// Resume installation from last checkpoint
    pub async fn resume(&mut self) -> Result<InstallResult> {
        info!("Resuming installation");
        
        let checkpoints = self.rollback_mgr.get_checkpoints();
        let completed: std::collections::HashSet<_> = self.state.completed_steps.iter().cloned().collect();
        
        // Find last completed checkpoint
        let last_completed = checkpoints.iter()
            .enumerate()
            .rev()
            .find(|(_, cp)| cp.completed && completed.contains(&cp.name))
            .map(|(idx, _)| idx);

        if let Some(idx) = last_completed {
            info!("Resuming from checkpoint {}", idx);
            // Would need to restore state from checkpoint
        }

        self.install().await
    }

    /// Rollback installation
    pub async fn rollback(&mut self) -> Result<()> {
        info!("Rolling back installation");
        self.rollback_mgr.rollback_all().await
    }

    /// Save installation state
    pub fn save_state(&self, path: &Path) -> Result<()> {
        self.state.save(path)
    }

    /// Load installation state
    pub fn load_state(path: &Path) -> Result<InstallationState> {
        InstallationState::load(path)
    }

    /// Report progress to TUI
    async fn report_progress(&self, progress: ProgressInfo) {
        if let Some(tx) = &self.progress_tx {
            let _ = tx.send(progress).await;
        }
    }

    /// Save step data for next steps
    async fn save_step_data(&self, ctx: &StepContext) -> Result<()> {
        // Would serialize step_data to disk
        Ok(())
    }

    /// Restore step data from previous steps
    async fn restore_step_data(&self, ctx: &mut StepContext) -> Result<()> {
        // Would deserialize step_data from disk
        Ok(())
    }

    /// Get installation configuration
    pub fn config(&self) -> &InstallConfig {
        &self.config
    }

    /// Get mutable configuration
    pub fn config_mut(&mut self) -> &mut InstallConfig {
        &mut self.config
    }
}

/// Installation builder for fluent configuration
pub struct InstallerBuilder {
    config: InstallConfig,
    root_dir: PathBuf,
    dry_run: bool,
    log_file: Option<PathBuf>,
    syslog: bool,
}

impl InstallerBuilder {
    pub fn new() -> Self {
        Self {
            config: InstallConfig::default(),
            root_dir: PathBuf::from("/mnt"),
            dry_run: false,
            log_file: None,
            syslog: false,
        }
    }

    pub fn config(mut self, config: InstallConfig) -> Self {
        self.config = config;
        self
    }

    pub fn root_dir(mut self, path: PathBuf) -> Self {
        self.root_dir = path;
        self
    }

    pub fn dry_run(mut self, dry_run: bool) -> Self {
        self.dry_run = dry_run;
        self
    }

    pub fn log_file(mut self, path: PathBuf) -> Self {
        self.log_file = Some(path);
        self
    }

    pub fn syslog(mut self, enabled: bool) -> Self {
        self.syslog = enabled;
        self
    }

    pub fn build(self) -> Result<Installer> {
        // Setup logging
        if let Some(log_file) = self.log_file {
            crate::logging::init_file_logging(&log_file, self.syslog)?;
        } else if self.syslog {
            crate::logging::init_syslog_logging()?;
        }

        Installer::new(self.config, self.root_dir, self.dry_run)
    }
}

impl Default for InstallerBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Unattended installation from config file
pub async fn unattended_install(config_path: &Path, root_dir: PathBuf, dry_run: bool) -> Result<InstallResult> {
    info!("Starting unattended installation from {}", config_path.display());
    
    let config_content = std::fs::read_to_string(config_path)?;
    let config: InstallConfig = if config_path.extension().map(|e| e == "toml").unwrap_or(false) {
        toml::from_str(&config_content)?
    } else {
        serde_json::from_str(&config_content)?
    };

    let mut installer = Installer::new(config, root_dir, dry_run)?;
    installer.install().await
}

/// Generate example configuration
pub fn generate_example_config() -> InstallConfig {
    InstallConfig {
        metadata: ConfigMetadata::default(),
        keyboard: KeyboardConfig {
            layout: "us".to_string(),
            variant: None,
            options: None,
            model: None,
        },
        network: NetworkConfig {
            method: NetworkMethod::Dhcp,
            interfaces: vec![InterfaceConfig {
                name: "eth0".to_string(),
                method: NetworkMethod::Dhcp,
                address: None,
                netmask: None,
                gateway: None,
                dns_servers: vec![],
                wireless: None,
            }],
            hostname: "voidlinux".to_string(),
            dns_servers: vec!["1.1.1.1".to_string(), "8.8.8.8".to_string()],
            dns_search: vec![],
        },
        disk: DiskConfig {
            device: "/dev/sda".to_string(),
            partition_scheme: PartitionScheme::Auto,
            partitions: vec![
                PartitionConfig {
                    name: "boot".to_string(),
                    role: PartitionRole::EfiSystem,
                    size: PartitionSize::Fixed(512 * 1024 * 1024), // 512MB
                    filesystem: Some("fat32".to_string()),
                    mountpoint: Some("/boot/efi".to_string()),
                    flags: vec![PartitionFlag::Esp, PartitionFlag::Boot],
                    encryption: false,
                    lvm: false,
                    raid: None,
                },
                PartitionConfig {
                    name: "root".to_string(),
                    role: PartitionRole::Root,
                    size: PartitionSize::Remaining,
                    filesystem: Some("ext4".to_string()),
                    mountpoint: Some("/".to_string()),
                    flags: vec![],
                    encryption: false,
                    lvm: false,
                    raid: None,
                },
            ],
            wipe: false,
            wipe_method: WipeMethod::Quick,
        },
        filesystem: FilesystemConfig {
            root_fs: FilesystemType::Ext4,
            home_fs: None,
            boot_fs: Some(FilesystemType::Fat32),
            var_log_fs: None,
            options: HashMap::new(),
            btrfs_subvolumes: None,
            zfs_config: None,
        },
        encryption: None,
        bootloader: BootloaderConfig {
            type_: BootloaderType::Grub2,
            target: BootloaderTarget::Auto,
            device: "/dev/sda".to_string(),
            efi_directory: None,
            boot_directory: None,
            kernel_params: vec!["quiet".to_string(), "loglevel=3".to_string()],
            timeout: 5,
            default_entry: None,
            theme: None,
            resolution: None,
        },
        users: UsersConfig {
            root: RootUserConfig {
                password: None,
                lock: true,
                ssh_keys: vec![],
            },
            users: vec![UserConfig {
                name: "user".to_string(),
                full_name: Some("User".to_string()),
                password: None,
                shell: "/bin/bash".to_string(),
                groups: vec!["wheel".to_string()],
                sudo: true,
                ssh_keys: vec![],
                home_dir: None,
                create_home: true,
                uid: None,
                gid: None,
            }],
            groups: vec![],
        },
        system: SystemConfig {
            hostname: "voidlinux".to_string(),
            timezone: "UTC".to_string(),
            locale: "en_US.UTF-8".to_string(),
            keymap: "us".to_string(),
            hardware_clock: HardwareClock::Utc,
            ntp: true,
            ntp_servers: vec!["pool.ntp.org".to_string()],
            services: vec![
                ServiceConfig { name: "dhcpcd".to_string(), enabled: true, start: true },
                ServiceConfig { name: "chronyd".to_string(), enabled: true, start: true },
                ServiceConfig { name: "sshd".to_string(), enabled: true, start: true },
            ],
            kernel_params: vec![],
            modules: vec![],
            initramfs_modules: vec![],
        },
        packages: PackageConfig {
            profile: PackageProfile::Base,
            packages: vec![],
            exclude: vec![],
            repositories: vec![RepositoryConfig {
                name: "void-repo".to_string(),
                url: "https://repo-default.voidlinux.org/current".to_string(),
                enabled: true,
                signed: true,
                priority: 0,
            }],
            xbps_options: vec![],
        },
        advanced: AdvancedConfig {
            dry_run: false,
            verbose: false,
            log_file: None,
            syslog: false,
            rollback_on_failure: true,
            checkpoint_interval: 1,
            parallel_downloads: 4,
            compression: CompressionType::Zstd,
            verify_signatures: true,
            custom_scripts: vec![],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_installer_builder() {
        let config = generate_example_config();
        let builder = InstallerBuilder::new()
            .config(config)
            .root_dir(PathBuf::from("/tmp/test-install"))
            .dry_run(true);
        
        let installer = builder.build().unwrap();
        assert!(installer.config().disk.device == "/dev/sda");
    }

    #[test]
    fn test_example_config() {
        let config = generate_example_config();
        assert_eq!(config.keyboard.layout, "us");
        assert_eq!(config.network.method, NetworkMethod::Dhcp);
        assert_eq!(config.packages.profile, PackageProfile::Base);
    }
}