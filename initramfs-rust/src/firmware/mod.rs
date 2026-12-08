//! Firmware Handling
//!
//! Copies firmware files from /usr/lib/firmware to initramfs

use anyhow::{Context, Result};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::fs;
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct FirmwareFile {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub size: u64,
}

pub struct FirmwareCollector {
    firmware_dirs: Vec<PathBuf>,
    included_firmware: HashSet<String>,
    excluded_patterns: Vec<String>,
}

impl FirmwareCollector {
    pub fn new() -> Self {
        Self {
            firmware_dirs: vec![
                PathBuf::from("/usr/lib/firmware"),
                PathBuf::from("/lib/firmware"),
                PathBuf::from("/usr/local/lib/firmware"),
            ],
            included_firmware: HashSet::new(),
            excluded_patterns: vec![
                "*.orig".to_string(),
                "*.bak".to_string(),
                "*~".to_string(),
            ],
        }
    }

    pub fn add_firmware_dir<P: AsRef<Path>>(&mut self, dir: P) {
        self.firmware_dirs.push(dir.as_ref().to_path_buf());
    }

    pub fn include_firmware(&mut self, name: &str) {
        self.included_firmware.insert(name.to_string());
    }

    pub fn include_firmware_list(&mut self, names: &[String]) {
        for name in names {
            self.include_firmware(name);
        }
    }

    pub fn exclude_pattern(&mut self, pattern: &str) {
        self.excluded_patterns.push(pattern.to_string());
    }

    pub fn collect(&self, required_firmware: &[String]) -> Result<Vec<FirmwareFile>> {
        let mut firmware_files = Vec::new();
        let mut seen = HashSet::new();

        // Add explicitly required firmware
        for fw in required_firmware {
            if let Some(file) = self.find_firmware(fw)? {
                if seen.insert(file.destination.clone()) {
                    firmware_files.push(file);
                }
            }
        }

        // Add explicitly included firmware
        for fw in &self.included_firmware {
            if let Some(file) = self.find_firmware(fw)? {
                if seen.insert(file.destination.clone()) {
                    firmware_files.push(file);
                }
            }
        }

        Ok(firmware_files)
    }

    pub fn collect_all(&self) -> Result<Vec<FirmwareFile>> {
        let mut firmware_files = Vec::new();

        for dir in &self.firmware_dirs {
            if !dir.exists() {
                continue;
            }

            for entry in WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }

                // Check excluded patterns
                let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
                let excluded = self.excluded_patterns.iter().any(|pat| {
                    Self::match_pattern(name, pat)
                });
                if excluded {
                    continue;
                }

                // Get relative path from firmware root
                let relative = path.strip_prefix(dir).unwrap_or(path);
                let destination = PathBuf::from("lib/firmware").join(relative);

                let metadata = fs::metadata(path)?;
                firmware_files.push(FirmwareFile {
                    source: path.to_path_buf(),
                    destination,
                    size: metadata.len(),
                });
            }
        }

        Ok(firmware_files)
    }

    fn find_firmware(&self, name: &str) -> Result<Option<FirmwareFile>> {
        // Try exact match first
        for dir in &self.firmware_dirs {
            let path = dir.join(name);
            if path.exists() && path.is_file() {
                let relative = path.strip_prefix(dir).unwrap_or(&path);
                let destination = PathBuf::from("lib/firmware").join(relative);
                let metadata = fs::metadata(&path)?;
                return Ok(Some(FirmwareFile {
                    source: path,
                    destination,
                    size: metadata.len(),
                }));
            }
        }

        // Try searching recursively
        for dir in &self.firmware_dirs {
            for entry in WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }

                let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if file_name == name || path.ends_with(name) {
                    let relative = path.strip_prefix(dir).unwrap_or(path);
                    let destination = PathBuf::from("lib/firmware").join(relative);
                    let metadata = fs::metadata(path)?;
                    return Ok(Some(FirmwareFile {
                        source: path.to_path_buf(),
                        destination,
                        size: metadata.len(),
                    }));
                }
            }
        }

        Ok(None)
    }

    fn match_pattern(name: &str, pattern: &str) -> bool {
        if pattern == "*" {
            return true;
        }

        if let Some(prefix) = pattern.strip_suffix('*') {
            return name.starts_with(prefix);
        }

        if let Some(suffix) = pattern.strip_prefix('*') {
            return name.ends_with(suffix);
        }

        name == pattern
    }

    pub fn copy_to_initramfs(&self, firmware_files: &[FirmwareFile], root: &Path) -> Result<()> {
        for fw in firmware_files {
            let dest = root.join(&fw.destination);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("Failed to create directory {}", parent.display()))?;
            }
            fs::copy(&fw.source, &dest)
                .with_context(|| format!("Failed to copy {} to {}", fw.source.display(), dest.display()))?;
        }
        Ok(())
    }
}

impl Default for FirmwareCollector {
    fn default() -> Self {
        Self::new()
    }
}

// Common firmware packages
pub mod known_firmware {
    use std::collections::HashMap;

    pub fn get_firmware_packages() -> HashMap<&'static str, Vec<&'static str>> {
        let mut packages = HashMap::new();

        packages.insert("intel-wifi", vec![
            "iwlwifi-*.ucode",
            "iwlwifi-*.fw",
        ]);

        packages.insert("amd-gpu", vec![
            "amdgpu/*.bin",
            "radeon/*.bin",
        ]);

        packages.insert("nvidia", vec![
            "nvidia/*.bin",
            "nvidia/*.fw",
        ]);

        packages.insert("bluetooth", vec![
            "brcm/*.hcd",
            "intel/ibt-*.bin",
            "qca/*.hcd",
        ]);

        packages.insert("ethernet", vec![
            "e1000e/*.fw",
            "igb/*.fw",
            "ixgbe/*.fw",
            "i40e/*.fw",
            "rtl_nic/*.fw",
            "netronome/*.fw",
            "mellanox/*.fw",
        ]);

        packages.insert("storage", vec![
            "megaraid/*.fw",
            "mpt3sas/*.fw",
            "nvme/*.fw",
        ]);

        packages.insert("audio", vec![
            "intel/sof/*.ri",
            "intel/sof/*.ldc",
            "intel/sof/*.fw",
        ]);

        packages.insert("all", vec![
            "*",
        ]);

        packages
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_match_pattern() {
        assert!(FirmwareCollector::match_pattern("test.fw", "*"));
        assert!(FirmwareCollector::match_pattern("test.fw", "test*"));
        assert!(FirmwareCollector::match_pattern("test.fw", "*.fw"));
        assert!(FirmwareCollector::match_pattern("test.fw", "test.fw"));
        assert!(!FirmwareCollector::match_pattern("test.fw", "other*"));
    }

    #[test]
    fn test_firmware_collector_new() {
        let collector = FirmwareCollector::new();
        assert_eq!(collector.firmware_dirs.len(), 3);
    }
}