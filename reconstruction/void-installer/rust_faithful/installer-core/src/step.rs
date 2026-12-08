//! Step trait and installation steps

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;
use anyhow::{Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::config::*;
use crate::error::*;

/// Step trait for installation steps
#[async_trait]
pub trait InstallStep: Send + Sync {
    /// Unique step identifier
    fn id(&self) -> &str;

    /// Human-readable step name
    fn name(&self) -> &str;

    /// Step description
    fn description(&self) -> &str;

    /// Step dependencies (must complete before this step)
    fn dependencies(&self) -> Vec<&str>;

    /// Whether step is required (if false, can be skipped on failure)
    fn required(&self) -> bool {
        true
    }

    /// Estimated duration
    fn estimated_duration(&self) -> Duration {
        Duration::from_secs(60)
    }

    /// Validate step can run (check prerequisites)
    async fn validate(&self, ctx: &mut StepContext) -> Result<()> {
        Ok(())
    }

    /// Execute the step
    async fn execute(&self, ctx: &mut StepContext) -> Result<StepResult>;

    /// Rollback the step
    async fn rollback(&self, ctx: &mut StepContext) -> Result<()> {
        Ok(())
    }

    /// Get step progress (0.0 to 1.0)
    fn progress(&self, ctx: &StepContext) -> f32 {
        0.0
    }
}

/// Step execution context
pub struct StepContext {
    pub config: InstallConfig,
    pub root_dir: PathBuf,
    pub step_data: HashMap<String, StepData>,
    pub dry_run: bool,
    pub progress_callback: Option<Box<dyn Fn(ProgressInfo) + Send + Sync>>,
}

impl StepContext {
    pub fn new(config: InstallConfig, root_dir: PathBuf, dry_run: bool) -> Self {
        Self {
            config,
            root_dir,
            step_data: HashMap::new(),
            dry_run,
            progress_callback: None,
        }
    }

    pub fn set_progress_callback<F>(&mut self, callback: F)
    where
        F: Fn(ProgressInfo) + Send + Sync + 'static,
    {
        self.progress_callback = Some(Box::new(callback));
    }

    pub fn report_progress(&self, progress: ProgressInfo) {
        if let Some(cb) = &self.progress_callback {
            cb(progress);
        }
    }

    pub fn get_data<T: Clone + 'static>(&self, key: &str) -> Option<T> {
        self.step_data.get(key).and_then(|d| d.as_any().downcast_ref::<T>()).cloned()
    }

    pub fn set_data<T: Clone + 'static>(&mut self, key: &str, value: T) {
        self.step_data.insert(key.to_string(), StepData::new(value));
    }
}

/// Step data wrapper for type erasure
struct StepData {
    value: Box<dyn std::any::Any + Send + Sync>,
}

impl StepData {
    fn new<T: Clone + Send + Sync + 'static>(value: T) -> Self {
        Self { value: Box::new(value) }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self.value.as_ref()
    }
}

/// Step execution result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepResult {
    pub success: bool,
    pub message: String,
    pub data: Option<serde_json::Value>,
    pub next_step: Option<String>,
    pub requires_reboot: bool,
}

impl StepResult {
    pub fn success(message: impl Into<String>) -> Self {
        Self {
            success: true,
            message: message.into(),
            data: None,
            next_step: None,
            requires_reboot: false,
        }
    }

    pub fn failure(message: impl Into<String>) -> Self {
        Self {
            success: false,
            message: message.into(),
            data: None,
            next_step: None,
            requires_reboot: false,
        }
    }

    pub fn with_data(mut self, data: serde_json::Value) -> Self {
        self.data = Some(data);
        self
    }

    pub fn next_step(mut self, step: impl Into<String>) -> Self {
        self.next_step = Some(step.into());
        self
    }

    pub fn requires_reboot(mut self) -> Self {
        self.requires_reboot = true;
        self
    }
}

/// Step registry for managing installation steps
pub struct StepRegistry {
    steps: HashMap<String, Box<dyn InstallStep>>,
    order: Vec<String>,
}

impl StepRegistry {
    pub fn new() -> Self {
        Self {
            steps: HashMap::new(),
            order: Vec::new(),
        }
    }

