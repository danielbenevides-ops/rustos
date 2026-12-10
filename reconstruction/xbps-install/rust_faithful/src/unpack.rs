//! Package unpacking for xbps-install
//!
//! This module handles extracting package tarballs to the root directory,
//! preserving permissions, ownership, and handling special files.

use crate::xbps::{PlistDictionary, Handle};
use crate::error::{Result, XbpsInstallError};
use std::fs;
use std::io::Read;
use std::path::Path;
use tar::Archive;
use flate2::read::GzDecoder;
use bzip2::read::BzDecoder;
use xz2::read::XzDecoder;
use zstd::stream::read::Decoder as ZstdDecoder;

const XBPS_PKG_META: &str = "pkg.plist";
const XBPS_PKG_CONTENTS: &str = "contents.plist";
const XBPS_PKG_FILES: &str = "files.plist";

/// Unpack a package to the root directory
pub fn unpack_package(handle: &mut Handle, pkg_path: &Path, pkgver: &str) -> Result<()> {
    let rootdir = Path::new(&handle.rootdir);
    
    // Read entire package file into memory (like xbps-rindex does)
    let mut file = fs::File::open(pkg_path)?;
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    
    // Detect compression format
    let compression = detect_compression(&data).unwrap_or("none");
    
    // Decompress if needed
    let tar_data = decompress_data(&data, compression)?;
    
    // Create archive from decompressed data
    let cursor = std::io::Cursor::new(tar_data.clone());
    let mut archive = Archive::new(cursor);
    
    // First, extract metadata (pkg.plist, contents.plist, files.plist)
    let mut _pkg_meta = None;
    let mut _contents = None;
    let mut files_dict = None;
    
    for entry in archive.entries().map_err(|e| XbpsInstallError::TarError(e.to_string()))? {
        let mut entry = entry.map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
        let path = entry.path().map_err(|e| XbpsInstallError::TarError(e.to_string()))?.to_string_lossy().to_string();
        
        if path == XBPS_PKG_META || path.ends_with("/pkg.plist") {
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
            let dict = crate::xbps::obj::internalize(&data).ok_or(XbpsInstallError::InvalidPackageFormat("Failed to parse pkg.plist".into()))?;
            _pkg_meta = Some(crate::xbps::dict_to_plist(dict));
        } else if path == XBPS_PKG_CONTENTS || path.ends_with("/contents.plist") {
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
            let dict = crate::xbps::obj::internalize(&data).ok_or(XbpsInstallError::InvalidPackageFormat("Failed to parse contents.plist".into()))?;
            _contents = Some(crate::xbps::dict_to_plist(dict));
        } else if path == XBPS_PKG_FILES || path.ends_with("/files.plist") {
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
            let dict = crate::xbps::obj::internalize(&data).ok_or(XbpsInstallError::InvalidPackageFormat("Failed to parse files.plist".into()))?;
            files_dict = Some(crate::xbps::dict_to_plist(dict));
        }
    }
    
    // Extract files from the same archive (reset cursor)
    let cursor = std::io::Cursor::new(tar_data);
    let mut archive = Archive::new(cursor);
    
    // Extract files
    for entry in archive.entries().map_err(|e| XbpsInstallError::TarError(e.to_string()))? {
        let mut entry = entry.map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
        let path = entry.path().map_err(|e| XbpsInstallError::TarError(e.to_string()))?.to_string_lossy().to_string();
        
        // Skip metadata files
        if path == XBPS_PKG_META || path == XBPS_PKG_CONTENTS || path == XBPS_PKG_FILES {
            continue;
        }
        if path.ends_with("/pkg.plist") || path.ends_with("/contents.plist") || path.ends_with("/files.plist") {
            continue;
        }
        
        // Determine destination path
        let dest_path = rootdir.join(&path);
        
        // Create parent directories
        if let Some(parent) = dest_path.parent() {
            fs::create_dir_all(parent)?;
        }
        
        // Extract based on file type (header borrow ends immediately so entry can be copied)
        let entry_type = entry.header().entry_type();

        if entry_type.is_file() {
            // Read header metadata before taking a mutable borrow of entry for the copy.
            #[cfg(unix)]
            let (mode, uid, gid) = {
                let header = entry.header();
                (
                    header.mode().map_err(|e| XbpsInstallError::TarError(e.to_string()))?,
                    header.uid().map_err(|e| XbpsInstallError::TarError(e.to_string()))?,
                    header.gid().map_err(|e| XbpsInstallError::TarError(e.to_string()))?,
                )
            };
            // Regular file
            let mut dest_file = fs::File::create(&dest_path)?;
            std::io::copy(&mut entry, &mut dest_file)?;

            // Set permissions
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let perms = fs::Permissions::from_mode(mode);
                fs::set_permissions(&dest_path, perms)?;

                // Set ownership (if running as root)
                if uid != 0 || gid != 0 {
                    let uid = u32::try_from(uid).map_err(|_| {
                        XbpsInstallError::InvalidPackageFormat(format!("uid {uid} does not fit in u32"))
                    })?;
                    let gid = u32::try_from(gid).map_err(|_| {
                        XbpsInstallError::InvalidPackageFormat(format!("gid {gid} does not fit in u32"))
                    })?;
                    let _ = std::os::unix::fs::chown(&dest_path, Some(uid), Some(gid));
                }
            }
            #[cfg(not(unix))]
            {
                // On Windows, we can't easily set Unix permissions
            }
        } else if entry_type.is_dir() {
            // Directory
            fs::create_dir_all(&dest_path)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let header = entry.header();
                let mode = header.mode().map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
                let perms = fs::Permissions::from_mode(mode);
                fs::set_permissions(&dest_path, perms)?;
            }
        } else if entry_type.is_symlink() {
            // Symlink
            let link_target = entry.link_name().map_err(|e| XbpsInstallError::TarError(e.to_string()))?.unwrap_or_default();
            if dest_path.exists() || dest_path.symlink_metadata().is_ok() {
                fs::remove_file(&dest_path)?;
            }
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(&link_target, &dest_path)?;
            }
            #[cfg(windows)]
            {
                // On Windows, create a junction or copy the file
                if let Some(parent) = dest_path.parent() {
                    let target_path = parent.join(&link_target);
                    if target_path.is_dir() {
                        std::os::windows::fs::symlink_dir(&target_path, &dest_path)?;
                    } else if target_path.is_file() {
                        std::os::windows::fs::symlink_file(&target_path, &dest_path)?;
                    }
                }
            }
        } else if entry_type.is_hard_link() {
            // Hard link
            let link_target = entry.link_name().map_err(|e| XbpsInstallError::TarError(e.to_string()))?.unwrap_or_default();
            let target_path = rootdir.join(&link_target);
            if dest_path.exists() || dest_path.symlink_metadata().is_ok() {
                fs::remove_file(&dest_path)?;
            }
            fs::hard_link(&target_path, &dest_path)?;
        } else if entry_type.is_fifo() {
            // FIFO - Unix only
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                let header = entry.header();
                let mode = header.mode().map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
                unsafe {
                    libc::mkfifo(dest_path.to_string_lossy().as_ptr() as *const i8, mode);
                }
            }
        } else if entry_type.is_block_special() || entry_type.is_character_special() {
            // Device nodes - Unix only
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                let header = entry.header();
                let mode = header.mode().map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
                let major = header.device_major()
                    .map_err(|e| XbpsInstallError::TarError(e.to_string()))?
                    .ok_or_else(|| XbpsInstallError::InvalidPackageFormat(
                        format!("device entry {path} has no major number")))?;
                let minor = header.device_minor()
                    .map_err(|e| XbpsInstallError::TarError(e.to_string()))?
                    .ok_or_else(|| XbpsInstallError::InvalidPackageFormat(
                        format!("device entry {path} has no minor number")))?;
                let rdev = libc::makedev(major, minor);
                unsafe {
                    libc::mknod(dest_path.to_string_lossy().as_ptr() as *const i8, mode, rdev);
                }
            }
        }
    }
    
    // Update pkgdb with file information
    if let Some(files) = files_dict {
        update_pkgdb_files(handle, pkgver, &files)?;
    }
    
    Ok(())
}

