//! Bootloader abstraction for atomic updates.

use std::path::{Path, PathBuf};
use std::fs;
use portable_core::{Error, Result};
use tokio::fs;
use tokio::process::Command;
use serde::{Deserialize, Serialize};
use crate::{PartitionId, PartitionLayout};

/// Bootloader type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BootloaderType {
    Grub,
    SystemdBoot,
    Uefi,
    Custom,
}

/// Bootloader configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootloaderConfig {
    pub bootloader_type: BootloaderType,
    pub config_path: PathBuf,
    pub esp_path: Option<PathBuf>, // EFI System Partition
    pub kernel_path: Option<PathBuf>,
    pub initrd_path: Option<PathBuf>,
    pub cmdline: String,
}

impl BootloaderConfig {
    pub fn new(bootloader_type: BootloaderType, config_path: PathBuf) -> Self {
        Self {
            bootloader_type,
            config_path,
            esp_path: None,
            kernel_path: None,
            initrd_path: None,
            cmdline: String::new(),
        }
    }

    pub fn with_esp(mut self, esp_path: PathBuf) -> Self {
        self.esp_path = Some(esp_path);
        self
    }

    pub fn with_kernel(mut self, kernel: PathBuf, initrd: Option<PathBuf>) -> Self {
        self.kernel_path = Some(kernel);
        self.initrd_path = initrd;
        self
    }

    pub fn with_cmdline(mut self, cmdline: String) -> Self {
        self.cmdline = cmdline;
        self
    }
}

/// Bootloader abstraction
pub struct Bootloader {
    config: BootloaderConfig,
}

impl Bootloader {
    pub fn new(config: BootloaderConfig) -> Self {
        Self { config }
    }

    /// Get boot entries
    pub async fn get_boot_entries(&self) -> Result<Vec<BootEntry>> {
        match self.config.bootloader_type {
            BootloaderType::Grub => self.read_grub_entries().await,
            BootloaderType::SystemdBoot => self.read_systemd_boot_entries().await,
            BootloaderType::Uefi => self.read_uefi_entries().await,
            BootloaderType::Custom => Ok(Vec::new()),
        }
    }

    /// Set default boot entry
    pub async fn set_default_entry(&self, entry_id: &str) -> Result<()> {
        match self.config.bootloader_type {
            BootloaderType::Grub => self.set_grub_default(entry_id).await,
            BootloaderType::SystemdBoot => self.set_systemd_boot_default(entry_id).await,
            BootloaderType::Uefi => self.set_uefi_default(entry_id).await,
            BootloaderType::Custom => Ok(()),
        }
    }

    /// Create boot entry for partition
    pub async fn create_partition_entry(&self, partition: PartitionId, layout: &PartitionLayout) -> Result<BootEntry> {
        let partition_path = layout.partition_path(partition);
        
        match self.config.bootloader_type {
            BootloaderType::Grub => self.create_grub_entry(partition, &partition_path).await,
            BootloaderType::SystemdBoot => self.create_systemd_boot_entry(partition, &partition_path).await,
            BootloaderType::Uefi => self.create_uefi_entry(partition, &partition_path).await,
            BootloaderType::Custom => Ok(BootEntry::default()),
        }
    }

    /// Update bootloader for partition switch
    pub async fn update_for_partition(&self, partition: PartitionId, layout: &PartitionLayout) -> Result<()> {
        match self.config.bootloader_type {
            BootloaderType::Grub => self.update_grub_for_partition(partition, layout).await,
            BootloaderType::SystemdBoot => self.update_systemd_boot_for_partition(partition, layout).await,
            BootloaderType::Uefi => self.update_uefi_for_partition(partition, layout).await,
            BootloaderType::Custom => Ok(()),
        }
    }