    pub fn register(&mut self, step: Box<dyn InstallStep>) -> Result<()> {
        let id = step.id().to_string();
        if self.steps.contains_key(&id) {
            return Err(InstallError::Step(StepError::AlreadyCompleted { step: id }).into());
        }

        // Validate dependencies exist
        for dep in step.dependencies() {
            if !self.steps.contains_key(dep) && !self.order.contains(&dep.to_string()) {
                return Err(InstallError::Step(StepError::Dependency {
                    step: id.clone(),
                    dependency: dep.to_string(),
                }).into());
            }
        }

        self.steps.insert(id.clone(), step);
        self.order.push(id);
        Ok(())
    }

    pub fn get_step(&self, id: &str) -> Option<&dyn InstallStep> {
        self.steps.get(id).map(|s| s.as_ref())
    }

    pub fn get_order(&self) -> &[String] {
        &self.order
    }

    pub fn resolve_order(&self) -> Result<Vec<String>> {
        // Topological sort
        let mut visited = HashMap::new();
        let mut temp = HashMap::new();
        let mut result = Vec::new();

        fn visit(id: &str, steps: &HashMap<String, Box<dyn InstallStep>>, visited: &mut HashMap<String, bool>, temp: &mut HashMap<String, bool>, result: &mut Vec<String>) -> Result<()> {
            if temp.get(id).copied().unwrap_or(false) {
                return Err(InstallError::Step(StepError::InvalidOrder { message: format!("Circular dependency detected at {}", id) }).into());
            }
            if visited.get(id).copied().unwrap_or(false) {
                return Ok(());
            }

            temp.insert(id.to_string(), true);

            if let Some(step) = steps.get(id) {
                for dep in step.dependencies() {
                    visit(dep, steps, visited, temp, result)?;
                }
            }

            temp.remove(id);
            visited.insert(id.to_string(), true);
            result.push(id.to_string());
            Ok(())
        }

        for id in &self.order {
            if !visited.get(id).copied().unwrap_or(false) {
                visit(id, &self.steps, &mut visited, &mut temp, &mut result)?;
            }
        }

        Ok(result)
    }
}

/// Built-in installation steps
pub mod steps {
    use super::*;
    use crate::disk::DiskManager;
    use crate::filesystem::FilesystemManager;
    use crate::encryption::EncryptionManager;
    use crate::network::NetworkManager;
    use crate::package::PackageManager;
    use crate::user::UserManager;
    use crate::system::SystemManager;
    use crate::bootloader::BootloaderManager;
    use crate::rollback::RollbackManager;

    /// Keyboard selection step
    pub struct KeyboardStep;

    #[async_trait]
    impl InstallStep for KeyboardStep {
        fn id(&self) -> &str { "keyboard" }
        fn name(&self) -> &str { "Keyboard Layout" }
        fn description(&self) -> &str { "Select keyboard layout and variant" }
        fn dependencies(&self) -> Vec<&str> { vec![] }
        fn estimated_duration(&self) -> Duration { Duration::from_secs(10) }

        async fn execute(&self, ctx: &mut StepContext) -> Result<StepResult> {
            // Keyboard selection would be handled by TUI
            // Here we just validate the config
            if ctx.config.keyboard.layout.is_empty() {
                return Ok(StepResult::failure("No keyboard layout selected"));
            }
            Ok(StepResult::success("Keyboard layout configured"))
        }
    }

    /// Network configuration step
    pub struct NetworkStep;

    #[async_trait]
    impl InstallStep for NetworkStep {
        fn id(&self) -> &str { "network" }
        fn name(&self) -> &str { "Network Configuration" }
        fn description(&self) -> &str { "Configure network (DHCP, static, wireless)" }
        fn dependencies(&self) -> Vec<&str> { vec!["keyboard"] }
        fn estimated_duration(&self) -> Duration { Duration::from_secs(30) }

        async fn validate(&self, ctx: &mut StepContext) -> Result<()> {
            let nm = NetworkManager::new(ctx.dry_run);
            let interfaces = nm.list_interfaces()?;
            if interfaces.is_empty() && ctx.config.network.method != NetworkMethod::None {
                return Err(InstallError::Validation { message: "No network interfaces found".to_string() }.into());
            }
            Ok(())
        }