/// Detect compression format from magic bytes
fn detect_compression(data: &[u8]) -> Option<&'static str> {
    if data.len() < 4 {
        return None;
    }
    // zstd: 0x28 0xb5 0x2f 0xfd (little-endian magic)
    if data[0..4] == [0x28, 0xb5, 0x2f, 0xfd] {
        return Some("zstd");
    }
    // gzip: 0x1f 0x8b
    if data[0..2] == [0x1f, 0x8b] {
        return Some("gzip");
    }
    // bzip2: 0x42 0x5a 0x68 ("BZh")
    if data[0..3] == [0x42, 0x5a, 0x68] {
        return Some("bzip2");
    }
    // xz: 0xfd 0x37 0x7a 0x58 0x5a 0x00 ("\xfd7zXZ\0")
    if data.len() >= 6 && data[0..6] == [0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00] {
        return Some("xz");
    }
    // lz4: 0x04 0x22 0x4d 0x18 (little-endian magic for lz4 frame)
    if data[0..4] == [0x04, 0x22, 0x4d, 0x18] {
        return Some("lz4");
    }
    // Also check for legacy lz4 magic: 0x02 0x21 0x4c 0x18
    if data[0..4] == [0x02, 0x21, 0x4c, 0x18] {
        return Some("lz4");
    }
    None
}

