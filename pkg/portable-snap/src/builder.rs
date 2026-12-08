//! Snap builder - creates squashfs-based Snap packages with confinement.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;
use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest, Hash, HashAlgorithm, CompressionAlgorithm, SandboxProfile};
use tokio::fs;
use tokio::process::Command;
use walkdir::WalkDir;
use tempfile::TempDir;
use squashfs::{SquashFsWriter, SquashFsOptions};
use crate::{SnapMetadata, SnapApp, ConfinementMode};

/// Snap builder
pub struct SnapBuilder {
    source_dir: Option<PathBuf>,
    metadata: Option<PackageMetadata>,
    snap_metadata: Option<SnapMetadata>,
    confinement_profile: Option<SandboxProfile>,
    build_dir: Option<PathBuf>,
    output_path: Option<PathBuf>,
    compression: CompressionAlgorithm,
    compression_level: u32,
}

impl SnapBuilder {
    pub fn new() -> Self {
        Self {
            source_dir: None,
            metadata: None,
            snap_metadata: None,
            confinement_profile: None,
            build_dir: None,
            output_path: None,
            compression: CompressionAlgorithm::Zstd,
            compression_level: 3,
        }
    }

    pub fn set_source_dir(&mut self, dir: &Path) {
        self.source_dir = Some(dir.to_path_buf());
    }

    pub fn set_metadata(&mut self, metadata: PackageMetadata) {
        self.metadata = Some(metadata);
    }

    pub fn set_snap_metadata(&mut self, metadata: SnapMetadata) {
        self.snap_metadata = Some(metadata);
    }

    pub fn set_confinement_profile(&mut self, profile: SandboxProfile) {
        self.confinement_profile = Some(profile);
    }

    pub fn set_build_dir(&mut self, dir: &Path) {
        self.build_dir = Some(dir.to_path_buf());
    }

    pub fn set_output_path(&mut self, path: &Path) {
        self.output_path = Some(path.to_path_buf());
    }

    pub fn set_compression(&mut self, algorithm: CompressionAlgorithm, level: u32) {
        self.compression = algorithm;
        self.compression_level = level;
    }

    /// Build Snap from package
    pub async fn build_from_package(&mut self, package: &Package) -> Result<()> {
        let temp_dir = TempDir::new()?;
        let build_root = temp_dir.path().join("snap-build");
        fs::create_dir_all(&build_root).await?;

        // Extract package to build root
        self.extract_package(package, &build_root).await?;

        // Generate snap metadata from package metadata
        let snap_meta = self.generate_snap_metadata(package)?;
        self.snap_metadata = Some(snap_meta);

        // Build the snap
        self.build().await?;

        temp_dir.keep();
        Ok(())
    }

    /// Generate snap.yaml metadata from package metadata
    fn generate_snap_metadata(&self, package: &Package) -> Result<SnapMetadata> {
        let meta = self.metadata.as_ref().unwrap_or(&package.metadata);
        let desktop = meta.custom.get("desktop")
            .and_then(|d| serde_json::from_value::<portable_core::DesktopEntry>(d.clone()).ok());

        let mut apps = HashMap::new();
        let app_name = meta.name.clone();
        let command = desktop.as_ref()
            .and_then(|d| d.exec.clone())
            .unwrap_or_else(|| format!("./usr/bin/{}", app_name));

        apps.insert(app_name.clone(), SnapApp {
            command,
            plugs: vec!["network".into(), "home".into(), "x11".into(), "wayland".into()],
            slots: vec![],
            environment: HashMap::new(),
            daemon: None,
            desktop: desktop.map(|d| d.to_desktop_file()),
            extensions: vec![],
        });

        let confinement = match meta.format {
            PackageFormat::Snap => ConfinementMode::Strict,
            _ => ConfinementMode::Strict,
        };

        Ok(SnapMetadata {
            name: meta.name.clone(),
            version: meta.version.to_string(),
            summary: meta.summary.clone().unwrap_or_else(|| meta.description.clone()),
            description: meta.description.clone(),
            confinement,
            base: "core22".to_string(),
            grade: "stable".to_string(),
            apps,
            parts: HashMap::new(),
            plugs: vec![],
            slots: vec![],
            hooks: vec![],
        })
    }

