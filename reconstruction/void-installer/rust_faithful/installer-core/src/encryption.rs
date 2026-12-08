//! Encryption operations for the installer (LUKS2 with Argon2)

use std::path::{Path, PathBuf};
use std::process::Command;
use anyhow::{Context, Result};
use tracing::{debug, info, warn};
use zeroize::Zeroize;
use secrecy::{SecretString, ExposeSecret};
use argon2::{Argon2, Algorithm, Version, Params};

use crate::config::*;
use crate::error::*;

/// Encryption manager for LUKS operations
pub struct EncryptionManager {
    dry_run: bool,
}

impl EncryptionManager {
    pub fn new(dry_run: bool) -> Self {
        Self { dry_run }
    }

    /// Encrypt a partition with LUKS2
    pub fn encrypt_partition(
        &self,
        device: &str,
        config: &EncryptionConfig,
        passphrase: &SecretString,
    ) -> Result<()> {
        info!("Encrypting {} with LUKS2", device);
        
        if self.dry_run {
            info!("DRY RUN: Would encrypt {} with LUKS2", device);
            return Ok(());
        }

        // Validate device exists and is a block device
        self.validate_block_device(device)?;

        // Check if already encrypted
        if self.is_luks(device)? {
            return Err(InstallError::Encryption(format!("Device {} is already LUKS encrypted", device)).into());
        }

        // Wipe device first
        self.wipe_for_encryption(device)?;

        // Build cryptsetup arguments
        let mut args = vec![
            "luksFormat".to_string(),
            "--type".to_string(),
            "luks2".to_string(),
            "--cipher".to_string(),
            self.cipher_string(&config.algorithm),
            "--key-size".to_string(),
            config.key_size.to_string(),
            "--hash".to_string(),
            config.hash.to_string().to_lowercase(),
            "--iter-time".to_string(),
            config.iterations.to_string(),
            "--use-urandom".to_string(),
            "--verify-passphrase".to_string(),
            device.to_string(),
        ];

        // Add Argon2 parameters
        args.extend(self.argon2_args(&config.argon2)?);

        // Add key file if specified
        if let Some(key_file) = &config.key_file {
            args.push("--key-file".to_string());
            args.push(key_file.to_string_lossy().to_string());
        }

        // Run cryptsetup with passphrase
        self.run_cryptsetup_with_passphrase(&args, passphrase)?;

        // Verify the encryption
        self.verify_luks(device)?;

        // Open the container
        let mapper_name = self.get_mapper_name(device);
        self.open_luks(device, &mapper_name, passphrase, config.key_file.as_deref())?;

        info!("Successfully encrypted {}", device);
        Ok(())
    }

    /// Open existing LUKS container
    pub fn open_luks(
        &self,
        device: &str,
        name: &str,
        passphrase: &SecretString,
        key_file: Option<&Path>,
    ) -> Result<()> {
        info!("Opening LUKS container {} as {}", device, name);
        
        if self.dry_run {
            return Ok(());
        }

        let mut args = vec![
            "open".to_string(),
            "--type".to_string(),
            "luks2".to_string(),
            device.to_string(),
            name.to_string(),
        ];

        if let Some(kf) = key_file {
            args.push("--key-file".to_string());
            args.push(kf.to_string_lossy().to_string());
        } else {
            args.push("--key-slot".to_string());
            args.push("0".to_string());
        }

        self.run_cryptsetup_with_passphrase(&args, passphrase)?;

        // Verify it's open
        let mapper_path = Path::new("/dev/mapper").join(name);
        if !mapper_path.exists() {
            return Err(InstallError::Encryption(format!("Mapper device {} not created", mapper_path.display())).into());
        }

        Ok(())
    }

    /// Close LUKS container
    pub fn close_luks(&self, name: &str) -> Result<()> {
        info!("Closing LUKS container {}", name);
        
        if self.dry_run {
            return Ok(());
        }

        self.run_command("cryptsetup", &["close", name])?;
        Ok(())
    }

    /// Add additional passphrase/key to LUKS
    pub fn add_key(
        &self,
        device: &str,
        existing_passphrase: &SecretString,
        new_passphrase: &SecretString,
        key_file: Option<&Path>,
    ) -> Result<()> {
        info!("Adding new key to LUKS device {}", device);
        
        if self.dry_run {
            return Ok(());
        }

        let mut args = vec![
            "luksAddKey".to_string(),
            device.to_string(),
        ];

        if let Some(kf) = key_file {
            args.push("--key-file".to_string());
            args.push(kf.to_string_lossy().to_string());
        }

        // We need to provide both old and new passphrases
        // This is complex with the current API, would need interactive input
        // For now, return an error indicating manual intervention needed
        Err(InstallError::Encryption("Adding keys requires interactive mode".to_string()).into())
    }