/// Decompress data based on compression format
fn decompress_data(data: &[u8], format: &str) -> Result<Vec<u8>> {
    use std::io::Cursor;
    
    match format {
        "zstd" => {
            let mut decoder = ZstdDecoder::new(Cursor::new(data))?;
            let mut decompressed = Vec::new();
            std::io::copy(&mut decoder, &mut decompressed)?;
            Ok(decompressed)
        }
        "gzip" => {
            let mut decoder = GzDecoder::new(Cursor::new(data));
            let mut decompressed = Vec::new();
            std::io::copy(&mut decoder, &mut decompressed)?;
            Ok(decompressed)
        }
        "bzip2" => {
            let mut decoder = BzDecoder::new(Cursor::new(data));
            let mut decompressed = Vec::new();
            std::io::copy(&mut decoder, &mut decompressed)?;
            Ok(decompressed)
        }
        "xz" => {
            let mut decoder = XzDecoder::new(Cursor::new(data));
            let mut decompressed = Vec::new();
            std::io::copy(&mut decoder, &mut decompressed)?;
            Ok(decompressed)
        }
        "lz4" => {
            let mut decoder = lz4_flex::frame::FrameDecoder::new(Cursor::new(data));
            let mut decompressed = Vec::new();
            std::io::copy(&mut decoder, &mut decompressed)?;
            Ok(decompressed)
        }
        "none" | _ => {
            // No compression, return data as-is
            Ok(data.to_vec())
        }
    }
}

/// Update pkgdb with file information for a package
fn update_pkgdb_files(handle: &mut Handle, pkgver: &str, files: &PlistDictionary) -> Result<()> {
    let _ = handle.pkgdb_lock();
    
    if let Some(pkgdb) = handle.pkgdb.as_mut() {
        if let Some(pkg_dict) = pkgdb.get_mut(pkgver).and_then(|v| v.as_dictionary_mut()) {
            pkg_dict.insert("files".to_string(), plist::Value::Dictionary(files.clone()));
        }
    }
    
    Ok(())
}

/// Remove package files from the filesystem
pub fn remove_package_files(handle: &mut Handle, pkgver: &str) -> Result<()> {
    // Get file list from pkgdb
    let _ = handle.pkgdb_init();
    let _ = handle.pkgdb_lock();
    
    let files = if let Some(pkgdb) = &handle.pkgdb {
        if let Some(pkg_dict) = pkgdb.get(pkgver).and_then(|v| v.as_dictionary()) {
            pkg_dict.get("files").and_then(|v| v.as_dictionary()).cloned()
        } else {
            None
        }
    } else {
        None
    };
    
    let Some(files) = files else {
        return Ok(()); // No files recorded
    };
    
    let rootdir = Path::new(&handle.rootdir);
    
    // Remove files in reverse order (files before directories)
    let mut file_list: Vec<String> = files.keys().cloned().collect();
    file_list.sort_by(|a, b| {
        // Directories last
        let a_is_dir = a.ends_with('/');
        let b_is_dir = b.ends_with('/');
        match (a_is_dir, b_is_dir) {
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            _ => a.cmp(b),
        }
    });
    
    for file in file_list {
        let file_path = rootdir.join(&file);
        
        // Check if file belongs to another package
        if is_file_owned_by_other(&handle, &file, pkgver)? {
            continue; // Skip, owned by another package
        }
        
        // Remove the file
        if file_path.symlink_metadata().is_ok() {
            if file_path.is_dir() {
                // Only remove empty directories
                if fs::read_dir(&file_path).map(|d| d.count() == 0).unwrap_or(false) {
                    fs::remove_dir(&file_path).ok();
                }
            } else {
                fs::remove_file(&file_path).ok();
            }
        }
    }
    
    Ok(())
}

