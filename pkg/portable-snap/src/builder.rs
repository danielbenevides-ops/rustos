//! Snap builder - minimal stub implementation.

use std::path::{Path, PathBuf};
use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest, DesktopEntry};
use tokio::fs;
use walkdir::WalkDir;
use tempfile::TempDir;
use squashfs::{SquashFsWriter, SquashFsOptions, Compression};
use crate::snapcraft::{SnapcraftYaml, App};

/// Snap builder - minimal stub
pub struct SnapBuilder {
    source_dir: Option<PathBuf>,
    snapcraft_yaml: Option<SnapcraftYaml>,
}

impl SnapBuilder {
    pub fn new() -> Self {
        Self {
            source_dir: None,
            snapcraft_yaml: None,
        }
    }

    pub fn set_source_dir(&mut self, dir: &Path) {
        self.source_dir = Some(dir.to_path_buf());
    }

    pub fn set_snapcraft_yaml(&mut self, yaml: SnapcraftYaml) {
        self.snapcraft_yaml = Some(yaml);
    }

    pub async fn build_from_package(&mut self, _package: &Package) -> Result<()> {
        Err(portable_core::Error::Unsupported("Snap build from package not implemented".into()))
    }

    pub async fn build(&mut self) -> Result<()> {
        Err(portable_core::Error::Unsupported("Snap build not implemented".into()))
    }

    pub async fn write(&self, _output: &Path) -> Result<()> {
        Err(portable_core::Error::Unsupported("Snap write not implemented".into()))
    }
}

impl Default for SnapBuilder {
    fn default() -> Self {
        Self::new()
    }
}