    /// Build the Snap package
    pub async fn build(&mut self) -> Result<()> {
        let snap_meta = self.snap_metadata.as_ref()
            .ok_or_else(|| Error::invalid_format("Snap metadata not set"))?;

        let build_dir = self.build_dir.as_ref()
            .map(|p| p.clone())
            .unwrap_or_else(|| std::env::temp_dir().join("snap-build"));

        let prime_dir = build_dir.join("prime");
        let snap_dir = build_dir.join("snap");

        fs::create_dir_all(&prime_dir).await?;
        fs::create_dir_all(&snap_dir).await?;

        // Copy source files to prime directory
        if let Some(source_dir) = &self.source_dir {
            self.copy_source_to_prime(source_dir, &prime_dir).await?;
        }

        // Write snap.yaml
        self.write_snap_yaml(&snap_dir, snap_meta).await?;

        // Write meta/snap.yaml (for snapcraft compatibility)
        let meta_dir = snap_dir.join("meta");
        fs::create_dir_all(&meta_dir).await?;
        self.write_snap_yaml(&meta_dir, snap_meta).await?;

        // Write confinement profile if provided
        if let Some(profile) = &self.confinement_profile {
            self.write_confinement_profile(&meta_dir, profile).await?;
        }

        // Create squashfs image
        let output = self.output_path.as_ref()
            .map(|p| p.clone())
            .unwrap_or_else(|| std::env::temp_dir().join(format!("{}_{}_{}.snap", 
                snap_meta.name, snap_meta.version, Architecture::host())));

        self.create_squashfs(&snap_dir, &output).await?;

        self.output_path = Some(output);
        Ok(())
    }