/// Check if a file is owned by another installed package
fn is_file_owned_by_other(handle: &Handle, file: &str, exclude_pkgver: &str) -> Result<bool> {
    if let Some(pkgdb) = &handle.pkgdb {
        for (key, val) in pkgdb {
            if key == exclude_pkgver {
                continue;
            }
            if let Some(pkg_dict) = val.as_dictionary() {
                if pkg_dict.get("state").and_then(|v| v.as_string()) == Some("installed") {
                    if let Some(files) = pkg_dict.get("files").and_then(|v| v.as_dictionary()) {
                        if files.contains_key(file) {
                            return Ok(true);
                        }
                    }
                }
            }
        }
    }
    
    Ok(false)
}

/// Verify package integrity
pub fn verify_package(pkg_path: &Path) -> Result<PlistDictionary> {
    let mut file = fs::File::open(pkg_path)?;
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    
    let compression = detect_compression(&data).unwrap_or("none");
    let tar_data = decompress_data(&data, compression)?;
    
    let cursor = std::io::Cursor::new(tar_data);
    let mut archive = Archive::new(cursor);
    
    for entry in archive.entries().map_err(|e| XbpsInstallError::TarError(e.to_string()))? {
        let mut entry = entry.map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
        let path = entry.path().map_err(|e| XbpsInstallError::TarError(e.to_string()))?.to_string_lossy().to_string();
        
        if path == XBPS_PKG_META || path.ends_with("/pkg.plist") {
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
            let dict = crate::xbps::obj::internalize(&data).ok_or(XbpsInstallError::InvalidPackageFormat("Failed to parse pkg.plist".into()))?;
            return Ok(crate::xbps::dict_to_plist(dict));
        }
    }
    
    Err(XbpsInstallError::InvalidPackageFormat("pkg.plist not found in package".into()))
}

/// Extract package metadata without installing
pub fn extract_package_metadata(pkg_path: &Path) -> Result<(PlistDictionary, PlistDictionary, PlistDictionary)> {
    let mut file = fs::File::open(pkg_path)?;
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    
    let compression = detect_compression(&data).unwrap_or("none");
    let tar_data = decompress_data(&data, compression)?;
    
    let cursor = std::io::Cursor::new(tar_data);
    let mut archive = Archive::new(cursor);
    
    let mut pkg_meta = None;
    let mut contents = None;
    let mut files_dict = None;
    
    for entry in archive.entries().map_err(|e| XbpsInstallError::TarError(e.to_string()))? {
        let mut entry = entry.map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
        let path = entry.path().map_err(|e| XbpsInstallError::TarError(e.to_string()))?.to_string_lossy().to_string();
        
        if path == XBPS_PKG_META || path.ends_with("/pkg.plist") {
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
            let dict = crate::xbps::obj::internalize(&data).ok_or(XbpsInstallError::InvalidPackageFormat("Failed to parse pkg.plist".into()))?;
            pkg_meta = Some(crate::xbps::dict_to_plist(dict));
        } else if path == XBPS_PKG_CONTENTS || path.ends_with("/contents.plist") {
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
            let dict = crate::xbps::obj::internalize(&data).ok_or(XbpsInstallError::InvalidPackageFormat("Failed to parse contents.plist".into()))?;
            contents = Some(crate::xbps::dict_to_plist(dict));
        } else if path == XBPS_PKG_FILES || path.ends_with("/files.plist") {
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|e| XbpsInstallError::TarError(e.to_string()))?;
            let dict = crate::xbps::obj::internalize(&data).ok_or(XbpsInstallError::InvalidPackageFormat("Failed to parse files.plist".into()))?;
            files_dict = Some(crate::xbps::dict_to_plist(dict));
        }
    }
    
    let pkg_meta = pkg_meta.ok_or(XbpsInstallError::InvalidPackageFormat("pkg.plist not found".into()))?;
    let contents = contents.ok_or(XbpsInstallError::InvalidPackageFormat("contents.plist not found".into()))?;
    let files_dict = files_dict.ok_or(XbpsInstallError::InvalidPackageFormat("files.plist not found".into()))?;
    
    Ok((pkg_meta, contents, files_dict))
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_open_package_reader() {
        // Test would require actual package files
    }
}