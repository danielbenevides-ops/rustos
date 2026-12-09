//! Snap reader - minimal stub implementation.

use std::path::{Path, PathBuf};
use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest};
use tokio::fs;
use tempfile::TempDir;

/// Snap reader - minimal stub
pub struct SnapReader {
    path: PathBuf,
}

impl SnapReader {
    pub fn new(path: &PathBuf) -> Result<Self> {
        if !path.exists() {
            return Err(Error::NotFound(format!("Snap not found: {}", path.display())));
        }
        Ok(Self { path: path.clone() })
    }

    pub fn metadata(&self) -> Result<PackageMetadata> {
        Err(Error::Unsupported("Snap metadata reading not implemented".into()))
    }

    pub async fn read_package(&self) -> Result<Package> {
        Err(Error::Unsupported("Snap package reading not implemented".into()))
    }

    pub async fn extract(&self, _dest: &Path) -> Result<()> {
        Err(Error::Unsupported("Snap extraction not implemented".into()))
    }

    pub fn verify(&self) -> Result<bool> {
        Err(Error::Unsupported("Snap verification not implemented".into()))
    }

    pub fn snap_metadata(&self) -> Result<()> {
        Err(Error::Unsupported("Snap metadata not implemented".into()))
    }
}