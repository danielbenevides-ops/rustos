//! Snap runtime - executes Snap applications using Landlock + seccomp confinement.

use std::path::{Path, PathBuf};
use std::process::Command;
use portable_core::{Error, Result, SandboxProfile, SandboxInstance};
use tokio::process::Command as TokioCommand;

/// Snap runtime
pub struct SnapRuntime {
    snap_name: String,
    app_name: Option<String>,
    installation: SnapInstallation,
    confinement_profile: Option<SandboxProfile>,
    env_vars: Vec<(String, String)>,
    extra_args: Vec<String>,
}

impl SnapRuntime {
    pub fn new(snap_name: &str) -> Result<Self> {
        let installation = SnapInstallation::detect()?;

        Ok(Self {
            snap_name: snap_name.to_string(),
            app_name: None,
            installation,
            confinement_profile: None,
            env_vars: Vec::new(),
            extra_args: Vec::new(),
        })
    }

    pub fn with_app(mut self, app_name: &str) -> Self {
        self.app_name = Some(app_name.to_string());
        self
    }

    pub fn with_confinement(mut self, profile: SandboxProfile) -> Self {
        self.confinement_profile = Some(profile);
        self
    }

    pub fn with_env(mut self, key: String, value: String) -> Self {
        self.env_vars.push((key, value));
        self
    }

    pub fn with_arg(mut self, arg: String) -> Self {
        self.extra_args.push(arg);
        self
    }

    /// Run the Snap application
    pub async fn run(&self, args: &[String]) -> Result<i32> {
        let app_name = self.app_name.as_deref().unwrap_or(&self.snap_name);
        let app_path = self.find_app(app_name)?;

        // Apply confinement profile if provided
        let sandbox_instance = if let Some(profile) = &self.confinement_profile {
            Some(profile.apply()?)
        } else {
            None
        };

        // Build command with confinement
        let mut cmd = TokioCommand::new(&app_path);

        // Add extra args
        for arg in &self.extra_args {
            cmd.arg(arg);
        }

        // Add user args
        for arg in args {
            cmd.arg(arg);
        }

        // Environment variables
        for (k, v) in &self.env_vars {
            cmd.env(k, v);
        }
        cmd.env("SNAP_NAME", &self.snap_name);
        cmd.env("SNAP_INSTANCE_NAME", app_name);

        let status = cmd.status().await
            .map_err(|e| Error::Internal(format!("Failed to run Snap: {}", e)))?;

        Ok(status.code().unwrap_or(-1))
    }

    /// Run with custom command
    pub async fn run_command(&self, command: &str, args: &[String]) -> Result<i32> {
        let app_path = self.find_app(command)?;

        let mut cmd = TokioCommand::new(&app_path);

        for arg in args {
            cmd.arg(arg);
        }

        for (k, v) in &self.env_vars {
            cmd.env(k, v);
        }

        let status = cmd.status().await?;
        Ok(status.code().unwrap_or(-1))
    }

    /// Find app executable in snap installation
    fn find_app(&self, app_name: &str) -> Result<PathBuf> {
        // Check user installation
        let user_path = dirs::data_dir()
            .ok_or_else(|| Error::Internal("No data directory".into()))?
            .join("snap")
            .join(&self.snap_name)
            .join("current")
            .join("bin")
            .join(app_name);

        if user_path.exists() {
            return Ok(user_path);
        }

        // Check system installation
        let system_path = PathBuf::from("/snap")
            .join(&self.snap_name)
            .join("current")
            .join("bin")
            .join(app_name);

        if system_path.exists() {
            return Ok(system_path);
        }

        // Check custom installations
        for path in &self.installation.custom_paths {
            let app_path = path.join(&self.snap_name).join("current").join("bin").join(app_name);
            if app_path.exists() {
                return Ok(app_path);
            }
        }

        Err(Error::NotFound(format!("Snap app not found: {} ({})", self.snap_name, app_name)))
    }

    /// Get confinement profile for this snap
    pub fn confinement_profile(&self) -> Option<&SandboxProfile> {
        self.confinement_profile.as_ref()
    }

    /// Generate and apply confinement from snap metadata
    pub async fn apply_confinement(&mut self) -> Result<SandboxInstance> {
        // Read snap metadata to get confinement profile
        let metadata = self.read_snap_metadata()?;
        let profile = self.generate_confinement_profile(&metadata)?;
        
        let instance = profile.apply()?;
        self.confinement_profile = Some(profile);
        Ok(instance)
    }

