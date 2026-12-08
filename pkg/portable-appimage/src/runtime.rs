//! AppImage runtime - executes AppImage packages.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::os::unix::process::CommandExt;
use portable_core::{Error, Result, SandboxProfile};
use tempfile::TempDir;
use tokio::process::Command as TokioCommand;

/// AppImage runtime
pub struct AppImageRuntime {
    path: PathBuf,
    sandbox_profile: Option<SandboxProfile>,
    env_vars: Vec<(String, String)>,
    mount_options: Vec<String>,
}

impl AppImageRuntime {
    pub fn new(path: &PathBuf) -> Result<Self> {
        if !path.exists() {
            return Err(Error::NotFound(format!("AppImage not found: {}", path.display())));
        }
        
        Ok(Self {
            path: path.clone(),
            sandbox_profile: None,
            env_vars: Vec::new(),
            mount_options: Vec::new(),
        })
    }

    pub fn with_sandbox(mut self, profile: SandboxProfile) -> Self {
        self.sandbox_profile = Some(profile);
        self
    }

    pub fn with_env(mut self, key: String, value: String) -> Self {
        self.env_vars.push((key, value));
        self
    }

    pub fn with_mount_option(mut self, option: String) -> Self {
        self.mount_options.push(option);
        self
    }

    /// Run the AppImage
    pub async fn run(&self, args: &[String]) -> Result<i32> {
        // Check if we can use FUSE mount
        if self.can_use_fuse() {
            self.run_fuse(args).await
        } else {
            self.run_extract(args).await
        }
    }

