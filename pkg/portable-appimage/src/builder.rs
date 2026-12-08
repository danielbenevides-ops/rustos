//! AppImage builder - creates squashfs-based AppImage packages.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;
use std::io::Write;
use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest, ManifestEntry, FileEntry, DirectoryEntry, SymlinkEntry, FileMode, DesktopEntry, Hash, HashAlgorithm, CompressionAlgorithm};
use tokio::fs;
use walkdir::WalkDir;
use tempfile::TempDir;
use squashfs::{SquashFsWriter, SquashFsOptions};

/// AppImage builder
pub struct AppImageBuilder {
    source_dir: Option<PathBuf>,
    desktop_entry: Option<DesktopEntry>,
    icon: Option<PathBuf>,
    runtime_file: Option<PathBuf>,
    squashfs_options: SquashFsOptions,
    metadata: Option<PackageMetadata>,
    custom_files: HashMap<PathBuf, Vec<u8>>,
}

impl AppImageBuilder {
    pub fn new() -> Self {
        Self {
            source_dir: None,
            desktop_entry: None,
            icon: None,
            runtime_file: None,
            squashfs_options: SquashFsOptions::default()
                .with_compression(squashfs::Compression::Zstd)
                .with_block_size(128 * 1024),
            metadata: None,
            custom_files: HashMap::new(),
        }
    }

    pub fn set_source_dir(&mut self, dir: &Path) {
        self.source_dir = Some(dir.to_path_buf());
    }

    pub fn set_desktop_entry(&mut self, entry: DesktopEntry) {
        self.desktop_entry = Some(entry);
    }

    pub fn set_icon(&mut self, icon: &Path) {
        self.icon = Some(icon.to_path_buf());
    }

    pub fn set_runtime(&mut self, runtime: &Path) {
        self.runtime_file = Some(runtime.to_path_buf());
    }

    pub fn set_compression(&mut self, compression: squashfs::Compression) {
        self.squashfs_options = self.squashfs_options.with_compression(compression);
    }

    pub fn set_block_size(&mut self, size: u32) {
        self.squashfs_options = self.squashfs_options.with_block_size(size);
    }

    pub fn add_file(&mut self, path: PathBuf, content: Vec<u8>) {
        self.custom_files.insert(path, content);
    }

    pub fn set_metadata(&mut self, metadata: PackageMetadata) {
        self.metadata = Some(metadata);
    }

    /// Build AppImage from package
    pub async fn build_from_package(&mut self, package: &Package) -> Result<()> {
        // Create temporary directory for building
        let temp_dir = TempDir::new()?;
        let app_dir = temp_dir.path().join("AppDir");
        fs::create_dir_all(&app_dir).await?;

        // Extract package files to AppDir
        // This is simplified - real implementation would decompress package.data
        
        // Write desktop entry
        if let Some(desktop) = &package.metadata.custom.get("desktop") {
            if let Ok(entry) = serde_json::from_value::<DesktopEntry>(desktop.clone()) {
                self.desktop_entry = Some(entry);
            }
        }

        // Build from AppDir
        self.source_dir = Some(app_dir);
        self.build().await?;
        
        temp_dir.keep();
        Ok(())
    }

    /// Build the AppImage
    pub async fn build(&mut self) -> Result<()> {
        let source_dir = self.source_dir.as_ref()
            .ok_or_else(|| Error::invalid_format("Source directory not set"))?;

        // Create squashfs
        let temp_dir = TempDir::new()?;
        let squashfs_path = temp_dir.path().join("rootfs.squashfs");
        
        self.create_squashfs(source_dir, &squashfs_path).await?;

        // Create AppRun script
        self.create_apprun(&temp_dir.path().join("AppRun")).await?;

        // Copy desktop entry and icon to AppDir root
        if let Some(desktop) = &self.desktop_entry {
            let desktop_path = temp_dir.path().join(format!("{}.desktop", desktop.name));
            fs::write(&desktop_path, desktop.to_desktop_file()).await?;
        }

        if let Some(icon) = &self.icon {
            let icon_dest = temp_dir.path().join(icon.file_name().unwrap());
            fs::copy(icon, &icon_dest).await?;
        }

        // Store built artifacts
        self.runtime_file = Some(temp_dir.path().to_path_buf());
        temp_dir.keep();
        Ok(())
    }

