//! Microcode Loading
//!
//! Handles Intel and AMD microcode loading for early CPU microcode updates

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MicrocodeVendor {
    Intel,
    Amd,
}

#[derive(Debug, Clone)]
pub struct MicrocodeFile {
    pub vendor: MicrocodeVendor,
    pub source_path: PathBuf,
    pub destination_path: PathBuf,
    pub size: u64,
    pub version: String,
    pub date: String,
    pub cpu_signatures: Vec<String>,
}

pub struct MicrocodeCollector {
    intel_paths: Vec<PathBuf>,
    amd_paths: Vec<PathBuf>,
    force_vendor: Option<MicrocodeVendor>,
}

impl MicrocodeCollector {
    pub fn new() -> Self {
        Self {
            intel_paths: vec![
                PathBuf::from("/usr/lib/firmware/intel-ucode"),
                PathBuf::from("/lib/firmware/intel-ucode"),
                PathBuf::from("/boot/intel-ucode.img"),
            ],
            amd_paths: vec![
                PathBuf::from("/usr/lib/firmware/amd-ucode"),
                PathBuf::from("/lib/firmware/amd-ucode"),
                PathBuf::from("/boot/amd-ucode.img"),
            ],
            force_vendor: None,
        }
    }

    pub fn force_vendor(mut self, vendor: MicrocodeVendor) -> Self {
        self.force_vendor = Some(vendor);
        self
    }

    pub fn add_intel_path<P: AsRef<Path>>(&mut self, path: P) {
        self.intel_paths.push(path.as_ref().to_path_buf());
    }

    pub fn add_amd_path<P: AsRef<Path>>(&mut self, path: P) {
        self.amd_paths.push(path.as_ref().to_path_buf());
    }

    pub fn collect(&self) -> Result<Vec<MicrocodeFile>> {
        let mut microcode_files = Vec::new();

        // Collect Intel microcode
        if self.force_vendor != Some(MicrocodeVendor::Amd) {
            microcode_files.extend(self.collect_intel()?);
        }

        // Collect AMD microcode
        if self.force_vendor != Some(MicrocodeVendor::Intel) {
            microcode_files.extend(self.collect_amd()?);
        }

        Ok(microcode_files)
    }

    fn collect_intel(&self) -> Result<Vec<MicrocodeFile>> {
        let mut files = Vec::new();

        for path in &self.intel_paths {
            if path.is_dir() {
                // Directory with individual microcode files
                files.extend(self.scan_intel_directory(path)?);
            } else if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("img") {
                // Pre-built initrd image
                files.push(self.create_microcode_entry(
                    MicrocodeVendor::Intel,
                    path,
                    "intel-ucode.img",
                )?);
            }
        }

        Ok(files)
    }

    fn collect_amd(&self) -> Result<Vec<MicrocodeFile>> {
        let mut files = Vec::new();

        for path in &self.amd_paths {
            if path.is_dir() {
                files.extend(self.scan_amd_directory(path)?);
            } else if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("img") {
                files.push(self.create_microcode_entry(
                    MicrocodeVendor::Amd,
                    path,
                    "amd-ucode.img",
                )?);
            }
        }

        Ok(files)
    }

    fn scan_intel_directory(&self, dir: &Path) -> Result<Vec<MicrocodeFile>> {
        let mut files = Vec::new();

        if !dir.exists() {
            return Ok(files);
        }

        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_file() {
                // Intel microcode files are typically named like "06-3d-03"
                if let Some(file_name) = path.file_name().and_then(|s| s.to_str()) {
                    if Self::is_intel_microcode_file(file_name) {
                        files.push(self.create_microcode_entry(
                            MicrocodeVendor::Intel,
                            &path,
                            &format!("intel-ucode/{}", file_name),
                        )?);
                    }
                }
            }
        }