    /// Run using FUSE mount (preferred)
    async fn run_fuse(&self, args: &[String]) -> Result<i32> {
        let temp_dir = TempDir::new()?;
        let mount_point = temp_dir.path().join("mnt");
        std::fs::create_dir_all(&mount_point)?;

        // Mount AppImage
        let mut mount_cmd = Command::new("mount");
        mount_cmd.arg("-o").arg(format!("loop,ro,offset={}", self.get_squashfs_offset()?));
        mount_cmd.arg(&self.path).arg(&mount_point);
        
        let output = mount_cmd.output()
            .map_err(|e| Error::Internal(format!("Failed to mount AppImage: {}", e)))?;
        
        if !output.status.success() {
            return Err(Error::Internal(format!("Mount failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Run AppRun
        let apprun = mount_point.join("AppRun");
        let mut cmd = TokioCommand::new(&apprun);
        cmd.args(args);
        cmd.env("APPIMAGE", &self.path);
        cmd.env("APPDIR", &mount_point);
        
        for (k, v) in &self.env_vars {
            cmd.env(k, v);
        }

        // Apply sandbox if configured
        if let Some(profile) = &self.sandbox_profile {
            self.apply_sandbox(&mut cmd, profile)?;
        }

        let status = cmd.status().await
            .map_err(|e| Error::Internal(format!("Failed to run AppImage: {}", e)))?;

        // Unmount
        let _ = Command::new("umount").arg(&mount_point).output();

        Ok(status.code().unwrap_or(-1))
    }

    /// Run by extracting (fallback)
    async fn run_extract(&self, args: &[String]) -> Result<i32> {
        let temp_dir = TempDir::new()?;
        
        // Extract squashfs
        let mut extract_cmd = Command::new("unsquashfs");
        extract_cmd.arg("-d").arg(temp_dir.path()).arg(&self.path);
        
        let output = extract_cmd.output()
            .map_err(|e| Error::Internal(format!("Failed to extract AppImage: {}", e)))?;
        
        if !output.status.success() {
            return Err(Error::Internal(format!("Extraction failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Find and run AppRun
        let apprun = temp_dir.path().join("AppRun");
        if !apprun.exists() {
            // Look in squashfs-root
            let apprun = temp_dir.path().join("squashfs-root").join("AppRun");
            if !apprun.exists() {
                return Err(Error::NotFound("AppRun not found in AppImage".into()));
            }
        }

        let mut cmd = TokioCommand::new(&apprun);
        cmd.args(args);
        cmd.env("APPIMAGE", &self.path);
        cmd.env("APPDIR", temp_dir.path());
        
        for (k, v) in &self.env_vars {
            cmd.env(k, v);
        }

        if let Some(profile) = &self.sandbox_profile {
            self.apply_sandbox(&mut cmd, profile)?;
        }

        let status = cmd.status().await
            .map_err(|e| Error::Internal(format!("Failed to run AppImage: {}", e)))?;

        Ok(status.code().unwrap_or(-1))
    }

    /// Get squashfs offset
    fn get_squashfs_offset(&self) -> Result<u64> {
        let mut file = std::fs::File::open(&self.path)?;
        let mut buffer = [0u8; 4096];
        let mut offset = 0;
        
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 { break; }
            
            for i in 0..n.saturating_sub(3) {
                if &buffer[i..i+4] == b"hsqs" || &buffer[i..i+4] == b"sqsh" {
                    return Ok(offset + i as u64);
                }
            }
            offset += n as u64;
        }
        
        Err(Error::invalid_format("No squashfs found"))
    }

    /// Check if FUSE is available
    fn can_use_fuse(&self) -> bool {
        // Check if /dev/fuse exists and we can mount
        Path::new("/dev/fuse").exists() && 
        Command::new("mount").arg("--help").output().is_ok()
    }

    /// Apply sandbox profile to command
    fn apply_sandbox(&self, cmd: &mut TokioCommand, profile: &SandboxProfile) -> Result<()> {
        // Apply Landlock rules if available
        #[cfg(target_os = "linux")]
        {
            // Would use landlock crate to restrict filesystem access
        }
        
        // Apply seccomp if available
        #[cfg(target_os = "linux")]
        {
            // Would use seccomp crate to restrict syscalls
        }
        
        // Set environment variables for sandbox
        if let Some(network) = profile.network.as_restricted() {
            if !network.allow_localhost {
                cmd.env("PORTABLE_NETWORK_DENY", "1");
            }
        }
        
        Ok(())
    }

    /// Run with bubblewrap (Flatpak-style)
    pub async fn run_bwrap(&self, args: &[String]) -> Result<i32> {
        if !which("bwrap") {
            return Err(Error::Unsupported("bwrap not found".into()));
        }

        let temp_dir = TempDir::new()?;
        let mount_point = temp_dir.path().join("mnt");
        std::fs::create_dir_all(&mount_point)?;

        // Mount AppImage
        let offset = self.get_squashfs_offset()?;
        let mut mount_cmd = Command::new("mount");
        mount_cmd.arg("-o").arg(format!("loop,ro,offset={}", offset));
        mount_cmd.arg(&self.path).arg(&mount_point);
        mount_cmd.output()?;

        // Build bwrap command
        let mut bwrap_cmd = TokioCommand::new("bwrap");
        
        // Basic namespaces
        bwrap_cmd.arg("--unshare-all");
        bwrap_cmd.arg("--share-net"); // Allow network by default
        bwrap_cmd.arg("--die-with-parent");
        
        // Bind mount AppImage contents
        bwrap_cmd.arg("--ro-bind").arg(&mount_point).arg("/app");
        bwrap_cmd.arg("--bind").arg("/tmp").arg("/tmp");
        bwrap_cmd.arg("--bind").arg("/var/tmp").arg("/var/tmp");
        
        // Bind home for config
        if let Some(home) = dirs::home_dir() {
            bwrap_cmd.arg("--bind").arg(home.join(".config")).arg("/home/user/.config");
        }
        
        // Run AppRun inside sandbox
        bwrap_cmd.arg("--").arg("/app/AppRun");
        bwrap_cmd.args(args);
        
        for (k, v) in &self.env_vars {
            bwrap_cmd.env(k, v);
        }
        bwrap_cmd.env("APPIMAGE", &self.path);
        bwrap_cmd.env("APPDIR", "/app");

        let status = bwrap_cmd.status().await?;
        
        let _ = Command::new("umount").arg(&mount_point).output();
        
        Ok(status.code().unwrap_or(-1))
    }
}

fn which(cmd: &str) -> bool {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths).find_map(|dir| {
            let path = dir.join(cmd);
            if path.is_file() {
                Some(path)
            } else {
                None
            }
        })
    }).is_some()
}