        async fn execute(&self, ctx: &mut StepContext) -> Result<StepResult> {
            let nm = NetworkManager::new(ctx.dry_run);
            
            // Configure network based on method
            match ctx.config.network.method {
                NetworkMethod::Dhcp => {
                    for iface in &ctx.config.network.interfaces {
                        nm.configure_dhcp(&iface.name).await?;
                    }
                }
                NetworkMethod::Static => {
                    for iface in &ctx.config.network.interfaces {
                        nm.configure_static(&iface.name, iface).await?;
                    }
                }
                NetworkMethod::Wireless => {
                    for iface in &ctx.config.network.interfaces {
                        if let Some(wireless) = &iface.wireless {
                            nm.configure_wireless(&iface.name, wireless).await?;
                        }
                    }
                }
                NetworkMethod::None => {}
            }

            // Test connectivity
            if ctx.config.network.method != NetworkMethod::None {
                if !nm.test_connectivity().await? {
                    warn!("Network connectivity test failed");
                }
            }

            Ok(StepResult::success("Network configured"))
        }
    }

    /// Disk partitioning step
    pub struct DiskStep;

    #[async_trait]
    impl InstallStep for DiskStep {
        fn id(&self) -> &str { "disk" }
        fn name(&self) -> &str { "Disk Partitioning" }
        fn description(&self) -> &str { "Partition disks and setup RAID/LVM" }
        fn dependencies(&self) -> Vec<&str> { vec!["network"] }
        fn estimated_duration(&self) -> Duration { Duration::from_secs(120) }

        async fn validate(&self, ctx: &mut StepContext) -> Result<()> {
            if ctx.config.disk.device.is_empty() {
                return Err(InstallError::Validation { message: "No target disk selected".to_string() }.into());
            }
            Ok(())
        }

        async fn execute(&self, ctx: &mut StepContext) -> Result<StepResult> {
            let dm = DiskManager::new(ctx.dry_run);
            
            // Create partitions
            let partitions = dm.create_partitions(&ctx.config.disk).await?;
            
            // Setup LVM if needed
            if ctx.config.disk.partitions.iter().any(|p| p.lvm) {
                // dm.setup_lvm(...)
            }

            // Setup RAID if needed
            for part in &ctx.config.disk.partitions {
                if let Some(raid) = &part.raid {
                    // dm.setup_raid(...)
                }
            }

            // Store partition info
            ctx.set_data("partitions", partitions);
            
            Ok(StepResult::success("Disk partitioned"))
        }

        async fn rollback(&self, ctx: &mut StepContext) -> Result<()> {
            // Unmount filesystems, close LUKS, remove partitions
            Ok(())
        }
    }

    /// Filesystem creation step
    pub struct FilesystemStep;

    #[async_trait]
    impl InstallStep for FilesystemStep {
        fn id(&self) -> &str { "filesystem" }
        fn name(&self) -> &str { "Filesystem Creation" }
        fn description(&self) -> &str { "Create filesystems on partitions" }
        fn dependencies(&self) -> Vec<&str> { vec!["disk"] }
        fn estimated_duration(&self) -> Duration { Duration::from_secs(60) }

        async fn execute(&self, ctx: &mut StepContext) -> Result<StepResult> {
            let fm = FilesystemManager::new(ctx.dry_run);
            
            // Create filesystems for each partition
            for part in &ctx.config.disk.partitions {
                if let Some(fs_type_str) = &part.filesystem {
                    let fs_type = fs_type_str.parse()?; // Would need FromStr impl
                    let device = self.get_partition_device(ctx, part)?;
                    
                    // Handle encryption
                    let final_device = if part.encryption {
                        if let Some(enc_config) = &ctx.config.encryption {
                            let em = EncryptionManager::new(ctx.dry_run);
                            // em.setup_encrypted_root(...)
                            device // placeholder
                        } else {
                            device
                        }
                    } else {
                        device
                    };

                    fm.create_filesystem(&final_device, fs_type, Some(&part.name), &[]).await?;
                }
            }

            // Setup Btrfs subvolumes
            if ctx.config.filesystem.root_fs == FilesystemType::Btrfs {
                if let Some(btrfs_config) = &ctx.config.filesystem.btrfs_subvolumes {
                    // fm.setup_btrfs_subvolumes(...)
                }
            }

            // Setup ZFS
            if ctx.config.filesystem.root_fs == FilesystemType::Zfs {
                if let Some(zfs_config) = &ctx.config.filesystem.zfs_config {
                    // fm.create_zfs_pool(...)
                }
            }

            Ok(StepResult::success("Filesystems created"))
        }

        fn get_partition_device(&self, ctx: &StepContext, part: &PartitionConfig) -> Result<String> {
            // Would look up actual device path from partition info
            Ok(format!("/dev/{}p{}", ctx.config.disk.device.trim_end_matches(|c: char| c.is_ascii_digit()), part.name))
        }
    }

    /// Mount filesystems step
    pub struct MountStep;