    /// Remove key from LUKS
    pub fn remove_key(&self, device: &str, key_slot: u32, passphrase: &SecretString) -> Result<()> {
        info!("Removing key slot {} from {}", key_slot, device);
        
        if self.dry_run {
            return Ok(());
        }

        let args = vec![
            "luksKillSlot".to_string(),
            device.to_string(),
            key_slot.to_string(),
        ];

        self.run_cryptsetup_with_passphrase(&args, passphrase)?;
        Ok(())
    }

    /// Change passphrase
    pub fn change_passphrase(
        &self,
        device: &str,
        old_passphrase: &SecretString,
        new_passphrase: &SecretString,
        key_slot: Option<u32>,
    ) -> Result<()> {
        info!("Changing passphrase for {}", device);
        
        if self.dry_run {
            return Ok(());
        }

        // Use luksChangeKey which replaces a key slot
        let slot = key_slot.unwrap_or(0);
        let args = vec![
            "luksChangeKey".to_string(),
            device.to_string(),
            "--key-slot".to_string(),
            slot.to_string(),
        ];

        // Would need to provide both passphrases
        Err(InstallError::Encryption("Changing passphrase requires interactive mode".to_string()).into())
    }

    /// Get LUKS header info
    pub fn get_luks_info(&self, device: &str) -> Result<LuksInfo> {
        let output = self.run_command("cryptsetup", &["luksDump", device, "--disable-external-tokens"])?;
        
        let mut info = LuksInfo::default();
        for line in output.stdout.lines() {
            if line.contains("Version:") {
                info.version = line.split(':').nth(1).unwrap_or("").trim().to_string();
            } else if line.contains("Cipher name:") {
                info.cipher = line.split(':').nth(1).unwrap_or("").trim().to_string();
            } else if line.contains("Cipher mode:") {
                info.cipher_mode = line.split(':').nth(1).unwrap_or("").trim().to_string();
            } else if line.contains("Hash spec:") {
                info.hash = line.split(':').nth(1).unwrap_or("").trim().to_string();
            } else if line.contains("PBKDF:") {
                info.pbkdf = line.split(':').nth(1).unwrap_or("").trim().to_string();
            } else if line.contains("Iterations:") {
                info.iterations = line.split(':').nth(1).unwrap_or("").trim().parse().unwrap_or(0);
            } else if line.contains("Key slots:") {
                // Parse key slots from subsequent lines
            }
        }

        Ok(info)
    }

    /// Check if device is LUKS encrypted
    pub fn is_luks(&self, device: &str) -> Result<bool> {
        let output = self.run_command("cryptsetup", &["isLuks", device])?;
        Ok(output.status == 0)
    }

    /// Verify LUKS header
    pub fn verify_luks(&self, device: &str) -> Result<()> {
        let output = self.run_command("cryptsetup", &["luksDump", device, "--disable-external-tokens"])?;
        if output.status != 0 {
            return Err(InstallError::Encryption("LUKS verification failed".to_string()).into());
        }
        Ok(())
    }

    /// Backup LUKS header
    pub fn backup_luks_header(&self, device: &str, backup_path: &Path) -> Result<()> {
        info!("Backing up LUKS header for {} to {}", device, backup_path.display());
        
        if self.dry_run {
            return Ok(());
        }

        self.run_command("cryptsetup", &["luksHeaderBackup", device, "--header-backup-file", backup_path.to_string_lossy().as_ref()])?;
        Ok(())
    }

    /// Restore LUKS header
    pub fn restore_luks_header(&self, device: &str, backup_path: &Path) -> Result<()> {
        info!("Restoring LUKS header for {} from {}", device, backup_path.display());
        
        if self.dry_run {
            return Ok(());
        }

        self.run_command("cryptsetup", &["luksHeaderRestore", device, "--header-backup-file", backup_path.to_string_lossy().as_ref()])?;
        Ok(())
    }

