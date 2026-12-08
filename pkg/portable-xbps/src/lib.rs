//! XBPS conversion (xbps -> portable, portable -> xbps).

pub mod builder;
pub mod reader;
pub mod converter;
pub mod repository;

pub use builder::XbpsBuilder;
pub use reader::XbpsReader;
pub use converter::{xbps_to_portable, portable_to_xbps, XbpsConverter};
pub use repository::{XbpsRepository, XbpsIndex};

use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest};
use std::path::PathBuf;

/// XBPS package format handler
pub struct XbpsFormat;

impl XbpsFormat {
    /// Load an XBPS package
    pub async fn load(path: &PathBuf) -> Result<Package> {
        let reader = XbpsReader::new(path)?;
        reader.read_package().await
    }

    /// Save a package as XBPS
    pub async fn save(package: &Package, path: &PathBuf) -> Result<()> {
        let mut builder = XbpsBuilder::new();
        builder.build_from_package(package).await?;
        builder.write(path).await
    }

    /// Verify XBPS integrity
    pub fn verify(path: &PathBuf) -> Result<bool> {
        let reader = XbpsReader::new(path)?;
        reader.verify()
    }

    /// Extract XBPS contents
    pub async fn extract(path: &PathBuf, dest: &PathBuf) -> Result<()> {
        let reader = XbpsReader::new(path)?;
        reader.extract(dest).await
    }

    /// Get package metadata without full extraction
    pub fn metadata(path: &PathBuf) -> Result<PackageMetadata> {
        let reader = XbpsReader::new(path)?;
        reader.metadata()
    }

    /// Check if file is an XBPS package
    pub fn is_xbps(path: &PathBuf) -> bool {
        path.extension().and_then(|s| s.to_str()) == Some("xbps")
    }
}

/// Convert XBPS package to portable format
pub async fn xbps_to_portable(
    xbps_path: &PathBuf,
    output_dir: &PathBuf,
) -> Result<Package> {
    let converter = XbpsConverter::new();
    converter.convert_xbps_to_portable(xbps_path, output_dir).await
}

/// Convert portable package to XBPS format
pub async fn portable_to_xbps(
    package: &Package,
    output_path: &PathBuf,
) -> Result<()> {
    let converter = XbpsConverter::new();
    converter.convert_portable_to_xbps(package, output_path).await
}

/// XBPS package metadata (from XBPS database)
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct XbpsPackage {
    pub pkgname: String,
    pub version: String,
    pub revision: String,
    pub arch: String,
    pub maintainer: String,
    pub license: String,
    pub short_desc: String,
    pub long_desc: String,
    pub homepage: String,
    pub build_options: Vec<String>,
    pub run_depends: Vec<String>,
    pub build_depends: Vec<String>,
    pub provides: Vec<String>,
    pub conflicts: Vec<String>,
    pub replaces: Vec<String>,
    pub preserves: Vec<String>,
    pub config_files: Vec<String>,
    pub files: Vec<XbpsFile>,
    pub hash: String,
    pub size: u64,
    pub installed_size: u64,
    pub filename: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct XbpsFile {
    pub path: String,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub size: u64,
    pub mtime: i64,
    pub sha256: String,
    pub file_type: String,
    pub link_target: Option<String>,
}

/// XBPS repository index entry
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct XbpsIndexEntry {
    pub pkgname: String,
    pub version: String,
    pub revision: String,
    pub arch: String,
    pub filename: String,
    pub size: u64,
    pub sha256: String,
    pub build_time: i64,
    pub depends: Vec<String>,
    pub provides: Vec<String>,
    pub conflicts: Vec<String>,
    pub replaces: Vec<String>,
}