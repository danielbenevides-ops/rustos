//! User and group management for the installer

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use anyhow::{Context, Result};
use tracing::{debug, info, warn};
use secrecy::SecretString;

use crate::config::*;
use crate::error::*;

/// User manager
pub struct UserManager {
    dry_run: bool,
    root_dir: PathBuf,
}

impl UserManager {
    pub fn new(dry_run: bool, root_dir: PathBuf) -> Self {
        Self { dry_run, root_dir }
    }

    /// Create user
    pub fn create_user(&self, config: &UserConfig) -> Result<()> {
        info!("Creating user {}", config.name);
        
        if self.dry_run {
            return Ok(());
        }

        // Validate username
        self.validate_username(&config.name)?;

        // Check if user already exists
        if self.user_exists(&config.name)? {
            return Err(InstallError::User(UserError::UserExists { user: config.name.clone() }).into());
        }

        // Build useradd arguments
        let mut args = vec!["useradd".to_string()];

        if let Some(uid) = config.uid {
            args.push("-u".to_string());
            args.push(uid.to_string());
        }

        if let Some(gid) = config.gid {
            args.push("-g".to_string());
            args.push(gid.to_string());
        }

        if let Some(full_name) = &config.full_name {
            args.push("-c".to_string());
            args.push(full_name.clone());
        }

        args.push("-s".to_string());
        args.push(config.shell.clone());

        if config.create_home {
            args.push("-m".to_string());
            if let Some(home) = &config.home_dir {
                args.push("-d".to_string());
                args.push(home.to_string_lossy().to_string());
            }
        } else {
            args.push("-M".to_string());
        }

        // Groups
        if !config.groups.is_empty() {
            args.push("-G".to_string());
            args.push(config.groups.join(","));
        }

        // System user
        if config.uid.map_or(false, |u| u < 1000) {
            args.push("-r".to_string());
        }

        args.push(config.name.clone());

        // Run in chroot
        self.run_in_chroot(&args)?;

        // Set password if provided
        if let Some(password) = &config.password {
            self.set_password(&config.name, password)?;
        } else {
            // Lock account if no password
            self.lock_user(&config.name)?;
        }

        // Add sudo if requested
        if config.sudo {
            self.add_sudo(&config.name)?;
        }

        // Add SSH keys
        for key in &config.ssh_keys {
            self.add_ssh_key(&config.name, key)?;
        }

        Ok(())
    }

    /// Set user password
    pub fn set_password(&self, username: &str, password: &SecretString) -> Result<()> {
        info!("Setting password for {}", username);
        
        if self.dry_run {
            return Ok(());
        }

        // Use chpasswd
        let mut cmd = Command::new("chroot");
        cmd.arg(&self.root_dir);
        cmd.arg("chpasswd");
        cmd.stdin(std::process::Stdio::piped());

        let mut child = cmd.spawn()?;
        
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            stdin.write_all(format!("{}:{}\n", username, password.expose_secret()).as_bytes())?;
        }

        let output = child.wait_with_output()?;
        
        if !output.status.success() {
            return Err(InstallError::User(UserError::InvalidPassword { 
                reason: "chpasswd failed".to_string() 
            }).into());
        }

