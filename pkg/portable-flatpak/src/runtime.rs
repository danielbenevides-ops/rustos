//! Flatpak runtime - executes Flatpak applications using bubblewrap.

use std::path::{Path, PathBuf};
use std::process::Command;
use portable_core::{Error, Result, SandboxProfile};
use tokio::process::Command as TokioCommand;

/// Flatpak runtime
pub struct FlatpakRuntime {
    app_id: String,
    branch: Option<String>,
    installation: FlatpakInstallation,
    sandbox_profile: Option<SandboxProfile>,
    env_vars: Vec<(String, String)>,
    bwrap_args: Vec<String>,
}

impl FlatpakRuntime {
    pub fn new(app_id: &str, branch: Option<&str>) -> Result<Self> {
        let installation = FlatpakInstallation::detect()?;
        
        Ok(Self {
            app_id: app_id.to_string(),
            branch: branch.map(|s| s.to_string()),
            installation,
            sandbox_profile: None,
            env_vars: Vec::new(),
            bwrap_args: Vec::new(),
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

    pub fn with_bwrap_arg(mut self, arg: String) -> Self {
        self.bwrap_args.push(arg);
        self
    }

    /// Run the Flatpak application
    pub async fn run(&self, args: &[String]) -> Result<i32> {
        // Find the app installation
        let app_path = self.find_app()?;
        
        // Build bwrap command
        let mut cmd = TokioCommand::new("bwrap");
        
        // Basic sandbox setup
        cmd.arg("--unshare-all");
        cmd.arg("--share-net");
        cmd.arg("--die-with-parent");
        cmd.arg("--new-session");
        
        // Bind mounts
        cmd.arg("--ro-bind").arg(&app_path).arg("/app");
        cmd.arg("--bind").arg("/tmp").arg("/tmp");
        cmd.arg("--bind").arg("/var/tmp").arg("/var/tmp");
        
        // Runtime bind mounts
        for runtime_path in &self.installation.runtime_paths {
            cmd.arg("--ro-bind").arg(runtime_path).arg(runtime_path);
        }
        
        // Host directories
        cmd.arg("--ro-bind").arg("/usr").arg("/usr");
        cmd.arg("--ro-bind").arg("/lib").arg("/lib");
        cmd.arg("--ro-bind").arg("/lib64").arg("/lib64");
        cmd.arg("--ro-bind").arg("/etc").arg("/etc");
        
        // Home directory for config
        if let Some(home) = dirs::home_dir() {
            cmd.arg("--bind").arg(home.join(".config")).arg("/home/user/.config");
            cmd.arg("--bind").arg(home.join(".local/share")).arg("/home/user/.local/share");
        }
        
        // X11/Wayland
        if let Ok(display) = std::env::var("DISPLAY") {
            cmd.arg("--setenv").arg("DISPLAY").arg(&display);
        }
        if let Ok(wayland) = std::env::var("WAYLAND_DISPLAY") {
            cmd.arg("--setenv").arg("WAYLAND_DISPLAY").arg(&wayland);
            if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
                cmd.arg("--bind").arg(format!("{}/{}", xdg, wayland)).arg(format!("{}/{}", xdg, wayland));
            }
        }
        
        // D-Bus
        if let Ok(bus) = std::env::var("DBUS_SESSION_BUS_ADDRESS") {
            cmd.arg("--setenv").arg("DBUS_SESSION_BUS_ADDRESS").arg(&bus);
        }
        
        // Custom bwrap args
        for arg in &self.bwrap_args {
            cmd.arg(arg);
        }
        
        // Environment variables
        for (k, v) in &self.env_vars {
            cmd.env(k, v);
        }
        cmd.env("FLATPAK_ID", &self.app_id);
        if let Some(branch) = &self.branch {
            cmd.env("FLATPAK_BRANCH", branch);
        }
        
        // Run the app
        cmd.arg("--").arg("/app/bin/app").args(args);
        
        let status = cmd.status().await
            .map_err(|e| Error::Internal(format!("Failed to run Flatpak: {}", e)))?;
        
        Ok(status.code().unwrap_or(-1))
    }

    /// Find app installation path
    fn find_app(&self) -> Result<PathBuf> {
        // Check user installation
        let user_path = dirs::data_dir()
            .ok_or_else(|| Error::Internal("No data directory".into()))?
            .join("flatpak/app")
            .join(&self.app_id)
            .join(self.branch.as_deref().unwrap_or("stable"))
            .join("active/files");
        
        if user_path.exists() {
            return Ok(user_path);
        }
        
        // Check system installation
        let system_path = PathBuf::from("/var/lib/flatpak/app")
            .join(&self.app_id)
            .join(self.branch.as_deref().unwrap_or("stable"))
            .join("active/files");
        
        if system_path.exists() {
            return Ok(system_path);
        }
        
        // Check custom installations
        for path in &self.installation.custom_paths {
            let app_path = path.join("app").join(&self.app_id).join(self.branch.as_deref().unwrap_or("stable")).join("active/files");
            if app_path.exists() {
                return Ok(app_path);
            }
        }
        
        Err(Error::NotFound(format!("Flatpak app not found: {}", self.app_id)))
    }

    /// Run with custom command
    pub async fn run_command(&self, command: &str, args: &[String]) -> Result<i32> {
        let app_path = self.find_app()?;
        
        let mut cmd = TokioCommand::new("bwrap");
        cmd.arg("--unshare-all")
            .arg("--share-net")
            .arg("--die-with-parent")
            .arg("--new-session")
            .arg("--ro-bind").arg(&app_path).arg("/app")
            .arg("--bind").arg("/tmp").arg("/tmp")
            .arg("--bind").arg("/var/tmp").arg("/var/tmp");
        
        for runtime_path in &self.installation.runtime_paths {
            cmd.arg("--ro-bind").arg(runtime_path).arg(runtime_path);
        }
        
        cmd.arg("--ro-bind").arg("/usr").arg("/usr")
            .arg("--ro-bind").arg("/lib").arg("/lib")
            .arg("--ro-bind").arg("/lib64").arg("/lib64")
            .arg("--ro-bind").arg("/etc").arg("/etc");
        
        for arg in &self.bwrap_args {
            cmd.arg(arg);
        }
        
        for (k, v) in &self.env_vars {
            cmd.env(k, v);
        }
        
        cmd.arg("--").arg(command).args(args);
        
        let status = cmd.status().await?;
        Ok(status.code().unwrap_or(-1))
    }
}

/// Flatpak installation info
#[derive(Debug, Clone)]
pub struct FlatpakInstallation {
    pub system_path: PathBuf,
    pub user_path: PathBuf,
    pub runtime_paths: Vec<PathBuf>,
    pub custom_paths: Vec<PathBuf>,
}

impl FlatpakInstallation {
    fn detect() -> Result<Self> {
        let system_path = PathBuf::from("/var/lib/flatpak");
        let user_path = dirs::data_dir()
            .ok_or_else(|| Error::Internal("No data directory".into()))?
            .join("flatpak");
        
        let mut runtime_paths = Vec::new();
        
        // System runtimes
        let system_runtime = system_path.join("runtime");
        if system_runtime.exists() {
            runtime_paths.push(system_runtime);
        }
        
        // User runtimes
        let user_runtime = user_path.join("runtime");
        if user_runtime.exists() {
            runtime_paths.push(user_runtime);
        }
        
        // Check FLATPAK_RUNTIME_PATH
        if let Ok(paths) = std::env::var("FLATPAK_RUNTIME_PATH") {
            for path in std::env::split_paths(&paths) {
                if path.exists() {
                    runtime_paths.push(path);
                }
            }
        }
        
        Ok(Self {
            system_path,
            user_path,
            runtime_paths,
            custom_paths: Vec::new(),
        })
    }
}