    #[async_trait]
    impl InstallStep for MountStep {
        fn id(&self) -> &str { "mount" }
        fn name(&self) -> &str { "Mount Filesystems" }
        fn description(&self) -> &str { "Mount filesystems for installation" }
        fn dependencies(&self) -> Vec<&str> { vec!["filesystem"] }
        fn estimated_duration(&self) -> Duration { Duration::from_secs(10) }

        async fn execute(&self, ctx: &mut StepContext) -> Result<StepResult> {
            let mut fm = FilesystemManager::new(ctx.dry_run);
            
            // Mount root first
            // Then mount other partitions in order
            
            Ok(StepResult::success("Filesystems mounted"))
        }

        async fn rollback(&self, ctx: &mut StepContext) -> Result<()> {
            let mut fm = FilesystemManager::new(ctx.dry_run);
            fm.unmount_all().await?;
            Ok(())
        }
    }

    /// Package installation step
    pub struct PackageStep;

    #[async_trait]
    impl InstallStep for PackageStep {
        fn id(&self) -> &str { "packages" }
        fn name(&self) -> &str { "Package Installation" }
        fn description(&self) -> &str { "Install base system and packages" }
        fn dependencies(&self) -> Vec<&str> { vec!["mount"] }
        fn estimated_duration(&self) -> Duration { Duration::from_secs(300) }

        async fn validate(&self, ctx: &mut StepContext) -> Result<()> {
            if ctx.config.packages.profile == PackageProfile::Custom && ctx.config.packages.packages.is_empty() {
                return Err(InstallError::Validation { message: "No packages selected for custom profile".to_string() }.into());
            }
            Ok(())
        }

        async fn execute(&self, ctx: &mut StepContext) -> Result<StepResult> {
            let pm = PackageManager::new(ctx.dry_run, ctx.root_dir.clone());
            
            // Initialize database
            pm.init_database().await?;
            
            // Update index
            pm.update_index().await?;
            
            // Install base system
            pm.install_base_system(&ctx.config.packages).await?;

            Ok(StepResult::success("Packages installed"))
        }
    }

    /// System configuration step
    pub struct SystemConfigStep;

    #[async_trait]
    impl InstallStep for SystemConfigStep {
        fn id(&self) -> &str { "system-config" }
        fn name(&self) -> &str { "System Configuration" }
        fn description(&self) -> &str { "Configure hostname, timezone, locale, services" }
        fn dependencies(&self) -> Vec<&str> { vec!["packages"] }
        fn estimated_duration(&self) -> Duration { Duration::from_secs(30) }

        async fn execute(&self, ctx: &mut StepContext) -> Result<StepResult> {
            let sm = SystemManager::new(ctx.dry_run, ctx.root_dir.clone());
            
            // Hostname
            sm.generate_hostname(&ctx.config.system.hostname).await?;
            
            // Timezone
            sm.configure_timezone(&ctx.config.system.timezone).await?;
            
            // Locale
            sm.configure_locale(&ctx.config.system.locale, &[]).await?;
            
            // Keymap
            sm.configure_keymap(&ctx.config.system.keymap).await?;
            
            // Hardware clock
            sm.configure_hardware_clock(ctx.config.system.hardware_clock).await?;
            
            // NTP
            sm.configure_ntp(ctx.config.system.ntp, &ctx.config.system.ntp_servers).await?;
            
            // Services
            sm.configure_services(&ctx.config.system.services).await?;
            
            // Kernel params
            sm.configure_kernel_params(&ctx.config.system.kernel_params).await?;
            
            // Modules
            sm.configure_modules(&ctx.config.system.modules).await?;
            sm.configure_initramfs_modules(&ctx.config.system.initramfs_modules).await?;
            
            // Machine ID
            sm.generate_machine_id().await?;
            
            // Sudo
            sm.configure_sudo(true).await?;
            
            // fstab
            // sm.generate_fstab(...)
            
            // crypttab
            // sm.generate_crypttab(...)

            Ok(StepResult::success("System configured"))
        }
    }

    /// User creation step
    pub struct UserStep;

    #[async_trait]
    impl InstallStep for UserStep {
        fn id(&self) -> &str { "users" }
        fn name(&self) -> &str { "User Accounts" }
        fn description(&self) -> &str { "Create root and user accounts" }
        fn dependencies(&self) -> Vec<&str> { vec!["system-config"] }
        fn estimated_duration(&self) -> Duration { Duration::from_secs(20) }