    async fn extract_package(&self, package: &Package, dest: &Path) -> Result<()> {
        // Extract package.data to dest
        // This is simplified - real implementation would decompress based on metadata.compression
        let compression = portable_core::Compression::new(package.metadata.compression, package.metadata.compression_level);
        let decompressed = compression.decompress(&package.data)?;
        
        // Write as tar archive and extract
        let tar_path = dest.join("package.tar");
        fs::write(&tar_path, &decompressed).await?;
        
        let output = Command::new("tar")
            .args(["-xf", tar_path.to_str().unwrap(), "-C", dest.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to extract package: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Tar extraction failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    async fn copy_source_to_prime(&self, source: &Path, prime: &Path) -> Result<()> {
        for entry in WalkDir::new(source) {
            let entry = entry?;
            let path = entry.path();
            let rel_path = path.strip_prefix(source)
                .map_err(|e| Error::Path(e.to_string()))?;

            if rel_path.as_os_str().is_empty() {
                continue;
            }

            let dest_path = prime.join(rel_path);

            if path.is_dir() {
                fs::create_dir_all(&dest_path).await?;
            } else if path.is_file() {
                if let Some(parent) = dest_path.parent() {
                    fs::create_dir_all(parent).await?;
                }
                fs::copy(path, &dest_path).await?;
            }
        }
        Ok(())
    }

    async fn write_snap_yaml(&self, dir: &Path, meta: &SnapMetadata) -> Result<()> {
        let content = serde_yaml::to_string(meta)
            .map_err(|e| Error::Serialization(e.into()))?;
        fs::write(dir.join("snap.yaml"), content).await?;
        Ok(())
    }

    async fn write_confinement_profile(&self, dir: &Path, profile: &SandboxProfile) -> Result<()> {
        // Write AppArmor profile
        let apparmor_content = self.generate_apparmor_profile(profile);
        fs::write(dir.join("apparmor.profile"), apparmor_content).await?;

        // Write seccomp profile
        let seccomp_content = self.generate_seccomp_profile(profile);
        fs::write(dir.join("seccomp.bpf"), seccomp_content).await?;

        Ok(())
    }

    fn generate_apparmor_profile(&self, profile: &SandboxProfile) -> String {
        let mut content = String::new();
        content.push_str(&format!("profile {} {{\n", profile.name));
        content.push_str("  #include <abstractions/base>\n");
        
        match &profile.filesystem {
            portable_core::FilesystemAccess::ReadOnly { paths } => {
                for path in paths {
                    content.push_str(&format!("  {} r,\n", path.display()));
                }
            }
            portable_core::FilesystemAccess::ReadWrite { read_paths, write_paths } => {
                for path in read_paths {
                    content.push_str(&format!("  {} r,\n", path.display()));
                }
                for path in write_paths {
                    content.push_str(&format!("  {} w,\n", path.display()));
                }
            }
            portable_core::FilesystemAccess::Standard => {
                content.push_str("  /home/** r,\n");
                content.push_str("  /tmp/** rw,\n");
                content.push_str("  /var/tmp/** rw,\n");
            }
            portable_core::FilesystemAccess::Unrestricted => {
                content.push_str("  /** rw,\n");
            }
            portable_core::FilesystemAccess::Custom { rules } => {
                for rule in rules {
                    let action = match rule.action {
                        portable_core::SandboxAction::Allow => "r",
                        portable_core::SandboxAction::Deny => "",
                        portable_core::SandboxAction::Log => "r",
                    };
                    if !action.is_empty() {
                        content.push_str(&format!("  {} {},\n", rule.path, action));
                    }
                }
            }
        }

        content.push_str("}\n");
        content
    }

    fn generate_seccomp_profile(&self, profile: &SandboxProfile) -> String {
        // Generate seccomp policy as JSON
        let mut rules = Vec::new();
        
        // Add default syscalls from profile
        for rule in &profile.seccomp.rules {
            rules.push(serde_json::json!({
                "syscall": rule.syscall,
                "action": match rule.action {
                    portable_core::SeccompAction::Allow => "allow",
                    portable_core::SeccompAction::Log => "log",
                    portable_core::SeccompAction::Kill => "kill",
                    portable_core::SeccompAction::Trap => "trap",
                    portable_core::SeccompAction::Errno(e) => format!("errno:{}", e),
                },
            }));
        }

        serde_json::json!({
            "default_action": match profile.seccomp.default_action {
                portable_core::SeccompAction::Allow => "allow",
                portable_core::SeccompAction::Log => "log",
                portable_core::SeccompAction::Kill => "kill",
                portable_core::SeccompAction::Trap => "trap",
                portable_core::SeccompAction::Errno(e) => format!("errno:{}", e),
            },
            "rules": rules,
        }).to_string()
    }

    async fn create_squashfs(&self, source: &Path, output: &Path) -> Result<()> {
        let options = SquashFsOptions::default()
            .compression(self.compression.into())
            .compression_level(self.compression_level);

        let writer = SquashFsWriter::new(source, output, options)
            .map_err(|e| Error::Internal(format!("Failed to create squashfs writer: {}", e)))?;

        writer.write().await
            .map_err(|e| Error::Internal(format!("Failed to write squashfs: {}", e)))?;

        Ok(())
    }

    /// Write final Snap file
    pub async fn write(&self, output: &Path) -> Result<()> {
        if let Some(built_path) = &self.output_path {
            if built_path.exists() {
                fs::copy(built_path, output).await?;
                return Ok(());
            }
        }
        Err(Error::Internal("Snap not built. Run build() first.".into()))
    }
}

impl Default for SnapBuilder {
    fn default() -> Self {
        Self::new()
    }
}

// Conversion traits for compression
impl From<CompressionAlgorithm> for squashfs::Compression {
    fn from(algo: CompressionAlgorithm) -> Self {
        match algo {
            CompressionAlgorithm::Zstd => squashfs::Compression::Zstd,
            CompressionAlgorithm::Lz4 => squashfs::Compression::Lz4,
            CompressionAlgorithm::Gzip => squashfs::Compression::Gzip,
            CompressionAlgorithm::Xz => squashfs::Compression::Xz,
            CompressionAlgorithm::Bzip2 => squashfs::Compression::Bzip2,
            CompressionAlgorithm::None => squashfs::Compression::None,
        }
    }
}