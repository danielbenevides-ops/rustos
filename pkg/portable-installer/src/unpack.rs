//! Package unpacking.

use std::path::{Path, PathBuf};
use portable_core::{Error, Result};
use tokio::fs;
use tokio::process::Command;
use tempfile::TempDir;

/// Unpack options
#[derive(Debug, Clone)]
pub struct UnpackOptions {
    pub target_dir: PathBuf,
    pub overwrite: bool,
    pub preserve_permissions: bool,
    pub strip_components: usize,
}

impl Default for UnpackOptions {
    fn default() -> Self {
        Self {
            target_dir: PathBuf::from("/opt"),
            overwrite: false,
            preserve_permissions: true,
            strip_components: 0,
        }
    }
}

/// Unpacker
pub struct Unpacker {
    options: UnpackOptions,
}

impl Unpacker {
    pub fn new(options: UnpackOptions) -> Self {
        Self { options }
    }

    /// Unpack AppImage
    pub async fn unpack_appimage(&self, source: &Path, target: &Path) -> Result<()> {
        // AppImage is a squashfs with a bootstrap
        // Find squashfs offset
        let offset = self.find_squashfs_offset(source).await?;
        
        // Mount squashfs
        let temp_dir = TempDir::new()?;
        let mount_point = temp_dir.path().join("mnt");
        fs::create_dir_all(&mount_point).await?;

        let output = Command::new("mount")
            .args(["-o", &format!("loop,ro,offset={}", offset), source.to_str().unwrap(), mount_point.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Mount failed: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Mount failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Copy to target
        self.copy_dir(&mount_point, target).await?;

        // Unmount
        let _ = Command::new("umount").arg(&mount_point).output().await;

        Ok(())
    }

    /// Unpack Flatpak
    pub async fn unpack_flatpak(&self, source: &Path, target: &Path) -> Result<()> {
        // Flatpak is an OSTree repo or bundle
        // Use flatpak build-export or ostree checkout
        let temp_dir = TempDir::new()?;
        
        // Extract bundle if needed
        if source.extension().and_then(|s| s.to_str()) == Some("flatpak") {
            let output = Command::new("tar")
                .args(["-xzf", source.to_str().unwrap(), "-C", temp_dir.path().to_str().unwrap()])
                .output()
                .await
                .map_err(|e| Error::Internal(format!("Tar extract failed: {}", e)))?;

            if !output.status.success() {
                return Err(Error::Internal(format!("Extract failed: {}", String::from_utf8_lossy(&output.stderr))));
            }
        }

        // Checkout from OSTree
        let output = Command::new("ostree")
            .args(["checkout", "--repo", temp_dir.path().to_str().unwrap(), "app/com.example.App/x86_64/stable", "files"])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("OSTree checkout failed: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Checkout failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Copy files
        let files_dir = temp_dir.path().join("files");
        self.copy_dir(&files_dir, target).await?;

        Ok(())
    }

    /// Unpack Snap
    pub async fn unpack_snap(&self, source: &Path, target: &Path) -> Result<()> {
        // Snap is a squashfs
        let temp_dir = TempDir::new()?;
        
        let output = Command::new("unsquashfs")
            .args(["-d", temp_dir.path().to_str().unwrap(), source.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Unsquashfs failed: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Unsquashfs failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Copy from squashfs-root
        let snap_root = temp_dir.path().join("squashfs-root");
        self.copy_dir(&snap_root, target).await?;

        Ok(())
    }

    /// Unpack XBPS
    pub async fn unpack_xbps(&self, source: &Path, target: &Path) -> Result<()> {
        // XBPS is an ar archive with data.tar.xz
        let temp_dir = TempDir::new()?;
        
        let output = Command::new("ar")
            .args(["x", source.to_str().unwrap()])
            .current_dir(temp_dir.path())
            .output()
            .await
            .map_err(|e| Error::Internal(format!("ar extract failed: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("ar extract failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Find and extract data.tar.xz
        for entry in fs::read_dir(temp_dir.path()).await? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("data.tar") {
                let data_file = entry.path();
                self.extract_tar(&data_file, target).await?;
                break;
            }
        }

        Ok(())
    }

    /// Unpack portable format
    pub async fn unpack_portable(&self, source: &Path, target: &Path) -> Result<()> {
        // Portable format is a custom archive
        // This would use the portable format reader
        Err(Error::Unsupported("Portable format unpacking not implemented".into()))
    }

    async fn find_squashfs_offset(&self, path: &Path) -> Result<u64> {
        let mut file = fs::File::open(path).await?;
        let mut buffer = [0u8; 4096];
        let mut offset = 0;
        
        use tokio::io::AsyncReadExt;
        loop {
            let n = file.read(&mut buffer).await?;
            if n == 0 { break; }
            
            for i in 0..n.saturating_sub(3) {
                if &buffer[i..i+4] == b"hsqs" || &buffer[i..i+4] == b"sqsh" {
                    return Ok(offset + i as u64);
                }
            }
            offset += n as u64;
        }
        
        Err(Error::Internal("No squashfs found".into()))
    }

    async fn copy_dir(&self, source: &Path, target: &Path) -> Result<()> {
        fs::create_dir_all(target).await?;
        
        let mut entries = fs::read_dir(source).await?;
        while let Some(entry) = entries.next_entry().await? {
            let src_path = entry.path();
            let dst_path = target.join(entry.file_name());
            
            if src_path.is_dir() {
                self.copy_dir(&src_path, &dst_path).await?;
            } else {
                fs::copy(&src_path, &dst_path).await?;
            }
        }
        
        Ok(())
    }

    async fn extract_tar(&self, tar_path: &Path, target: &Path) -> Result<()> {
        let file = fs::File::open(tar_path).await?;
        
        let decoder: Box<dyn tokio::io::AsyncRead + Send + Unpin> = if tar_path.extension().and_then(|s| s.to_str()) == Some("xz") {
            Box::new(tokio::io::BufReader::new(xz2::read::XzDecoder::new(file)))
        } else if tar_path.extension().and_then(|s| s.to_str()) == Some("gz") {
            Box::new(tokio::io::BufReader::new(flate2::read::GzDecoder::new(file)))
        } else if tar_path.extension().and_then(|s| s.to_str()) == Some("bz2") {
            Box::new(tokio::io::BufReader::new(bzip2::read::BzDecoder::new(file)))
        } else {
            Box::new(tokio::io::BufReader::new(file))
        };

        let mut archive = tar::Archive::new(decoder);
        archive.unpack(target)
            .map_err(|e| Error::Internal(format!("Tar unpack failed: {}", e)))?;
        
        Ok(())
    }
}