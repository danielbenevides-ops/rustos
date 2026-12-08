//! XBPS converter - converts between XBPS and portable formats.

use std::path::{Path, PathBuf};
use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest, Hash, HashAlgorithm, CompressionAlgorithm};
use tokio::fs;
use crate::{XbpsReader, XbpsBuilder, XbpsPackage};

/// XBPS converter
pub struct XbpsConverter;

impl XbpsConverter {
    pub fn new() -> Self {
        Self
    }

    /// Convert XBPS package to portable format
    pub async fn convert_xbps_to_portable(
        &self,
        xbps_path: &PathBuf,
        output_dir: &PathBuf,
    ) -> Result<Package> {
        // Read XBPS package
        let reader = XbpsReader::new(xbps_path)?;
        let xbps_meta = reader.xbps_metadata()?;
        let package = reader.read_package().await?;

        // Convert metadata to portable format
        let portable_meta = self.convert_metadata(&xbps_meta, &package)?;

        // Create portable package with converted metadata
        let portable_package = Package::new(portable_meta, package.manifest, package.data);

        // Save as portable format
        let output_path = output_dir.join(format!("{}-{}-{}.portable", 
            portable_package.metadata.name, 
            portable_package.metadata.version, 
            portable_package.metadata.architecture));

        self.save_portable_package(&portable_package, &output_path).await?;

        Ok(portable_package)
    }

    /// Convert portable package to XBPS format
    pub async fn convert_portable_to_xbps(
        &self,
        package: &Package,
        output_path: &PathBuf,
    ) -> Result<()> {
        // Build XBPS package from portable package
        let mut builder = XbpsBuilder::new();
        builder.build_from_package(package).await?;
        builder.write(output_path).await
    }

    /// Convert XBPS metadata to portable metadata
    fn convert_metadata(&self, xbps_meta: &XbpsPackage, package: &Package) -> Result<PackageMetadata> {
        let mut meta = PackageMetadata::new(
            xbps_meta.pkgname.clone(),
            xbps_meta.version.parse().unwrap_or_else(|_| semver::Version::new(0, 0, 1)),
            PackageFormat::Portable,
        );

        meta.revision = xbps_meta.revision.clone();
        meta.architecture = xbps_meta.arch.parse().unwrap_or_else(|_| Architecture::host());
        meta.maintainer = Some(xbps_meta.maintainer.clone());
        meta.license = xbps_meta.license.clone();
        meta.summary = Some(xbps_meta.short_desc.clone());
        meta.description = xbps_meta.long_desc.clone();
        meta.homepage = if xbps_meta.homepage.is_empty() { None } else { Some(xbps_meta.homepage.clone()) };
        meta.installed_size = xbps_meta.installed_size;
        meta.download_size = xbps_meta.size;
        meta.hash = package.metadata.hash.clone();

        // Convert dependencies
        for dep in &xbps_meta.run_depends {
            if let Some(idx) = dep.find(">=") {
                let name = &dep[..idx];
                let ver = &dep[idx+2..];
                meta.depends.insert(name.to_string(), ver.to_string());
            } else {
                meta.depends.insert(dep.clone(), ">=0".to_string());
            }
        }

        for dep in &xbps_meta.build_depends {
            if let Some(idx) = dep.find(">=") {
                let name = &dep[..idx];
                let ver = &dep[idx+2..];
                meta.makedepends.insert(name.to_string(), ver.to_string());
            } else {
                meta.makedepends.insert(dep.clone(), ">=0".to_string());
            }
        }

        meta.provides = xbps_meta.provides.clone();
        meta.conflicts = xbps_meta.conflicts.clone();
        meta.replaces = xbps_meta.replaces.clone();
        meta.backup = xbps_meta.config_files.iter().map(|p| PathBuf::from(p)).collect();

        Ok(meta)
    }

    /// Save package in portable format
    async fn save_portable_package(&self, package: &Package, output_path: &PathBuf) -> Result<()> {
        // Serialize package to JSON + compressed data
        let metadata_json = serde_json::to_vec(&package.metadata)?;
        let manifest_json = serde_json::to_vec(&package.manifest)?;
        
        // Create portable package format:
        // [magic: 8 bytes][metadata_len: 4 bytes][manifest_len: 4 bytes][metadata][manifest][data]
        use portable_core::MAGIC_BYTES;
        
        let mut output = Vec::new();
        output.extend_from_slice(MAGIC_BYTES);
        output.extend_from_slice(&(metadata_json.len() as u32).to_le_bytes());
        output.extend_from_slice(&(manifest_json.len() as u32).to_le_bytes());
        output.extend_from_slice(&metadata_json);
        output.extend_from_slice(&manifest_json);
        
        // Compress data
        let compression = portable_core::Compression::new(CompressionAlgorithm::Zstd, 3);
        let compressed_data = compression.compress(&package.data)?;
        output.extend_from_slice(&compressed_data);

        fs::write(output_path, output).await?;
        Ok(())
    }

    /// Load package from portable format
    pub async fn load_portable_package(&self, path: &PathBuf) -> Result<Package> {
        let data = fs::read(path).await?;
        
        if data.len() < 16 || &data[0..8] != portable_core::MAGIC_BYTES {
            return Err(Error::InvalidFormat("Not a portable package".into()));
        }

        let metadata_len = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
        let manifest_len = u32::from_le_bytes([data[12], data[13], data[14], data[15]]) as usize;

        let metadata_start = 16;
        let metadata_end = metadata_start + metadata_len;
        let manifest_start = metadata_end;
        let manifest_end = manifest_start + manifest_len;
        let data_start = manifest_end;

        if data.len() < data_start {
            return Err(Error::InvalidFormat("Portable package truncated".into()));
        }

        let metadata_json = &data[metadata_start..metadata_end];
        let manifest_json = &data[manifest_start..manifest_end];
        let package_data = &data[data_start..];

        let metadata: PackageMetadata = serde_json::from_slice(metadata_json)?;
        let manifest: Manifest = serde_json::from_slice(manifest_json)?;

        // Decompress data
        let compression = portable_core::Compression::new(metadata.compression, metadata.compression_level);
        let decompressed = compression.decompress(package_data)?;

        Ok(Package::new(metadata, manifest, decompressed))
    }
}

impl Default for XbpsConverter {
    fn default() -> Self {
        Self::new()
    }
}