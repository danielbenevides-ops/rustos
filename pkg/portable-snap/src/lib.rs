//! Snap-like confinement implementation (Landlock + seccomp).

pub mod builder;
pub mod reader;
pub mod runtime;
pub mod confinement;

pub use builder::SnapBuilder;
pub use reader::SnapReader;
pub use runtime::SnapRuntime;
pub use confinement::{ConfinementProfile, ConfinementEngine};

use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest, SandboxProfile};
use std::path::PathBuf;

/// Snap package format handler
pub struct SnapFormat;

impl SnapFormat {
    /// Load a Snap package
    pub async fn load(path: &PathBuf) -> Result<Package> {
        let reader = SnapReader::new(path)?;
        reader.read_package().await
    }

    /// Save a package as Snap
    pub async fn save(package: &Package, path: &PathBuf) -> Result<()> {
        let mut builder = SnapBuilder::new();
        builder.build_from_package(package).await?;
        builder.write(path).await
    }

    /// Verify Snap integrity
    pub fn verify(path: &PathBuf) -> Result<bool> {
        let reader = SnapReader::new(path)?;
        reader.verify()
    }

    /// Extract Snap contents
    pub async fn extract(path: &PathBuf, dest: &PathBuf) -> Result<()> {
        let reader = SnapReader::new(path)?;
        reader.extract(dest).await
    }

    /// Get package metadata without full extraction
    pub fn metadata(path: &PathBuf) -> Result<PackageMetadata> {
        let reader = SnapReader::new(path)?;
        reader.metadata()
    }

    /// Check if file is a Snap
    pub fn is_snap(path: &PathBuf) -> bool {
        if let Ok(data) = std::fs::read(path) {
            if data.len() >= 4 {
                // Check for squashfs magic
                if &data[0..4] == b"hsqs" || &data[0..4] == b"sqsh" {
                    return true;
                }
            }
        }
        path.extension().and_then(|s| s.to_str()) == Some("snap")
    }
}

/// Create a new Snap from directory
pub async fn create_snap(
    source_dir: &PathBuf,
    output: &PathBuf,
    metadata: &PackageMetadata,
    sandbox_profile: Option<&SandboxProfile>,
) -> Result<()> {
    let mut builder = SnapBuilder::new();
    builder.set_source_dir(source_dir);
    builder.set_metadata(metadata.clone());
    if let Some(profile) = sandbox_profile {
        builder.set_confinement_profile(profile.clone());
    }
    builder.build().await?;
    builder.write(output).await
}

/// Run a Snap application
pub async fn run_snap(snap_name: &str, args: &[String]) -> Result<i32> {
    let runtime = SnapRuntime::new(snap_name)?;
    runtime.run(args).await
}

/// Snap confinement mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfinementMode {
    Strict,
    Classic,
    Devmode,
}

impl Default for ConfinementMode {
    fn default() -> Self {
        ConfinementMode::Strict
    }
}

/// Snap metadata (similar to snap.yaml)
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SnapMetadata {
    pub name: String,
    pub version: String,
    pub summary: String,
    pub description: String,
    pub confinement: ConfinementMode,
    pub base: String,
    pub grade: String,
    pub apps: std::collections::HashMap<String, SnapApp>,
    pub parts: std::collections::HashMap<String, SnapPart>,
    pub plugs: Vec<SnapPlug>,
    pub slots: Vec<SnapSlot>,
    pub hooks: Vec<SnapHook>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SnapApp {
    pub command: String,
    pub plugs: Vec<String>,
    pub slots: Vec<String>,
    pub environment: std::collections::HashMap<String, String>,
    pub daemon: Option<SnapDaemon>,
    pub desktop: Option<String>,
    pub extensions: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SnapDaemon {
    pub simple: Option<String>,
    pub forking: Option<String>,
    pub oneshot: Option<String>,
    pub dbus: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SnapPart {
    pub plugin: String,
    pub source: Option<String>,
    pub source_type: Option<String>,
    pub build_packages: Vec<String>,
    pub stage_packages: Vec<String>,
    pub prime: Vec<String>,
    pub after: Vec<String>,
    pub build_snaps: Vec<String>,
    pub parse_info: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SnapPlug {
    pub name: String,
    pub interface: String,
    pub target: Option<String>,
    pub attributes: std::collections::HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SnapSlot {
    pub name: String,
    pub interface: String,
    pub attributes: std::collections::HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SnapHook {
    pub name: String,
    pub command: String,
    pub plugs: Vec<String>,
}