    fn read_snap_metadata(&self) -> Result<crate::SnapMetadata> {
        // Read from snap installation
        let snap_dir = self.find_snap_dir()?;
        let snap_yaml = snap_dir.join("meta/snap.yaml");
        
        let content = std::fs::read_to_string(&snap_yaml)?;
        serde_yaml::from_str(&content)
            .map_err(|e| Error::Serialization(e.into()))
    }

    fn find_snap_dir(&self) -> Result<PathBuf> {
        // Check user installation
        let user_path = dirs::data_dir()
            .ok_or_else(|| Error::Internal("No data directory".into()))?
            .join("snap")
            .join(&self.snap_name)
            .join("current");

        if user_path.exists() {
            return Ok(user_path);
        }

        // Check system installation
        let system_path = PathBuf::from("/snap")
            .join(&self.snap_name)
            .join("current");

        if system_path.exists() {
            return Ok(system_path);
        }

        for path in &self.installation.custom_paths {
            let snap_path = path.join(&self.snap_name).join("current");
            if snap_path.exists() {
                return Ok(snap_path);
            }
        }

        Err(Error::NotFound(format!("Snap not found: {}", self.snap_name)))
    }

    fn generate_confinement_profile(&self, metadata: &crate::SnapMetadata) -> Result<SandboxProfile> {
        let mut profile = SandboxProfile::standard(format!("{}-confinement", self.snap_name));

        // Set confinement mode
        match metadata.confinement {
            crate::ConfinementMode::Strict => {
                profile.network = portable_core::NetworkAccess::restricted();
                profile.filesystem = portable_core::FilesystemAccess::standard();
                profile.seccomp = portable_core::SeccompProfile::standard();
                profile.landlock = portable_core::LandlockProfile::standard();
            }
            crate::ConfinementMode::Classic => {
                profile.network = portable_core::NetworkAccess::unrestricted();
                profile.filesystem = portable_core::FilesystemAccess::unrestricted();
                profile.seccomp = portable_core::SeccompProfile::permissive();
                profile.landlock = portable_core::LandlockProfile::permissive();
            }
            crate::ConfinementMode::Devmode => {
                profile.network = portable_core::NetworkAccess::unrestricted();
                profile.filesystem = portable_core::FilesystemAccess::unrestricted();
                profile.seccomp = portable_core::SeccompProfile::permissive();
                profile.landlock = portable_core::LandlockProfile::permissive();
            }
        }

        // Add plugs as allowed accesses
        for plug in &metadata.plugs {
            match plug.interface.as_str() {
                "network" => {
                    profile.network = portable_core::NetworkAccess::unrestricted();
                }
                "home" => {
                    if let Some(home) = dirs::home_dir() {
                        profile.filesystem = profile.filesystem.merge(&portable_core::FilesystemAccess::read_write(
                            vec![home.clone()],
                            vec![home.join(".config"), home.join(".local/share")],
                        ));
                    }
                }
                "x11" | "wayland" => {
                    // Allow X11/Wayland socket access
                    profile.ipc = portable_core::IpcAccess::standard();
                }
                "removable-media" => {
                    if let Some(media) = dirs::data_dir() {
                        profile.filesystem = profile.filesystem.merge(&portable_core::FilesystemAccess::read_write(
                            vec![media.join("media")],
                            vec![],
                        ));
                    }
                }
                _ => {}
            }
        }

        Ok(profile)
    }
}

/// Snap installation info
#[derive(Debug, Clone)]
pub struct SnapInstallation {
    pub system_path: PathBuf,
    pub user_path: PathBuf,
    pub custom_paths: Vec<PathBuf>,
}

impl SnapInstallation {
    fn detect() -> Result<Self> {
        let system_path = PathBuf::from("/snap");
        let user_path = dirs::data_dir()
            .ok_or_else(|| Error::Internal("No data directory".into()))?
            .join("snap");

        Ok(Self {
            system_path,
            user_path,
            custom_paths: Vec::new(),
        })
    }

    pub fn list_installed(&self) -> Result<Vec<String>> {
        let mut snaps = Vec::new();

        // System snaps
        if self.system_path.exists() {
            for entry in std::fs::read_dir(&self.system_path)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    snaps.push(entry.file_name().to_string_lossy().to_string());
                }
            }
        }

        // User snaps
        if self.user_path.exists() {
            for entry in std::fs::read_dir(&self.user_path)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    snaps.push(entry.file_name().to_string_lossy().to_string());
                }
            }
        }

        snaps.sort();
        snaps.dedup();
        Ok(snaps)
    }
}