        Ok(files)
    }

    fn scan_amd_directory(&self, dir: &Path) -> Result<Vec<MicrocodeFile>> {
        let mut files = Vec::new();

        if !dir.exists() {
            return Ok(files);
        }

        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_file() {
                // AMD microcode files are typically named like "microcode_amd_fam17h.bin"
                if let Some(file_name) = path.file_name().and_then(|s| s.to_str()) {
                    if Self::is_amd_microcode_file(file_name) {
                        files.push(self.create_microcode_entry(
                            MicrocodeVendor::Amd,
                            &path,
                            &format!("amd-ucode/{}", file_name),
                        )?);
                    }
                }
            }
        }

        Ok(files)
    }

    fn is_intel_microcode_file(name: &str) -> bool {
        // Intel microcode files: family-model-stepping (e.g., 06-3d-03)
        // Or with .bin extension
        name.contains('-') && name.chars().next().map(|c| c.is_ascii_hexdigit()).unwrap_or(false)
    }

    fn is_amd_microcode_file(name: &str) -> bool {
        // AMD microcode files: microcode_amd_*.bin
        name.starts_with("microcode_amd_") && name.ends_with(".bin")
    }

    fn create_microcode_entry(
        &self,
        vendor: MicrocodeVendor,
        source: &Path,
        dest_name: &str,
    ) -> Result<MicrocodeFile> {
        let metadata = fs::metadata(source)?;
        let (version, date, cpu_signatures) = self.parse_microcode_metadata(vendor, source)?;

        Ok(MicrocodeFile {
            vendor,
            source_path: source.to_path_buf(),
            destination_path: PathBuf::from("kernel/x86/microcode").join(dest_name),
            size: metadata.len(),
            version,
            date,
            cpu_signatures,
        })
    }

    fn parse_microcode_metadata(
        &self,
        vendor: MicrocodeVendor,
        path: &Path,
    ) -> Result<(String, String, Vec<String>)> {
        match vendor {
            MicrocodeVendor::Intel => self.parse_intel_microcode(path),
            MicrocodeVendor::Amd => self.parse_amd_microcode(path),
        }
    }

    fn parse_intel_microcode(&self, path: &Path) -> Result<(String, String, Vec<String>)> {
        // Use iucode_tool if available, otherwise parse manually
        if let Ok(output) =
            std::process::Command::new("iucode_tool").args(["-l", &path.to_string_lossy()]).output()
        {
            let output_str = String::from_utf8_lossy(&output.stdout);
            return self.parse_iucode_tool_output(&output_str);
        }

        // Fallback: basic parsing
        let data = fs::read(path)?;
        if data.len() >= 48 {
            // Intel microcode header is 48 bytes
            let version = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
            let date = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
            let sig = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);

            return Ok((
                format!("0x{:08x}", version),
                format!("{:08x}", date),
                vec![format!("0x{:08x}", sig)],
            ));
        }

        Ok(("unknown".to_string(), "unknown".to_string(), Vec::new()))
    }

    fn parse_amd_microcode(&self, path: &Path) -> Result<(String, String, Vec<String>)> {
        // AMD microcode parsing
        let data = fs::read(path)?;
        if data.len() >= 52 {
            // AMD microcode container format
            let version = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
            let date = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);

            return Ok((format!("0x{:08x}", version), format!("{:08x}", date), Vec::new()));
        }

        Ok(("unknown".to_string(), "unknown".to_string(), Vec::new()))
    }

    fn parse_iucode_tool_output(&self, output: &str) -> Result<(String, String, Vec<String>)> {
        let mut version = "unknown".to_string();
        let mut date = "unknown".to_string();
        let mut signatures = Vec::new();

        for line in output.lines() {
            if line.contains("microcode version:") {
                version = line.split(':').nth(1).unwrap_or("").trim().to_string();
            } else if line.contains("date:") {
                date = line.split(':').nth(1).unwrap_or("").trim().to_string();
            } else if line.contains("cpu signature:") {
                let sig = line.split(':').nth(1).unwrap_or("").trim();
                signatures.push(sig.to_string());
            }
        }

        Ok((version, date, signatures))
    }

    pub fn create_combined_initrd(&self, output: &Path) -> Result<()> {
        let microcode_files = self.collect()?;

        if microcode_files.is_empty() {
            anyhow::bail!("No microcode files found");
        }

        // For now, write the first microcode file as the initrd
        // In production, this should create a proper combined cpio archive
        let first = &microcode_files[0];
        fs::copy(&first.source_path, output)
            .context("Failed to create combined microcode initrd")?;

        Ok(())
    }

    pub fn copy_to_initramfs(&self, microcode_files: &[MicrocodeFile], root: &Path) -> Result<()> {
        for mc in microcode_files {
            let dest = root.join(&mc.destination_path);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("Failed to create directory {}", parent.display()))?;
            }
            fs::copy(&mc.source_path, &dest).with_context(|| {
                format!("Failed to copy {} to {}", mc.source_path.display(), dest.display())
            })?;
        }
        Ok(())
    }
}

impl Default for MicrocodeCollector {
    fn default() -> Self {
        Self::new()
    }
}

// Auto-detect CPU vendor
pub fn detect_cpu_vendor() -> Option<MicrocodeVendor> {
    // Try /proc/cpuinfo
    if let Ok(content) = fs::read_to_string("/proc/cpuinfo") {
        for line in content.lines() {
            if line.starts_with("vendor_id") {
                if line.contains("GenuineIntel") {
                    return Some(MicrocodeVendor::Intel);
                } else if line.contains("AuthenticAMD") {
                    return Some(MicrocodeVendor::Amd);
                }
            }
        }
    }

    // Try lscpu
    if let Ok(output) = std::process::Command::new("lscpu").output() {
        let output_str = String::from_utf8_lossy(&output.stdout);
        if output_str.contains("GenuineIntel") {
            return Some(MicrocodeVendor::Intel);
        } else if output_str.contains("AuthenticAMD") {
            return Some(MicrocodeVendor::Amd);
        }
    }

    None
}

// Generate early initramfs with microcode
pub fn generate_early_initramfs(output: &Path, vendor: Option<MicrocodeVendor>) -> Result<()> {
    let collector = MicrocodeCollector::new();

    let vendor = vendor.or_else(detect_cpu_vendor);
    let collector = match vendor {
        Some(MicrocodeVendor::Intel) => collector.force_vendor(MicrocodeVendor::Intel),
        Some(MicrocodeVendor::Amd) => collector.force_vendor(MicrocodeVendor::Amd),
        None => collector,
    };

    collector.create_combined_initrd(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_intel_microcode_file() {
        assert!(MicrocodeCollector::is_intel_microcode_file("06-3d-03"));
        assert!(MicrocodeCollector::is_intel_microcode_file("06-4e-03.bin"));
        assert!(!MicrocodeCollector::is_intel_microcode_file("microcode_amd.bin"));
        assert!(!MicrocodeCollector::is_intel_microcode_file("README"));
    }

    #[test]
    fn test_is_amd_microcode_file() {
        assert!(MicrocodeCollector::is_amd_microcode_file("microcode_amd_fam17h.bin"));
        assert!(MicrocodeCollector::is_amd_microcode_file("microcode_amd_fam19h.bin"));
        assert!(!MicrocodeCollector::is_amd_microcode_file("06-3d-03"));
        assert!(!MicrocodeCollector::is_amd_microcode_file("README"));
    }

    #[test]
    fn test_detect_cpu_vendor() {
        // This may return None in test environment
        let vendor = detect_cpu_vendor();
        if let Some(v) = vendor {
            assert!(matches!(v, MicrocodeVendor::Intel | MicrocodeVendor::Amd));
        }
    }
}