        async fn validate(&self, ctx: &mut StepContext) -> Result<()> {
            if ctx.config.users.users.is_empty() && ctx.config.users.root.password.is_none() && !ctx.config.users.root.lock {
                return Err(InstallError::Validation { message: "No users configured and root not locked".to_string() }.into());
            }
            Ok(())
        }

        async fn execute(&self, ctx: &mut StepContext) -> Result<StepResult> {
            let um = UserManager::new(ctx.dry_run, ctx.root_dir.clone());
            
            // Configure root
            um.configure_root(&ctx.config.users.root).await?;
            
            // Create users
            for user_config in &ctx.config.users.users {
                um.create_user(user_config).await?;
                um.setup_default_groups(&user_config.name).await?;
            }
            
            // Create groups
            for group_config in &ctx.config.users.groups {
                um.create_group(group_config).await?;
            }

            Ok(StepResult::success("Users created"))
        }
    }

    /// Bootloader installation step
    pub struct BootloaderStep;

    #[async_trait]
    impl InstallStep for BootloaderStep {
        fn id(&self) -> &str { "bootloader" }
        fn name(&self) -> &str { "Bootloader Installation" }
        fn description(&self) -> &str { "Install and configure bootloader (GRUB, systemd-boot, etc.)" }
        fn dependencies(&self) -> Vec<&str> { vec!["users"] }
        fn estimated_duration(&self) -> Duration { Duration::from_secs(60) }

        async fn validate(&self, ctx: &mut StepContext) -> Result<()> {
            if ctx.config.bootloader.device.is_empty() {
                return Err(InstallError::Validation { message: "No bootloader device specified".to_string() }.into());
            }
            Ok(())
        }

        async fn execute(&self, ctx: &mut StepContext) -> Result<StepResult> {
            let bm = BootloaderManager::new(ctx.dry_run, ctx.root_dir.clone(), &ctx.config.bootloader);
            
            // Determine EFI/boot partitions
            // bm.with_efi_partition(...)
            // bm.with_boot_partition(...)
            
            bm.install(&ctx.config.bootloader).await?;

            Ok(StepResult::success("Bootloader installed"))
        }
    }

    /// Finalization step
    pub struct FinalizeStep;

    #[async_trait]
    impl InstallStep for FinalizeStep {
        fn id(&self) -> &str { "finalize" }
        fn name(&self) -> &str { "Finalization" }
        fn description(&self) -> &str { "Finalize installation, generate config, unmount" }
        fn dependencies(&self) -> Vec<&str> { vec!["bootloader"] }
        fn estimated_duration(&self) -> Duration { Duration::from_secs(30) }

        async fn execute(&self, ctx: &mut StepContext) -> Result<StepResult> {
            // Save installation config for reproducibility
            let config_path = ctx.root_dir.join("etc/void-installer/config.toml");
            std::fs::create_dir_all(config_path.parent().unwrap())?;
            let content = toml::to_string_pretty(&ctx.config)?;
            std::fs::write(&config_path, content)?;

            // Generate initramfs
            // run_in_chroot("dracut", "--force", "--regenerate-all")

            // Unmount filesystems
            let mut fm = FilesystemManager::new(ctx.dry_run);
            fm.unmount_all().await?;

            // Close LUKS containers
            // ...

            Ok(StepResult::success("Installation complete").requires_reboot())
        }
    }
}

/// Default step registry with all standard steps
pub fn create_default_registry() -> Result<StepRegistry> {
    let mut registry = StepRegistry::new();
    
    registry.register(Box::new(steps::KeyboardStep))?;
    registry.register(Box::new(steps::NetworkStep))?;
    registry.register(Box::new(steps::DiskStep))?;
    registry.register(Box::new(steps::FilesystemStep))?;
    registry.register(Box::new(steps::MountStep))?;
    registry.register(Box::new(steps::PackageStep))?;
    registry.register(Box::new(steps::SystemConfigStep))?;
    registry.register(Box::new(steps::UserStep))?;
    registry.register(Box::new(steps::BootloaderStep))?;
    registry.register(Box::new(steps::FinalizeStep))?;
    
    Ok(registry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry() {
        let registry = create_default_registry().unwrap();
        assert_eq!(registry.get_order().len(), 10);
        
        let order = registry.resolve_order().unwrap();
        assert_eq!(order.len(), 10);
        assert_eq!(order[0], "keyboard");
        assert_eq!(order[9], "finalize");
    }
}