    /// Create squashfs from source directory
    async fn create_squashfs(&self, source: &Path, output: &Path) -> Result<()> {
        let mut writer = SquashFsWriter::new(output, self.squashfs_options.clone())
            .map_err(|e| Error::Compression(format!("Failed to create squashfs writer: {}", e)))?;

        for entry in WalkDir::new(source) {
            let entry = entry.map_err(|e| Error::Io(e.into()))?;
            let path = entry.path();
            let rel_path = path.strip_prefix(source)
                .map_err(|e| Error::Path(e.to_string()))?;

            if rel_path.as_os_str().is_empty() {
                continue;
            }

            let metadata = entry.metadata()
                .map_err(|e| Error::Io(e.into()))?;

            if metadata.is_dir() {
                writer.add_dir(rel_path)
                    .map_err(|e| Error::Compression(format!("Failed to add dir: {}", e)))?;
            } else if metadata.is_file() {
                let content = fs::read(path).await?;
                writer.add_file(rel_path, &content)
                    .map_err(|e| Error::Compression(format!("Failed to add file: {}", e)))?;
            } else if metadata.file_type().is_symlink() {
                let target = fs::read_link(path).await?;
                writer.add_symlink(rel_path, &target)
                    .map_err(|e| Error::Compression(format!("Failed to add symlink: {}", e)))?;
            }
        }

        // Add custom files
        for (path, content) in &self.custom_files {
            writer.add_file(path, content)
                .map_err(|e| Error::Compression(format!("Failed to add custom file: {}", e)))?;
        }

        writer.finish()
            .map_err(|e| Error::Compression(format!("Failed to finish squashfs: {}", e)))?;

        Ok(())
    }

    /// Create AppRun script
    async fn create_apprun(&self, path: &Path) -> Result<()> {
        let desktop = self.desktop_entry.as_ref()
            .ok_or_else(|| Error::invalid_format("Desktop entry required for AppRun"))?;

        let exec = desktop.exec.as_deref().unwrap_or("./usr/bin/app");
        
        let content = format!(r#"#!/bin/sh
# AppRun script for {}
# Auto-generated by portable-pkg

set -e

APPDIR="$(dirname "$(readlink -f "$0")")"
export APPDIR

# Set library path
export LD_LIBRARY_PATH="$APPDIR/usr/lib:$APPDIR/usr/lib64:$APPDIR/lib:$APPDIR/lib64:${{LD_LIBRARY_PATH}}"

# Set XDG data dirs
export XDG_DATA_DIRS="$APPDIR/usr/share:${{XDG_DATA_DIRS:-/usr/local/share:/usr/share}}"

# Set PATH
export PATH="$APPDIR/usr/bin:$APPDIR/usr/sbin:$APPDIR/bin:$APPDIR/sbin:${{PATH}}"

# Run the application
exec "$APPDIR/{}" "$@"
"#, desktop.name, exec);

        fs::write(path, content).await?;
        
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(path).await?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(path, perms).await?;
        }
        
        Ok(())
    }

    /// Write final AppImage file
    pub async fn write(&self, output: &Path) -> Result<()> {
        let runtime_dir = self.runtime_file.as_ref()
            .ok_or_else(|| Error::invalid_format("AppImage not built yet"))?;

        // Create final AppImage by concatenating runtime + squashfs
        // This is the traditional AppImage format (type 2)
        
        let squashfs_path = runtime_dir.join("rootfs.squashfs");
        let apprun_path = runtime_dir.join("AppRun");
        
        // For simplicity, we'll create a single file that contains:
        // 1. A small ELF bootstrap (or shell script)
        // 2. The squashfs filesystem
        
        // This is a simplified implementation
        // Real AppImage would use appimagetool or similar
        
        let mut output_file = fs::File::create(output).await?;
        
        // Write shebang bootstrap
        let bootstrap = r#"#!/bin/sh
# Portable AppImage Bootstrap
# This script extracts and runs the embedded squashfs

set -e

APPIMAGE="$(readlink -f "$0")"
export APPIMAGE

# Find squashfs offset
OFFSET=$(grep -a -b -m 1 '^hsqs' "$APPIMAGE" | cut -d: -f1)
if [ -z "$OFFSET" ]; then
    OFFSET=$(grep -a -b -m 1 '^sqsh' "$APPIMAGE" | cut -d: -f1)
fi

if [ -z "$OFFSET" ]; then
    echo "Error: Could not find squashfs in AppImage" >&2
    exit 1
fi

# Create mount point
MOUNTPOINT=$(mktemp -d)
trap "umount '$MOUNTPOINT' 2>/dev/null; rmdir '$MOUNTPOINT'" EXIT

# Mount squashfs
if ! mount -o loop,offset=$OFFSET "$APPIMAGE" "$MOUNTPOINT" 2>/dev/null; then
    # Try without offset (if squashfs is at start)
    mount -o loop "$APPIMAGE" "$MOUNTPOINT" || {
        echo "Error: Failed to mount squashfs" >&2
        exit 1
    }
fi

# Run AppRun
cd "$MOUNTPOINT"
exec "$MOUNTPOINT/AppRun" "$@"
"#;
        
        output_file.write_all(bootstrap.as_bytes()).await?;
        
        // Pad to align squashfs
        let current_pos = output_file.stream_position().await?;
        let padding = (4096 - (current_pos % 4096)) % 4096;
        output_file.write_all(&vec![0; padding as usize]).await?;
        
        // Write squashfs
        let squashfs_data = fs::read(&squashfs_path).await?;
        output_file.write_all(&squashfs_data).await?;
        
        // Make executable
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = output_file.metadata().await?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(output, perms).await?;
        }
        
        Ok(())
    }
}

impl Default for AppImageBuilder {
    fn default() -> Self {
        Self::new()
    }
}