//! Custom profile creation example

use initramfs_rust::{
    Profile, KernelConfig, ModuleConfig, FirmwareConfig, CompressionConfig,
    MicrocodeConfig, HookConfig, OutputConfig, BuildConfig,
    InitramfsBuilder, Algorithm,
};
use std::path::PathBuf;
use tempfile::TempDir;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    println!("=== Custom Profile Creation Example ===\n");

    // Create a custom profile programmatically
    let profile = Profile {
        name: "my-custom-profile".to_string(),
        version: "1.0".to_string(),
        description: "Custom profile for my specific hardware".to_string(),
        
        kernel: KernelConfig {
            version: Some("6.5.0-custom".to_string()),
            command_line: Some("quiet loglevel=3".to_string()),
            module_dirs: vec!["/lib/modules".to_string()],
            builtin_modules: vec!["ext4".to_string(), "btrfs".to_string(), "xfs".to_string()],
        },
        
        modules: ModuleConfig {
            include: vec![
                "base".to_string(),
                "busybox".to_string(),
                "kmod".to_string(),
                "udevd".to_string(),
                "network".to_string(),
                "filesystem".to_string(),
            ],
            exclude: vec![],
            categories: vec!["base".to_string(), "busybox".to_string(), "kmod".to_string(), "udevd".to_string()],
            extra_binaries: vec![
                "/usr/bin/fsck.btrfs".to_string(),
                "/usr/bin/btrfs".to_string(),
            ],
            extra_libraries: vec![],
            extra_configs: vec![
                "/etc/btrfs".to_string(),
                "/etc/mdadm.conf".to_string(),
            ],
        },
        
        firmware: FirmwareConfig {
            include: vec![
                "amdgpu/vegam_dmc.bin".to_string(),
                "iwlwifi-9000-pu-b0-jf-b0-46.ucode".to_string(),
            ],
            exclude: vec![],
            packages: vec![
                "amd-gpu".to_string(),
                "intel-wifi".to_string(),
                "ethernet".to_string(),
                "bluetooth".to_string(),
            ],
            extra_dirs: vec!["/custom/firmware".to_string()],
        },
        
        compression: CompressionConfig {
            algorithm: "zstd".to_string(),
            level: Some(3),
            threads: Some(4),
        },
        
        microcode: MicrocodeConfig {
            enabled: true,
            vendor: Some("amd".to_string()),
            early_initrd: true,
            extra_paths: vec![],
        },
        
        hooks: HookConfig {
            builtin: vec![
                "default".to_string(),
                "raid".to_string(),
                "lvm".to_string(),
            ],
            custom: vec![],
            directories: vec![
                "/etc/initramfs/hooks".to_string(),
            ],
        },
        
        output: OutputConfig {
            filename: "initramfs-{kernel}-custom.img".to_string(),
            directory: ".".to_string(),
            create_symlinks: true,
            symlink_names: vec!["initramfs-custom.img".to_string()],
        },
        
        build: BuildConfig {
            parallel: true,
            jobs: Some(4),
            verbose: true,
            dry_run: false,
            keep_temp: false,
        },
    };

    // Save profile to file
    let toml_content = toml::to_string_pretty(&profile)?;
    std::fs::write("my-custom-profile.toml", &toml_content)?;
    println!("Profile saved to my-custom-profile.toml");

    // Build initramfs with custom profile
    println!("\nBuilding initramfs with custom profile...");
    let temp_dir = TempDir::new()?;
    let output = temp_dir.path().join("initramfs-custom.img");
    
    let mut builder = InitramfsBuilder::new(&profile, "6.5.0-custom")?;
    builder.set_compression(Algorithm::Zstd);
    builder.set_compression_level(3);
    
    // Note: This will fail without actual kernel modules/firmware
    // but demonstrates the API
    println!("Builder created successfully");
    println!("  Modules to include: {:?}", profile.modules.include);
    println!("  Firmware packages: {:?}", profile.firmware.packages);
    println!("  Compression: {} level {}", profile.compression.algorithm, profile.compression.level.unwrap_or(0));
    println!("  Microcode: {:?} (early: {})", profile.microcode.vendor, profile.microcode.early_initrd);
    println!("  Hooks: {:?}", profile.hooks.builtin);

    // Show what the profile looks like as TOML
    println!("\n=== Profile TOML ===");
    println!("{}", toml_content);

    Ok(())
}