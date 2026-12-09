use anyhow::{Context, Result};
use std::process::Command;

pub struct BootloaderManager;

impl BootloaderManager {
    pub fn new() -> Self {
        Self
    }

    pub fn install(&self, disk: &str, efi: bool, dry_run: bool) -> Result<()> {
        if efi {
            self.install_grub_efi(disk, dry_run)
        } else {
            self.install_grub_bios(disk, dry_run)
        }
    }

    fn install_grub_efi(&self, disk: &str, dry_run: bool) -> Result<()> {
        if !dry_run {
            // Mount EFI partition
            let efi_partition = format!("{}1", disk); // Assuming first partition is EFI
            let output = Command::new("mount")
                .args([&efi_partition, "/mnt/boot/efi"])
                .output()
                .context("Failed to mount EFI partition")?;
            
            if !output.status.success() {
                anyhow::bail!("mount EFI failed: {}", String::from_utf8_lossy(&output.stderr));
            }

            // Install GRUB for EFI
            let output = Command::new("grub-install")
                .args([
                    "--target=x86_64-efi",
                    "--efi-directory=/mnt/boot/efi",
                    "--bootloader-id=rustos",
                    "--recheck",
                    disk
                ])
                .output()
                .context("Failed to run grub-install")?;
            
            if !output.status.success() {
                anyhow::bail!("grub-install EFI failed: {}", String::from_utf8_lossy(&output.stderr));
            }

            // Generate GRUB config
            let output = Command::new("grub-mkconfig")
                .args(["-o", "/mnt/boot/grub/grub.cfg"])
                .output()
                .context("Failed to run grub-mkconfig")?;
            
            if !output.status.success() {
                anyhow::bail!("grub-mkconfig failed: {}", String::from_utf8_lossy(&output.stderr));
            }
        }

        Ok(())
    }

    fn install_grub_bios(&self, disk: &str, dry_run: bool) -> Result<()> {
        if !dry_run {
            // Install GRUB for BIOS
            let output = Command::new("grub-install")
                .args([
                    "--target=i386-pc",
                    "--recheck",
                    disk
                ])
                .output()
                .context("Failed to run grub-install")?;
            
            if !output.status.success() {
                anyhow::bail!("grub-install BIOS failed: {}", String::from_utf8_lossy(&output.stderr));
            }

            // Generate GRUB config
            let output = Command::new("grub-mkconfig")
                .args(["-o", "/mnt/boot/grub/grub.cfg"])
                .output()
                .context("Failed to run grub-mkconfig")?;
            
            if !output.status.success() {
                anyhow::bail!("grub-mkconfig failed: {}", String::from_utf8_lossy(&output.stderr));
            }
        }

        Ok(())
    }

    pub fn update(&self, disk: &str, dry_run: bool) -> Result<()> {
        if !dry_run {
            let output = Command::new("grub-mkconfig")
                .args(["-o", "/boot/grub/grub.cfg"])
                .output()
                .context("Failed to run grub-mkconfig")?;
            
            if !output.status.success() {
                anyhow::bail!("grub-mkconfig failed: {}", String::from_utf8_lossy(&output.stderr));
            }
        }

        Ok(())
    }

    pub fn get_info(&self, disk: &str) -> Result<String> {
        let output = Command::new("lsblk")
            .args(["-o", "NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,PARTFLAGS", disk])
            .output()
            .context("Failed to run lsblk")?;

        if !output.status.success() {
            anyhow::bail!("lsblk failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}