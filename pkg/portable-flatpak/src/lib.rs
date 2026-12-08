//! Flatpak-like runtime implementation (OSTree + bubblewrap).

pub mod builder;
pub mod reader;
pub mod runtime;
pub mod ostree;
pub mod manifest;

pub use builder::FlatpakBuilder;
pub use reader::FlatpakReader;
pub use runtime::FlatpakRuntime;
pub use ostree::OstreeRepo;
pub use manifest::FlatpakManifest;

use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest, SandboxProfile};
use std::path::PathBuf;

/// Flatpak package format handler
pub struct FlatpakFormat;

impl FlatpakFormat {
    /// Load a Flatpak package
    pub async fn load(path: &PathBuf) -> Result<Package> {
        let reader = FlatpakReader::new(path)?;
        reader.read_package().await
    }

    /// Save a package as Flatpak
    pub async fn save(package: &Package, path: &PathBuf) -> Result<()> {
        let mut builder = FlatpakBuilder::new();
        builder.build_from_package(package).await?;
        builder.write(path).await
    }

    /// Verify Flatpak integrity
    pub fn verify(path: &PathBuf) -> Result<bool> {
        let reader = FlatpakReader::new(path)?;
        reader.verify()
    }

    /// Extract Flatpak contents
    pub async fn extract(path: &PathBuf, dest: &PathBuf) -> Result<()> {
        let reader = FlatpakReader::new(path)?;
        reader.extract(dest).await
    }

    /// Get package metadata
    pub fn metadata(path: &PathBuf) -> Result<PackageMetadata> {
        let reader = FlatpakReader::new(path)?;
        reader.metadata()
    }

    /// Check if file is a Flatpak
    pub fn is_flatpak(path: &PathBuf) -> bool {
        // Check for OSTree repo or flatpakref
        if let Ok(data) = std::fs::read(path) {
            if data.len() >= 8 {
                // Check for OSTree magic
                if &data[0..8] == b"OSTREE\0\0" {
                    return true;
                }
            }
        }
        // Check extension
        path.extension().and_then(|s| s.to_str()) == Some("flatpak")
    }
}

/// Create a new Flatpak from directory
pub async fn create_flatpak(
    source_dir: &PathBuf,
    output: &PathBuf,
    manifest: &FlatpakManifest,
) -> Result<()> {
    let mut builder = FlatpakBuilder::new();
    builder.set_source_dir(source_dir);
    builder.set_manifest(manifest.clone());
    builder.build().await?;
    builder.write(output).await
}

/// Run a Flatpak
pub async fn run_flatpak(app_id: &str, args: &[String], branch: Option<&str>) -> Result<i32> {
    let runtime = FlatpakRuntime::new(app_id, branch)?;
    runtime.run(args).await
}