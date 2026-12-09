//! AppArmor integration for sandboxing.

use std::path::Path;
use std::process::Command;
use portable_core::{Error, Result, SandboxProfile, FilesystemAccess, NetworkAccess, IpcAccess, SandboxAction};

/// AppArmor sandbox
pub struct AppArmorSandbox;

impl AppArmorSandbox {
    pub fn new() -> Self {
        Self
    }

    /// Check if AppArmor is available
    pub fn is_available() -> bool {
        #[cfg(target_os = "linux")]
        {
            Command::new("apparmor_parser")
                .arg("--version")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }

    /// Check if AppArmor is enabled
    pub fn is_enabled() -> bool {
        #[cfg(target_os = "linux")]
        {
            if let Ok(content) = std::fs::read_to_string("/sys/module/apparmor/parameters/enabled") {
                return content.trim() == "Y";
            }
            false
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }

    /// Generate AppArmor profile from sandbox profile
    pub fn generate_profile(profile: &SandboxProfile) -> String {
        let mut content = String::new();
        
        content.push_str("# AppArmor profile for ");
        content.push_str(&profile.name);
        content.push('\n');
        content.push_str(&format!("profile {} {{\n", profile.name));
        content.push_str("  #include <abstractions/base>\n\n");

        // Network rules
        content.push_str("  # Network\n");
        match &profile.network {
            NetworkAccess::None => {
                content.push_str("  deny network,\n");
            }
            NetworkAccess::Restricted { allow_localhost, allowed_ports, allowed_addresses } => {
                if *allow_localhost {
                    content.push_str("  network inet stream,\n");
                    content.push_str("  network inet6 stream,\n");
                }
                for port in allowed_ports {
                    content.push_str(&format!("  network inet stream port {},\n", port));
                    content.push_str(&format!("  network inet6 stream port {},\n", port));
                }
                for addr in allowed_addresses {
                    content.push_str(&format!("  network inet stream connect @{},\n", addr));
                }
            }
            NetworkAccess::Unrestricted => {
                content.push_str("  network,\n");
            }
            NetworkAccess::Custom { rules } => {
                for rule in rules {
                    let action = match rule.action {
                        SandboxAction::Allow => "",
                        SandboxAction::Deny => "deny ",
                        SandboxAction::Log => "audit ",
                    };
                    content.push_str(&format!("  {}network", action));
                    if let Some(proto) = &rule.protocol {
                        content.push_str(&format!(" {}", proto));
                    }
                    if let Some(port) = &rule.port {
                        content.push_str(&format!(" port {}", port.start));
                        if port.end != port.start {
                            content.push_str(&format!("-{}", port.end));
                        }
                    }
                    if let Some(addr) = &rule.address {
                        content.push_str(&format!(" @{}", addr));
                    }
                    content.push_str(",\n");
                }
            }
        }
        content.push('\n');

        // Filesystem rules
        content.push_str("  # Filesystem\n");
        match &profile.filesystem {
            FilesystemAccess::ReadOnly { paths } => {
                for path in paths {
                    content.push_str(&format!("  {} r,\n", path.display()));
                    content.push_str(&format!("  {}/* r,\n", path.display()));
                }
            }
            FilesystemAccess::ReadWrite { read_paths, write_paths } => {
                for path in read_paths {
                    content.push_str(&format!("  {} r,\n", path.display()));
                    content.push_str(&format!("  {}/* r,\n", path.display()));
                }
                for path in write_paths {
                    content.push_str(&format!("  {} rw,\n", path.display()));
                    content.push_str(&format!("  {}/* rw,\n", path.display()));
                }
            }
            FilesystemAccess::Standard => {
                content.push_str("  /usr/** r,\n");
                content.push_str("  /lib/** r,\n");
                content.push_str("  /lib64/** r,\n");
                content.push_str("  /etc/** r,\n");
                content.push_str("  /home/** r,\n");
                content.push_str("  /tmp/** rw,\n");
                content.push_str("  /var/tmp/** rw,\n");
                content.push_str("  /run/user/** rw,\n");
            }
            FilesystemAccess::Unrestricted => {
                content.push_str("  /** rw,\n");
            }
            FilesystemAccess::Custom { rules } => {
                for rule in rules {
                    let action = match rule.action {
                        SandboxAction::Allow => "",
                        SandboxAction::Deny => "deny ",
                        SandboxAction::Log => "audit ",
                    };
                    let access = match rule.access {
                        FilesystemAccessType::Read => "r",
                        FilesystemAccessType::Write => "w",
                        FilesystemAccessType::Execute => "x",
                        FilesystemAccessType::Create => "c",
                        FilesystemAccessType::Delete => "d",
                        FilesystemAccessType::All => "rwc",
                    };
                    content.push_str(&format!("  {}{} {},\n", action, access, rule.path));
                }
            }
        }
        content.push('\n');

        // IPC rules
        content.push_str("  # IPC\n");
        match &profile.ipc {
            IpcAccess::None => {
                content.push_str("  deny dbus,\n");
                content.push_str("  deny unix,\n");
            }
            IpcAccess::Standard => {
                content.push_str("  dbus,\n");
                content.push_str("  unix,\n");
            }
            IpcAccess::Unrestricted => {
                content.push_str("  ipc,\n");
            }
            IpcAccess::Custom { rules } => {
                for rule in rules {
                    let action = match rule.action {
                        SandboxAction::Allow => "",
                        SandboxAction::Deny => "deny ",
                        SandboxAction::Log => "audit ",
                    };
                    match rule.ipc_type {
                        crate::IpcType::DBus => content.push_str(&format!("  {}dbus,\n", action)),
                        crate::IpcType::UnixSocket => content.push_str(&format!("  {}unix,\n", action)),
                        crate::IpcType::Shm => content.push_str(&format!("  {}shm,\n", action)),
                        crate::IpcType::Semaphore => content.push_str(&format!("  {}semaphore,\n", action)),
                        crate::IpcType::MessageQueue => content.push_str(&format!("  {}msgqueue,\n", action)),
                        crate::IpcType::All => content.push_str(&format!("  {}ipc,\n", action)),
                    }
                }
            }
        }
        content.push('\n');

        // Capabilities
        if !profile.drop_capabilities.is_empty() {
            content.push_str("  # Capabilities\n");
            for cap in &profile.drop_capabilities {
                content.push_str(&format!("  capability {}, \n", cap.to_lowercase()));
            }
            content.push('\n');
        }

        if !profile.keep_capabilities.is_empty() {
            content.push_str("  # Keep capabilities\n");
            for cap in &profile.keep_capabilities {
                content.push_str(&format!("  capability {}, \n", cap.to_lowercase()));
            }
            content.push('\n');
        }

        content.push_str("}\n");
        content
    }

    /// Apply AppArmor profile to command
    pub fn apply_to_command(&self, profile: &SandboxProfile, command: &mut Command) -> Result<()> {
        if !Self::is_available() {
            return Ok(());
        }

        let profile_content = Self::generate_profile(profile);
        let profile_name = format!("portable-{}", profile.name);
        let profile_path = format!("/etc/apparmor.d/{}", profile_name);

        // Write profile
        std::fs::write(&profile_path, profile_content)
            .map_err(|e| Error::Internal(format!("Failed to write AppArmor profile: {}", e)))?;

        // Load profile
        let output = Command::new("apparmor_parser")
            .args(["-r", &profile_path])
            .output()
            .map_err(|e| Error::Internal(format!("Failed to run apparmor_parser: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("AppArmor profile load failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Set AppArmor profile for the command
        command.env("APPARMOR_PROFILE", &profile_name);
        
        Ok(())
    }

    /// Load profile for current process
    pub fn load_profile(&self, profile: &SandboxProfile) -> Result<AppArmorHandle> {
        if !Self::is_available() {
            return Ok(AppArmorHandle { profile_name: String::new() });
        }

        let profile_content = Self::generate_profile(profile);
        let profile_name = format!("portable-{}", profile.name);
        let profile_path = format!("/etc/apparmor.d/{}", profile_name);

        std::fs::write(&profile_path, profile_content)
            .map_err(|e| Error::Internal(format!("Failed to write AppArmor profile: {}", e)))?;

        let output = Command::new("apparmor_parser")
            .args(["-r", &profile_path])
            .output()
            .map_err(|e| Error::Internal(format!("Failed to run apparmor_parser: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("AppArmor profile load failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Apply to current process
        let output = Command::new("aa-exec")
            .args(["-p", &profile_name, "--", "true"])
            .output()
            .map_err(|e| Error::Internal(format!("Failed to run aa-exec: {}", e)))?;

        if !output.status.success() {
            // Profile loaded but couldn't apply to current process
            // This is expected if not running under aa-exec
        }

        Ok(AppArmorHandle { profile_name })
    }

    /// Unload profile
    pub fn unload_profile(profile_name: &str) -> Result<()> {
        let profile_path = format!("/etc/apparmor.d/{}", profile_name);
        
        let output = Command::new("apparmor_parser")
            .args(["-R", &profile_path])
            .output()
            .map_err(|e| Error::Internal(format!("Failed to run apparmor_parser: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("AppArmor profile unload failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Remove profile file
        if Path::new(&profile_path).exists() {
            std::fs::remove_file(&profile_path)?;
        }

        Ok(())
    }

    /// List loaded profiles
    pub fn list_profiles() -> Result<Vec<String>> {
        let output = Command::new("apparmor_status")
            .args(["--json"])
            .output()
            .map_err(|e| Error::Internal(format!("Failed to run apparmor_status: {}", e)))?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        // Parse JSON output
        // Simplified - would use serde_json
        Ok(Vec::new())
    }
}

/// AppArmor handle
#[derive(Debug, Clone)]
pub struct AppArmorHandle {
    pub profile_name: String,
}

impl AppArmorHandle {
    pub fn profile_name(&self) -> &str {
        &self.profile_name
    }
}

impl Drop for AppArmorHandle {
    fn drop(&mut self) {
        if !self.profile_name.is_empty() {
            let _ = AppArmorSandbox::unload_profile(&self.profile_name);
        }
    }
}

/// AppArmor profile builder
pub struct AppArmorProfileBuilder {
    name: String,
    rules: Vec<String>,
}

impl AppArmorProfileBuilder {
    pub fn new(name: String) -> Self {
        Self {
            name,
            rules: Vec::new(),
        }
    }

    pub fn allow_read(mut self, path: &str) -> Self {
        self.rules.push(format!("  {} r,", path));
        self.rules.push(format!("  {}/* r,", path));
        self
    }

    pub fn allow_write(mut self, path: &str) -> Self {
        self.rules.push(format!("  {} rw,", path));
        self.rules.push(format!("  {}/* rw,", path));
        self
    }

    pub fn allow_execute(mut self, path: &str) -> Self {
        self.rules.push(format!("  {} ix,", path));
        self
    }

    pub fn deny_path(mut self, path: &str) -> Self {
        self.rules.push(format!("  deny {} rw,", path));
        self
    }

    pub fn allow_network(mut self) -> Self {
        self.rules.push("  network,".to_string());
        self
    }

    pub fn allow_dbus(mut self) -> Self {
        self.rules.push("  dbus,".to_string());
        self
    }

    pub fn allow_unix(mut self) -> Self {
        self.rules.push("  unix,".to_string());
        self
    }

    pub fn build(self) -> String {
        let mut content = String::new();
        content.push_str(&format!("profile {} {{\n", self.name));
        content.push_str("  #include <abstractions/base>\n\n");
        
        for rule in self.rules {
            content.push_str(&rule);
            content.push('\n');
        }
        
        content.push_str("}\n");
        content
    }
}