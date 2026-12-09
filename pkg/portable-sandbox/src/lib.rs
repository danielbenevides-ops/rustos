//! Sandbox profiles (network, filesystem, IPC) - minimal stub implementation.

pub mod profile;
pub mod engine;

// Re-export core types from portable_core
pub use portable_core::sandbox::{SandboxProfile, SandboxRule, SandboxAction, NetworkAccess, FilesystemAccess, IpcAccess, SeccompProfile, SeccompRule, SeccompAction, LandlockProfile, LandlockRule, LandlockAccess, LandlockRuleType, LandlockAction, ResourceLimits, SandboxInstance, SandboxConfig, EnvRule};

/// Sandbox format handler
pub struct SandboxFormat;

impl SandboxFormat {
    /// Create sandbox profile from package metadata
    pub fn create_profile(package_name: &str, metadata: &portable_core::PackageMetadata) -> portable_core::sandbox::SandboxProfile {
        // Generate profile based on package metadata
        let mut profile = portable_core::sandbox::SandboxProfile::standard(package_name.to_string());
        
        // Customize based on package format
        match metadata.format {
            portable_core::PackageFormat::Flatpak => {
                profile.network = portable_core::sandbox::NetworkAccess::restricted();
                profile.filesystem = portable_core::sandbox::FilesystemAccess::standard();
            }
            portable_core::PackageFormat::Snap => {
                profile.network = portable_core::sandbox::NetworkAccess::restricted();
                profile.filesystem = portable_core::sandbox::FilesystemAccess::standard();
            }
            portable_core::PackageFormat::AppImage => {
                profile.network = portable_core::sandbox::NetworkAccess::unrestricted();
                profile.filesystem = portable_core::sandbox::FilesystemAccess::unrestricted();
            }
            _ => {}
        }

        profile
    }

    /// Apply sandbox profile (placeholder)
    pub fn apply_profile(_profile: &portable_core::sandbox::SandboxProfile) -> portable_core::Result<portable_core::sandbox::SandboxInstance> {
        // Placeholder implementation
        Err(portable_core::Error::Unsupported("Sandbox apply not implemented".into()))
    }
}

/// Predefined sandbox profiles
pub mod presets {
    use portable_core::sandbox::{SandboxProfile, NetworkAccess, FilesystemAccess, IpcAccess, SeccompProfile, LandlockProfile};

    /// Minimal sandbox - deny all by default
    pub fn minimal(name: String) -> SandboxProfile {
        SandboxProfile::minimal(name)
    }

    /// Standard desktop application sandbox
    pub fn desktop(name: String) -> SandboxProfile {
        SandboxProfile::standard(name)
    }

    /// Web browser sandbox (network allowed, restricted filesystem)
    pub fn browser(name: String) -> SandboxProfile {
        let mut profile = SandboxProfile::standard(name);
        profile.network = NetworkAccess::unrestricted();
        profile.filesystem = FilesystemAccess::read_only(vec![
            "/usr".into(),
            "/lib".into(),
            "/lib64".into(),
            "/etc".into(),
        ]);
        profile
    }

    /// Development tool sandbox (read/write to home, network allowed)
    pub fn development(name: String) -> SandboxProfile {
        let mut profile = SandboxProfile::permissive(name);
        profile
    }

    /// Gaming sandbox (GPU access, network, home read/write)
    pub fn gaming(name: String) -> SandboxProfile {
        let mut profile = SandboxProfile::standard(name);
        profile.network = NetworkAccess::unrestricted();
        profile.ipc = IpcAccess::standard();
        profile
    }

    /// Server/service sandbox (network, limited filesystem)
    pub fn server(name: String) -> SandboxProfile {
        let mut profile = SandboxProfile::standard(name);
        profile.network = NetworkAccess::unrestricted();
        profile.filesystem = FilesystemAccess::read_write(
            vec!["/usr".into(), "/lib".into(), "/etc".into(), "/var/lib".into()],
            vec!["/var/lib".into(), "/tmp".into(), "/var/tmp".into()],
        );
        profile
    }

    /// Untrusted code sandbox (very restrictive)
    pub fn untrusted(name: String) -> SandboxProfile {
        let mut profile = SandboxProfile::minimal(name);
        profile.network = NetworkAccess::none();
        profile.filesystem = FilesystemAccess::read_only(vec!["/usr".into(), "/lib".into()]);
        profile.ipc = IpcAccess::none();
        profile
    }
}