    /// Generate secure passphrase using Argon2
    pub fn generate_passphrase(&self, length: usize) -> SecretString {
        use rand::RngCore;
        let mut bytes = vec![0u8; length];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        // Use URL-safe base64
        let passphrase = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&bytes);
        bytes.zeroize();
        SecretString::new(passphrase.into())
    }

    /// Derive key from passphrase using Argon2
    pub fn derive_key(&self, passphrase: &SecretString, salt: &[u8], config: &Argon2Config) -> Result<Vec<u8>> {
        let params = Params::new(
            config.memory_kib,
            config.iterations,
            config.parallelism,
            Some(32), // 256-bit output
        )?;

        let algorithm = match config.variant {
            Argon2Variant::Argon2d => Algorithm::Argon2d,
            Argon2Variant::Argon2i => Algorithm::Argon2i,
            Argon2Variant::Argon2id => Algorithm::Argon2id,
        };

        let argon2 = Argon2::new(algorithm, Version::V0x13, params);
        let mut output = vec![0u8; 32];
        argon2.hash_password_into(passphrase.expose_secret().as_bytes(), salt, &mut output)?;
        Ok(output)
    }

    /// Setup encrypted root with LUKS2
    pub fn setup_encrypted_root(
        &self,
        device: &str,
        config: &EncryptionConfig,
        passphrase: &SecretString,
    ) -> Result<String> {
        info!("Setting up encrypted root on {}", device);
        
        // Encrypt the partition
        self.encrypt_partition(device, config, passphrase)?;

        // Return mapper name
        let mapper_name = self.get_mapper_name(device);
        Ok(format!("/dev/mapper/{}", mapper_name))
    }

    /// Setup encrypted swap
    pub fn setup_encrypted_swap(&self, device: &str, name: &str) -> Result<()> {
        info!("Setting up encrypted swap on {} as {}", device, name);
        
        if self.dry_run {
            return Ok(());
        }

        // Use random key for swap (no passphrase needed)
        let mut args = vec![
            "open".to_string(),
            "--type".to_string(),
            "plain".to_string(),
            "--cipher".to_string(),
            "aes-xts-plain64".to_string(),
            "--key-size".to_string(),
            "256".to_string(),
            "--key-file".to_string(),
            "/dev/urandom".to_string(),
            device.to_string(),
            name.to_string(),
        ];

        self.run_command("cryptsetup", &args)?;

        // Create swap on mapper device
        let mapper_path = format!("/dev/mapper/{}", name);
        self.run_command("mkswap", &[&mapper_path])?;
        self.run_command("swapon", &[&mapper_path])?;

        Ok(())
    }

    /// Configure crypttab for persistent encryption
    pub fn configure_crypttab(&self, entries: &[CrypttabEntry], root_mount: &Path) -> Result<()> {
        info!("Configuring crypttab");
        
        if self.dry_run {
            return Ok(());
        }

        let crypttab_path = root_mount.join("etc/crypttab");
        std::fs::create_dir_all(root_mount.join("etc"))?;

        let mut content = String::new();
        content.push_str("# <name>       <device>                                     <password>  <options>\n");
        
        for entry in entries {
            let line = format!(
                "{} {} {} {}\n",
                entry.name,
                entry.device,
                entry.password.as_deref().unwrap_or("none"),
                entry.options.join(" ")
            );
            content.push_str(&line);
        }

        std::fs::write(&crypttab_path, content)?;
        Ok(())
    }

    fn validate_block_device(&self, device: &str) -> Result<()> {
        let path = Path::new(device);
        if !path.exists() {
            return Err(InstallError::Disk(DiskError::DeviceNotFound { device: device.to_string() }).into());
        }

        let metadata = std::fs::metadata(path)?;
        let file_type = metadata.file_type();
        if !file_type.is_block_device() {
            return Err(InstallError::Validation { message: format!("{} is not a block device", device) }.into());
        }

        Ok(())
    }

    fn wipe_for_encryption(&self, device: &str) -> Result<()> {
        // Wipe first 10MB and last 10MB to remove any existing signatures
        self.run_command("dd", &[
            "if=/dev/zero",
            &format!("of={}", device),
            "bs=1M",
            "count=10",
            "conv=fsync"
        ])?;

        // Get size and wipe end
        let output = self.run_command("blockdev", &["--getsize64", device])?;
        let size: u64 = output.stdout.trim().parse()?;
        let seek = size / 1024 / 1024 - 10;
        
        self.run_command("dd", &[
            "if=/dev/zero",
            &format!("of={}", device),
            "bs=1M",
            "count=10",
            &format!("seek={}", seek),
            "conv=fsync"
        ])?;

        self.run_command("wipefs", &["-a", device])?;
        self.run_command("udevadm", &["settle"])?;

        Ok(())
    }

    fn cipher_string(&self, algorithm: &EncryptionAlgorithm) -> String {
        match algorithm {
            EncryptionAlgorithm::Aes => "aes-xts-plain64".to_string(),
            EncryptionAlgorithm::Serpent => "serpent-xts-plain64".to_string(),
            EncryptionAlgorithm::Twofish => "twofish-xts-plain64".to_string(),
            EncryptionAlgorithm::Camellia => "camellia-xts-plain64".to_string(),
            EncryptionAlgorithm::AesXts => "aes-xts-plain64".to_string(),
            EncryptionAlgorithm::SerpentXts => "serpent-xts-plain64".to_string(),
            EncryptionAlgorithm::TwofishXts => "twofish-xts-plain64".to_string(),
        }
    }

    fn argon2_args(&self, config: &Argon2Config) -> Result<Vec<String>> {
        let mut args = Vec::new();
        
        let pbkdf = match config.variant {
            Argon2Variant::Argon2d => "argon2d",
            Argon2Variant::Argon2i => "argon2i",
            Argon2Variant::Argon2id => "argon2id",
        };
        
        args.push("--pbkdf".to_string());
        args.push(pbkdf.to_string());
        args.push("--pbkdf-memory".to_string());
        args.push(config.memory_kib.to_string());
        args.push("--pbkdf-parallel".to_string());
        args.push(config.parallelism.to_string());
        
        Ok(args)
    }

    fn get_mapper_name(&self, device: &str) -> String {
        // Extract device name and sanitize
        let name = device.trim_start_matches("/dev/").replace('/', "-");
        format!("crypt{}", name)
    }

    fn run_cryptsetup_with_passphrase(&self, args: &[String], passphrase: &SecretString) -> Result<()> {
        if self.dry_run {
            info!("DRY RUN: cryptsetup {}", args.join(" "));
            return Ok(());
        }

        let mut cmd = Command::new("cryptsetup");
        cmd.args(args);
        cmd.stdin(std::process::Stdio::piped());
        cmd.stdout(std::process::Stdio::piped());
        cmd.stderr(std::process::Stdio::piped());

        let mut child = cmd.spawn()?;

        // Write passphrase to stdin
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            stdin.write_all(passphrase.expose_secret().as_bytes())?;
            stdin.write_all(b"\n")?;
        }

        let output = child.wait_with_output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(InstallError::Encryption(format!("cryptsetup failed: {}", stderr)).into());
        }

        Ok(())
    }

    fn run_command(&self, program: &str, args: &[&str]) -> Result<CommandOutput> {
        debug!("Running: {} {}", program, args.join(" "));
        
        if self.dry_run {
            info!("DRY RUN: {} {}", program, args.join(" "));
            return Ok(CommandOutput::default());
        }

        let mut cmd = Command::new(program);
        cmd.args(args);
        
        let output = cmd.output()
            .with_context(|| format!("Failed to execute {}", program))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(InstallError::Exec(ExecError::Failed {
                command: format!("{} {}", program, args.join(" ")),
                code: output.status.code().unwrap_or(-1),
            }).into());
        }

        Ok(CommandOutput {
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            status: output.status.code().unwrap_or(0),
        })
    }
}

/// LUKS info
#[derive(Debug, Default, Clone)]
pub struct LuksInfo {
    pub version: String,
    pub cipher: String,
    pub cipher_mode: String,
    pub hash: String,
    pub pbkdf: String,
    pub iterations: u32,
    pub key_slots: Vec<KeySlotInfo>,
}

/// Key slot info
#[derive(Debug, Clone)]
pub struct KeySlotInfo {
    pub slot: u32,
    pub enabled: bool,
    pub key_type: String,
    pub iterations: u32,
}

/// Crypttab entry
#[derive(Debug, Clone)]
pub struct CrypttabEntry {
    pub name: String,
    pub device: String,
    pub password: Option<String>, // "none" for random, path for keyfile
    pub options: Vec<String>,
}

/// Command output
#[derive(Debug, Default)]
pub struct CommandOutput {
    pub stdout: String,
    pub stderr: String,
    pub status: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cipher_strings() {
        let em = EncryptionManager::new(true);
        assert_eq!(em.cipher_string(&EncryptionAlgorithm::Aes), "aes-xts-plain64");
        assert_eq!(em.cipher_string(&EncryptionAlgorithm::Serpent), "serpent-xts-plain64");
    }
}