    // GRUB implementation
    async fn read_grub_entries(&self) -> Result<Vec<BootEntry>> {
        // Parse /boot/grub/grub.cfg
        let grub_cfg = self.config.config_path.join("grub.cfg");
        if !grub_cfg.exists() {
            return Ok(Vec::new());
        }

        let content = fs::read_to_string(&grub_cfg).await?;
        let mut entries = Vec::new();
        let mut current_entry: Option<BootEntry> = None;

        for line in content.lines() {
            let line = line.trim();
            
            if line.starts_with("menuentry ") || line.starts_with("submenu ") {
                if let Some(entry) = current_entry.take() {
                    entries.push(entry);
                }
                
                // Extract title
                let title = line.split('"').nth(1).unwrap_or("Unknown").to_string();
                current_entry = Some(BootEntry {
                    id: uuid::Uuid::new_v4().to_string(),
                    title,
                    partition: PartitionId::A,
                    kernel: PathBuf::new(),
                    initrd: None,
                    cmdline: String::new(),
                    default: false,
                });
            } else if line.starts_with("linux ") && current_entry.is_some() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    current_entry.as_mut().unwrap().kernel = PathBuf::from(parts[1]);
                    current_entry.as_mut().unwrap().cmdline = parts[2..].join(" ");
                }
            } else if line.starts_with("initrd ") && current_entry.is_some() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    current_entry.as_mut().unwrap().initrd = Some(PathBuf::from(parts[1]));
                }
            }
        }

        if let Some(entry) = current_entry {
            entries.push(entry);
        }

        Ok(entries)
    }

    async fn set_grub_default(&self, entry_id: &str) -> Result<()> {
        // Update GRUB_DEFAULT in /etc/default/grub
        let grub_default = self.config.config_path.join("default/grub");
        if grub_default.exists() {
            let content = fs::read_to_string(&grub_default).await?;
            let updated = content.lines()
                .map(|line| {
                    if line.starts_with("GRUB_DEFAULT=") {
                        format!("GRUB_DEFAULT=\"{}\"", entry_id)
                    } else {
                        line.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            fs::write(&grub_default, updated).await?;
        }
        
        // Regenerate grub.cfg
        let output = Command::new("update-grub")
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to run update-grub: {}", e)))?;
        
        if !output.status.success() {
            return Err(Error::Internal(format!("update-grub failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        
        Ok(())
    }

    async fn create_grub_entry(&self, partition: PartitionId, partition_path: &Path) -> Result<BootEntry> {
        let entry = BootEntry {
            id: format!("portable-{}", partition.as_str().to_lowercase()),
            title: format!("Portable OS ({})", partition.as_str()),
            partition,
            kernel: partition_path.join("boot/vmlinuz"),
            initrd: Some(partition_path.join("boot/initrd.img")),
            cmdline: format!("root={} {}", partition_path.display(), self.config.cmdline),
            default: false,
        };
        Ok(entry)
    }

    async fn update_grub_for_partition(&self, partition: PartitionId, layout: &PartitionLayout) -> Result<()> {
        let partition_path = layout.partition_path(partition);
        let grub_env = partition_path.join("boot/grub/grubenv");
        
        if grub_env.exists() {
            let output = Command::new("grub-editenv")
                .args([grub_env.to_str().unwrap(), "set", "saved_entry=0"])
                .output()
                .await
                .map_err(|e| Error::Internal(format!("Failed to update GRUB: {}", e)))?;
            
            if !output.status.success() {
                return Err(Error::Internal(format!("GRUB update failed: {}", String::from_utf8_lossy(&output.stderr))));
            }
        }
        
        Ok(())
    }

    // systemd-boot implementation
    async fn read_systemd_boot_entries(&self) -> Result<Vec<BootEntry>> {
        let entries_dir = self.config.config_path.join("loader/entries");
        if !entries_dir.exists() {
            return Ok(Vec::new());
        }

        let mut entries = Vec::new();
        let mut dir_entries = fs::read_dir(&entries_dir).await?;
        
        while let Some(entry) = dir_entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("conf") {
                let content = fs::read_to_string(&path).await?;
                let mut boot_entry = BootEntry::default();
                boot_entry.id = path.file_stem().unwrap().to_string_lossy().to_string();
                
                for line in content.lines() {
                    if line.starts_with("title ") {
                        boot_entry.title = line["title ".len()..].to_string();
                    } else if line.starts_with("linux ") {
                        boot_entry.kernel = PathBuf::from(line["linux ".len()..].trim());
                    } else if line.starts_with("initrd ") {
                        boot_entry.initrd = Some(PathBuf::from(line["initrd ".len()..].trim()));
                    } else if line.starts_with("options ") {
                        boot_entry.cmdline = line["options ".len()..].to_string();
                    }
                }
                
                entries.push(boot_entry);
            }
        }
        
        Ok(entries)
    }

    async fn set_systemd_boot_default(&self, entry_id: &str) -> Result<()> {
        let loader_conf = self.config.config_path.join("loader/loader.conf");
        if loader_conf.exists() {
            let content = fs::read_to_string(&loader_conf).await?;
            let updated = content.lines()
                .map(|line| {
                    if line.starts_with("default ") {
                        format!("default {}", entry_id)
                    } else {
                        line.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            fs::write(&loader_conf, updated).await?;
        }
        Ok(())
    }

    async fn create_systemd_boot_entry(&self, partition: PartitionId, partition_path: &Path) -> Result<BootEntry> {
        let entry = BootEntry {
            id: format!("portable-{}.conf", partition.as_str().to_lowercase()),
            title: format!("Portable OS ({})", partition.as_str()),
            partition,
            kernel: partition_path.join("boot/vmlinuz"),
            initrd: Some(partition_path.join("boot/initrd.img")),
            cmdline: format!("root={} {}", partition_path.display(), self.config.cmdline),
            default: false,
        };
        Ok(entry)
    }

    async fn update_systemd_boot_for_partition(&self, partition: PartitionId, layout: &PartitionLayout) -> Result<()> {
        let entry_id = format!("portable-{}.conf", partition.as_str().to_lowercase());
        self.set_systemd_boot_default(&entry_id).await
    }

    // UEFI implementation
    async fn read_uefi_entries(&self) -> Result<Vec<BootEntry>> {
        let output = Command::new("efibootmgr")
            .args(["-v"])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to run efibootmgr: {}", e)))?;
        
        if !output.status.success() {
            return Ok(Vec::new());
        }
        
        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut entries = Vec::new();
        
        for line in stdout.lines() {
            if line.contains("Boot") && line.contains("*") {
                // Parse efibootmgr output
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 4 {
                    let id = parts[0].trim_start_matches("Boot").trim_end_matches("*").to_string();
                    let title = parts[3..].join(" ");
                    entries.push(BootEntry {
                        id,
                        title,
                        partition: PartitionId::A,
                        kernel: PathBuf::new(),
                        initrd: None,
                        cmdline: String::new(),
                        default: line.contains("*"),
                    });
                }
            }
        }
        
        Ok(entries)
    }

    async fn set_uefi_default(&self, entry_id: &str) -> Result<()> {
        let output = Command::new("efibootmgr")
            .args(["-n", entry_id])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to run efibootmgr: {}", e)))?;
        
        if !output.status.success() {
            return Err(Error::Internal(format!("efibootmgr failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        
        Ok(())
    }

    async fn create_uefi_entry(&self, partition: PartitionId, partition_path: &Path) -> Result<BootEntry> {
        let entry = BootEntry {
            id: format!("portable-{}", partition.as_str().to_lowercase()),
            title: format!("Portable OS ({})", partition.as_str()),
            partition,
            kernel: partition_path.join("boot/vmlinuz"),
            initrd: Some(partition_path.join("boot/initrd.img")),
            cmdline: format!("root={} {}", partition_path.display(), self.config.cmdline),
            default: false,
        };
        Ok(entry)
    }

    async fn update_uefi_for_partition(&self, partition: PartitionId, _layout: &PartitionLayout) -> Result<()> {
        let entry_id = format!("portable-{}", partition.as_str().to_lowercase());
        self.set_uefi_default(&entry_id).await
    }
}

/// Boot entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootEntry {
    pub id: String,
    pub title: String,
    pub partition: PartitionId,
    pub kernel: PathBuf,
    pub initrd: Option<PathBuf>,
    pub cmdline: String,
    pub default: bool,
}

impl Default for BootEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            partition: PartitionId::A,
            kernel: PathBuf::new(),
            initrd: None,
            cmdline: String::new(),
            default: false,
        }
    }
}

/// Bootloader manager for handling multiple bootloaders
pub struct BootloaderManager {
    bootloaders: HashMap<BootloaderType, Bootloader>,
}

impl BootloaderManager {
    pub fn new() -> Self {
        Self {
            bootloaders: HashMap::new(),
        }
    }

    pub fn add_bootloader(&mut self, bootloader: Bootloader) {
        self.bootloaders.insert(bootloader.config.bootloader_type, bootloader);
    }

    pub fn get_bootloader(&self, bootloader_type: BootloaderType) -> Option<&Bootloader> {
        self.bootloaders.get(&bootloader_type)
    }

    pub fn get_bootloader_mut(&mut self, bootloader_type: BootloaderType) -> Option<&mut Bootloader> {
        self.bootloaders.get_mut(&bootloader_type)
    }

    pub async fn sync_all(&self, layout: &PartitionLayout) -> Result<()> {
        for bootloader in self.bootloaders.values() {
            let active = layout.active_partition();
            bootloader.update_for_partition(active, layout).await?;
        }
        Ok(())
    }
}

impl Default for BootloaderManager {
    fn default() -> Self {
        Self::new()
    }
}

use std::collections::HashMap;
use uuid::Uuid;