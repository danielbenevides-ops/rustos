//! Architecture-specific functionality

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Architecture {
    X86_64,
    X86,
    Arm64,
    Arm,
    RiscV64,
    PowerPC64LE,
    S390x,
    Mips64,
    Mips64EL,
}

impl Architecture {
    pub fn current() -> Self {
        #[cfg(target_arch = "x86_64")]
        return Architecture::X86_64;
        #[cfg(target_arch = "x86")]
        return Architecture::X86;
        #[cfg(target_arch = "aarch64")]
        return Architecture::Arm64;
        #[cfg(target_arch = "arm")]
        return Architecture::Arm;
        #[cfg(target_arch = "riscv64")]
        return Architecture::RiscV64;
        #[cfg(target_arch = "powerpc64")]
        return Architecture::PowerPC64LE;
        #[cfg(target_arch = "s390x")]
        return Architecture::S390x;
        #[cfg(target_arch = "mips64")]
        return Architecture::Mips64;
        #[cfg(target_arch = "mips64")]
        return Architecture::Mips64EL;
        #[cfg(not(any(
            target_arch = "x86_64",
            target_arch = "x86",
            target_arch = "aarch64",
            target_arch = "arm",
            target_arch = "riscv64",
            target_arch = "powerpc64",
            target_arch = "s390x",
            target_arch = "mips64",
        )))]
        return Architecture::X86_64; // fallback
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "x86_64" | "amd64" => Some(Architecture::X86_64),
            "x86" | "i386" | "i686" => Some(Architecture::X86),
            "aarch64" | "arm64" => Some(Architecture::Arm64),
            "arm" | "armhf" | "armel" => Some(Architecture::Arm),
            "riscv64" => Some(Architecture::RiscV64),
            "ppc64le" | "powerpc64le" => Some(Architecture::PowerPC64LE),
            "s390x" => Some(Architecture::S390x),
            "mips64" => Some(Architecture::Mips64),
            "mips64el" => Some(Architecture::Mips64EL),
            _ => None,
        }
    }

    pub fn kernel_arch(&self) -> &'static str {
        match self {
            Architecture::X86_64 => "x86_64",
            Architecture::X86 => "x86",
            Architecture::Arm64 => "arm64",
            Architecture::Arm => "arm",
            Architecture::RiscV64 => "riscv",
            Architecture::PowerPC64LE => "powerpc",
            Architecture::S390x => "s390",
            Architecture::Mips64 => "mips",
            Architecture::Mips64EL => "mips",
        }
    }

    pub fn module_suffix(&self) -> &'static str {
        ".ko"
    }

    pub fn microcode_files(&self) -> Vec<&'static str> {
        match self {
            Architecture::X86_64 | Architecture::X86 => vec!["intel-ucode.img", "amd-ucode.img"],
            _ => vec![],
        }
    }

    pub fn default_kernel_cmdline(&self) -> &'static str {
        match self {
            Architecture::X86_64 | Architecture::X86 => "quiet",
            _ => "",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Microcode {
    pub intel_path: Option<PathBuf>,
    pub amd_path: Option<PathBuf>,
}

impl Microcode {
    pub fn detect() -> Self {
        let mut microcode = Self {
            intel_path: None,
            amd_path: None,
        };

        // Check common locations
        let intel_paths = [
            "/boot/intel-ucode.img",
            "/lib/firmware/intel-ucode.img",
            "/usr/lib/firmware/intel-ucode.img",
        ];
        for path in &intel_paths {
            if std::path::Path::new(path).exists() {
                microcode.intel_path = Some(PathBuf::from(path));
                break;
            }
        }

        let amd_paths = [
            "/boot/amd-ucode.img",
            "/lib/firmware/amd-ucode.img",
            "/usr/lib/firmware/amd-ucode.img",
        ];
        for path in &amd_paths {
            if std::path::Path::new(path).exists() {
                microcode.amd_path = Some(PathBuf::from(path));
                break;
            }
        }

        microcode
    }

    pub fn has_microcode(&self) -> bool {
        self.intel_path.is_some() || self.amd_path.is_some()
    }

    pub fn combined_path(&self, output_dir: &std::path::Path) -> Option<PathBuf> {
        if !self.has_microcode() {
            return None;
        }

        let combined = output_dir.join("early-microcode.cpio");
        
        // Create combined microcode cpio
        use std::io::Write;
        let mut cpio = Vec::new();
        
        if let Some(intel) = &self.intel_path {
            if let Ok(data) = std::fs::read(intel) {
                // Add to cpio (simplified)
                cpio.extend_from_slice(&data);
            }
        }
        
        if let Some(amd) = &self.amd_path {
            if let Ok(data) = std::fs::read(amd) {
                cpio.extend_from_slice(&data);
            }
        }

        if !cpio.is_empty() {
            std::fs::write(&combined, cpio).ok()?;
            Some(combined)
        } else {
            None
        }
    }
}