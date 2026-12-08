//! Flatpak manifest (similar to flatpak-builder manifest).

use std::collections::HashMap;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use portable_core::{Error, Result, Architecture};

/// Flatpak manifest
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlatpakManifest {
    /// Application ID (e.g., "org.example.App")
    pub app_id: String,
    /// Runtime to use (e.g., "org.freedesktop.Platform")
    pub runtime: String,
    /// Runtime version (e.g., "23.08")
    pub runtime_version: String,
    /// SDK to use for building (e.g., "org.freedesktop.Sdk")
    pub sdk: Option<String>,
    /// SDK version
    pub sdk_version: Option<String>,
    /// Command to run
    pub command: String,
    /// Finish args (sandbox permissions)
    pub finish_args: Vec<String>,
    /// Modules to build
    pub modules: Vec<Module>,
    /// Build options
    pub build_options: BuildOptions,
    /// Cleanup patterns
    pub cleanup: Vec<String>,
    /// Base extension
    pub base: Option<String>,
    /// Base version
    pub base_version: Option<String>,
}

impl FlatpakManifest {
    pub fn new(app_id: String, runtime: String, runtime_version: String, command: String) -> Self {
        Self {
            app_id,
            runtime,
            runtime_version,
            sdk: None,
            sdk_version: None,
            command,
            finish_args: Vec::new(),
            modules: Vec::new(),
            build_options: BuildOptions::default(),
            cleanup: Vec::new(),
            base: None,
            base_version: None,
        }
    }

    pub fn with_sdk(mut self, sdk: String, version: String) -> Self {
        self.sdk = Some(sdk);
        self.sdk_version = Some(version);
        self
    }

    pub fn add_finish_arg(&mut self, arg: String) {
        self.finish_args.push(arg);
    }

    pub fn add_module(&mut self, module: Module) {
        self.modules.push(module);
    }

    pub fn set_build_options(&mut self, options: BuildOptions) {
        self.build_options = options;
    }

    /// Generate manifest JSON
    pub fn to_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self)
            .map_err(|e| Error::Serialization(e))
    }

    /// Load from JSON file
    pub fn from_json_file(path: &PathBuf) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        serde_json::from_str(&content)
            .map_err(|e| Error::Serialization(e))
    }
}

/// Build module
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Module {
    /// Module name
    pub name: String,
    /// Build system (simple, cmake, meson, qmake, autotools, etc.)
    pub buildsystem: BuildSystem,
    /// Build commands
    pub build_commands: Vec<String>,
    /// Build options
    pub build_options: BuildOptions,
    /// Sources
    pub sources: Vec<Source>,
    /// Dependencies
    pub dependencies: Vec<String>,
    /// Cleanup
    pub cleanup: Vec<String>,
    /// Config options (for autotools/meson)
    pub config_opts: Vec<String>,
    /// Make args
    pub make_args: Vec<String>,
    /// Install dir
    pub install_dir: Option<String>,
}

/// Build system
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BuildSystem {
    Simple,
    Cmake,
    Meson,
    Qmake,
    Autotools,
    Cargo,
    Go,
    Python,
    Node,
    Custom,
}

/// Source
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Source {
    /// Git repository
    Git {
        url: String,
        commit: Option<String>,
        tag: Option<String>,
        branch: Option<String>,
        depth: Option<u32>,
    },
    /// Archive (tar, zip)
    Archive {
        url: String,
        sha256: String,
        filename: Option<String>,
        strip_components: Option<u32>,
    },
    /// Directory
    Dir {
        path: String,
    },
    /// File
    File {
        path: String,
    },
    /// Patch
    Patch {
        path: String,
    },
    /// Shell commands
    Shell {
        commands: Vec<String>,
    },
}

/// Build options
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildOptions {
    /// Environment variables
    pub env: HashMap<String, String>,
    /// Build args
    pub build_args: Vec<String>,
    /// Make args
    pub make_args: Vec<String>,
    /// Config options
    pub config_opts: Vec<String>,
    /// Install args
    pub install_args: Vec<String>,
    /// No parallel make
    pub no_parallel_make: bool,
    /// Append to PATH
    pub append_path: Option<String>,
    /// Prepend to PATH
    pub prepend_path: Option<String>,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            env: HashMap::new(),
            build_args: Vec::new(),
            make_args: Vec::new(),
            config_opts: Vec::new(),
            install_args: Vec::new(),
            no_parallel_make: false,
            append_path: None,
            prepend_path: None,
        }
    }
}

/// Flatpak metadata (in .flatpak-info)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlatpakInfo {
    pub app_id: String,
    pub ref: String,
    pub arch: String,
    pub branch: String,
    pub commit: String,
    pub version: String,
    pub origin: String,
    pub installed_size: u64,
    pub runtime: String,
    pub runtime_version: String,
    pub sdk: Option<String>,
    pub sdk_version: Option<String>,
    pub command: String,
    pub finish_args: Vec<String>,
    pub permissions: Permissions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Permissions {
    pub filesystems: Vec<String>,
    pub devices: Vec<String>,
    pub sockets: Vec<String>,
    pub bus: Vec<String>,
    pub system_bus: Vec<String>,
    pub session_bus: Vec<String>,
    pub environment: HashMap<String, String>,
    pub persistent: Vec<String>,
}

impl FlatpakInfo {
    pub fn from_manifest(manifest: &FlatpakManifest, commit: String, installed_size: u64) -> Self {
        Self {
            app_id: manifest.app_id.clone(),
            ref: format!("app/{}/{}/{}", manifest.app_id, Architecture::host(), "stable"),
            arch: Architecture::host().to_string(),
            branch: "stable".to_string(),
            commit,
            version: "1.0".to_string(),
            origin: "local".to_string(),
            installed_size,
            runtime: manifest.runtime.clone(),
            runtime_version: manifest.runtime_version.clone(),
            sdk: manifest.sdk.clone(),
            sdk_version: manifest.sdk_version.clone(),
            command: manifest.command.clone(),
            finish_args: manifest.finish_args.clone(),
            permissions: Permissions {
                filesystems: Vec::new(),
                devices: Vec::new(),
                sockets: Vec::new(),
                bus: Vec::new(),
                system_bus: Vec::new(),
                session_bus: Vec::new(),
                environment: HashMap::new(),
                persistent: Vec::new(),
            },
        }
    }
}