        Ok(())
    }

    /// Lock user account
    pub fn lock_user(&self, username: &str) -> Result<()> {
        info!("Locking user {}", username);
        
        if self.dry_run {
            return Ok(());
        }

        self.run_in_chroot(&["usermod", "-L", username])?;
        Ok(())
    }

    /// Unlock user account
    pub fn unlock_user(&self, username: &str) -> Result<()> {
        info!("Unlocking user {}", username);
        
        if self.dry_run {
            return Ok(());
        }

        self.run_in_chroot(&["usermod", "-U", username])?;
        Ok(())
    }

    /// Add user to group
    pub fn add_to_group(&self, username: &str, group: &str) -> Result<()> {
        info!("Adding user {} to group {}", username, group);
        
        if self.dry_run {
            return Ok(());
        }

        self.run_in_chroot(&["usermod", "-aG", group, username])?;
        Ok(())
    }

    /// Remove user from group
    pub fn remove_from_group(&self, username: &str, group: &str) -> Result<()> {
        info!("Removing user {} from group {}", username, group);
        
        if self.dry_run {
            return Ok(());
        }

        self.run_in_chroot(&["gpasswd", "-d", username, group])?;
        Ok(())
    }

    /// Create group
    pub fn create_group(&self, config: &GroupConfig) -> Result<()> {
        info!("Creating group {}", config.name);
        
        if self.dry_run {
            return Ok(());
        }

        let mut args = vec!["groupadd".to_string()];

        if let Some(gid) = config.gid {
            args.push("-g".to_string());
            args.push(gid.to_string());
        }

        if config.system {
            args.push("-r".to_string());
        }

        args.push(config.name.clone());

        self.run_in_chroot(&args)?;

        // Add members
        for member in &config.members {
            self.add_to_group(member, &config.name)?;
        }

        Ok(())
    }

    /// Add sudo access
    pub fn add_sudo(&self, username: &str) -> Result<()> {
        info!("Adding sudo access for {}", username);
        
        if self.dry_run {
            return Ok(());
        }

        let sudoers_path = self.root_dir.join("etc/sudoers.d").join(username);
        std::fs::create_dir_all(sudoers_path.parent().unwrap())?;
        
        let content = format!("{} ALL=(ALL) ALL\n", username);
        std::fs::write(&sudoers_path, content)?;

        // Validate sudoers file
        self.run_in_chroot(&["visudo", "-c", "-f", &sudoers_path.to_string_lossy()])?;

        Ok(())
    }

    /// Remove sudo access
    pub fn remove_sudo(&self, username: &str) -> Result<()> {
        info!("Removing sudo access for {}", username);
        
        if self.dry_run {
            return Ok(());
        }

        let sudoers_path = self.root_dir.join("etc/sudoers.d").join(username);
        if sudoers_path.exists() {
            std::fs::remove_file(sudoers_path)?;
        }

        Ok(())
    }

    /// Add SSH authorized key
    pub fn add_ssh_key(&self, username: &str, key: &str) -> Result<()> {
        info!("Adding SSH key for {}", username);
        
        if self.dry_run {
            return Ok(());
        }

        // Get user home directory
        let output = self.run_in_chroot(&["getent", "passwd", username])?;
        let home_dir = output.stdout.split(':').nth(5).unwrap_or("/home/").to_string();

        let ssh_dir = Path::new(&home_dir).join(".ssh");
        let auth_keys = ssh_dir.join("authorized_keys");

        // Create .ssh directory
        self.run_in_chroot(&["mkdir", "-p", &ssh_dir.to_string_lossy()])?;
        self.run_in_chroot(&["chmod", "700", &ssh_dir.to_string_lossy()])?;
        self.run_in_chroot(&["chown", &format!("{}:{}", username, username), &ssh_dir.to_string_lossy()])?;

        // Append key to authorized_keys
        let mut cmd = Command::new("chroot");
        cmd.arg(&self.root_dir);
        cmd.arg("sh");
        cmd.arg("-c");
        cmd.arg(&format!("echo '{}' >> '{}' && chmod 600 '{}' && chown {}:{} '{}'", 
            key, auth_keys.display(), auth_keys.display(), username, username, auth_keys.display()));

        let output = cmd.output()?;
        
        if !output.status.success() {
            return Err(InstallError::User(UserError::HomeDirFailed { 
                user: username.to_string(), 
                reason: "Failed to add SSH key".to_string() 
            }).into());
        }

        Ok(())
    }

    /// Configure root user
    pub fn configure_root(&self, config: &RootUserConfig) -> Result<()> {
        info!("Configuring root user");
        
        if self.dry_run {
            return Ok(());
        }

        // Set password
        if let Some(password) = &config.password {
            self.set_password("root", password)?;
        } else if config.lock {
            self.lock_user("root")?;
        }

        // Add SSH keys
        for key in &config.ssh_keys {
            self.add_ssh_key("root", key)?;
        }

        Ok(())
    }

    /// Validate username
    fn validate_username(&self, username: &str) -> Result<()> {
        if username.is_empty() {
            return Err(InstallError::User(UserError::InvalidUsername { 
                user: username.to_string(), 
                reason: "Username cannot be empty".to_string() 
            }).into());
        }

        if username.len() > 32 {
            return Err(InstallError::User(UserError::InvalidUsername { 
                user: username.to_string(), 
                reason: "Username too long (max 32 characters)".to_string() 
            }).into());
        }

        // Check valid characters
        if !username.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {
            return Err(InstallError::User(UserError::InvalidUsername { 
                user: username.to_string(), 
                reason: "Username can only contain lowercase letters, digits, underscore, and hyphen".to_string() 
            }).into());
        }

        // Must start with letter
        if !username.chars().next().unwrap().is_ascii_lowercase() {
            return Err(InstallError::User(UserError::InvalidUsername { 
                user: username.to_string(), 
                reason: "Username must start with a lowercase letter".to_string() 
            }).into());
        }

        // Reserved names
        let reserved = ["root", "daemon", "bin", "sys", "sync", "games", "man", "lp", "mail", "news", "uucp", "proxy", "www-data", "backup", "list", "irc", "gnats", "nobody", "systemd-timesync", "systemd-network", "systemd-resolve", "systemd-bus-proxy", "syslog", "_apt", "messagebus", "uuidd", "lightdm", "whoopsie", "avahi-autoipd", "avahi", "dnsmasq", "colord", "speech-dispatcher", "hplip", "kernoops", "pulse", "rtkit", "saned", "usbmux"];
        if reserved.contains(&username) {
            return Err(InstallError::User(UserError::InvalidUsername { 
                user: username.to_string(), 
                reason: "Username is reserved".to_string() 
            }).into());
        }

        Ok(())
    }

    /// Check if user exists
    fn user_exists(&self, username: &str) -> Result<bool> {
        let output = self.run_in_chroot(&["id", username])?;
        Ok(output.status == 0)
    }

    /// Check if group exists
    fn group_exists(&self, group: &str) -> Result<bool> {
        let output = self.run_in_chroot(&["getent", "group", group])?;
        Ok(output.status == 0)
    }

    /// Get default shell path
    pub fn get_shell_path(&self, shell: &str) -> Result<PathBuf> {
        let shells = ["/bin/sh", "/bin/bash", "/bin/zsh", "/bin/fish", "/usr/bin/sh", "/usr/bin/bash", "/usr/bin/zsh", "/usr/bin/fish"];
        
        for s in shells {
            if s.ends_with(shell) || s == shell {
                let path = self.root_dir.join(s.trim_start_matches('/'));
                if path.exists() {
                    return Ok(path);
                }
            }
        }

        Err(InstallError::User(UserError::ShellNotFound { shell: shell.to_string() }).into())
    }

    /// Setup default groups for user
    pub fn setup_default_groups(&self, username: &str) -> Result<()> {
        let default_groups = ["wheel", "audio", "video", "storage", "optical", "network", "lp", "scanner", "power", "input", "kvm", "render", "docker"];
        
        for group in default_groups {
            if self.group_exists(group)? {
                self.add_to_group(username, group)?;
            }
        }

        Ok(())
    }

    /// Run command in chroot
    fn run_in_chroot(&self, args: &[&str]) -> Result<CommandOutput> {
        let mut full_args = vec!["chroot".to_string(), self.root_dir.to_string_lossy().to_string()];
        full_args.extend(args.iter().map(|s| s.to_string()));

        debug!("Running in chroot: {}", full_args.join(" "));
        
        if self.dry_run {
            info!("DRY RUN (chroot): {}", full_args.join(" "));
            return Ok(CommandOutput::default());
        }

        let mut cmd = Command::new("chroot");
        cmd.arg(&self.root_dir);
        cmd.args(args);
        
        let output = cmd.output()
            .with_context(|| format!("Failed to execute chroot command"))?;

        Ok(CommandOutput {
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            status: output.status.code().unwrap_or(-1),
        })
    }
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
    fn test_validate_username() {
        let um = UserManager::new(true, PathBuf::from("/tmp"));
        assert!(um.validate_username("user").is_ok());
        assert!(um.validate_username("user123").is_ok());
        assert!(um.validate_username("user_name").is_ok());
        assert!(um.validate_username("user-name").is_ok());
        
        assert!(um.validate_username("").is_err());
        assert!(um.validate_username("User").is_err()); // uppercase
        assert!(um.validate_username("123user").is_err()); // starts with digit
        assert!(um.validate_username("user@name").is_err()); // invalid char
        assert!(um.validate_username("root").is_err()); // reserved
    }
}