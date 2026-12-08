//! AppImage-like format implementation (squashfs + desktop entry).

pub mod builder;
pub mod reader;
pub mod runtime;

pub use builder::AppImageBuilder;
pub use reader::AppImageReader;
pub use runtime::AppImageRuntime;

use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest};
use std::path::PathBuf;

/// AppImage package format handler
pub struct AppImageFormat;

impl AppImageFormat {
    /// Load an AppImage package
    pub async fn load(path: &PathBuf) -> Result<Package> {
        let reader = AppImageReader::new(path)?;
        reader.read_package().await
    }

    /// Save a package as AppImage
    pub async fn save(package: &Package, path: &PathBuf) -> Result<()> {
        let mut builder = AppImageBuilder::new();
        builder.build_from_package(package).await?;
        builder.write(path).await
    }

    /// Verify AppImage integrity
    pub fn verify(path: &PathBuf) -> Result<bool> {
        let reader = AppImageReader::new(path)?;
        reader.verify()
    }

    /// Extract AppImage contents
    pub async fn extract(path: &PathBuf, dest: &PathBuf) -> Result<()> {
        let reader = AppImageReader::new(path)?;
        reader.extract(dest).await
    }

    /// Get package metadata without full extraction
    pub fn metadata(path: &PathBuf) -> Result<PackageMetadata> {
        let reader = AppImageReader::new(path)?;
        reader.metadata()
    }

    /// Check if file is an AppImage
    pub fn is_appimage(path: &PathBuf) -> bool {
        // Check for squashfs magic or AppImage magic
        if let Ok(data) = std::fs::read(path) {
            if data.len() >= 4 {
                // Check for squashfs magic
                if &data[0..4] == b"hsqs" || &data[0..4] == b"sqsh" {
                    return true;
                }
                // Check for AppImage magic (ELF with embedded squashfs)
                if &data[0..4] == b"\x7fELF" {
                    return true;
                }
            }
        }
        false
    }
}

/// Create a new AppImage from directory
pub async fn create_appimage(
    source_dir: &PathBuf,
    output: &PathBuf,
    desktop_entry: &portable_core::DesktopEntry,
    icon: Option<&PathBuf>,
) -> Result<()> {
    let mut builder = AppImageBuilder::new();
    builder.set_source_dir(source_dir);
    builder.set_desktop_entry(desktop_entry.clone());
    if let Some(icon) = icon {
        builder.set_icon(icon);
    }
    builder.build().await?;
    builder.write(output).await
}

/// Run an AppImage
pub async fn run_appimage(path: &PathBuf, args: &[String]) -> Result<i32> {
    let runtime = AppImageRuntime::new(path)?;
    runtime.run(args).await
}