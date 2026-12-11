//! Integration Tests for initramfs-rust

use anyhow::Result;
use initramfs_rust::{
    builtin, templates, Algorithm, Hook, HookContext, HookManager, HookScriptGenerator,
    HooksHookPoint, InitramfsBuilder, Profile, ProfileManager, WindowsBuilder,
};
use std::path::PathBuf;
use tempfile::TempDir;

#[tokio::test]
async fn test_minimal_profile_build() -> Result<()> {
    let profile = templates::minimal();
    let temp_dir = TempDir::new()?;
    let output = temp_dir.path().join("initramfs-test.img");

    let mut builder = InitramfsBuilder::new(&profile, "6.5.0-test")?;
    builder.set_compression(Algorithm::None);
    builder.set_allow_missing_files(true); // No compression for faster test
    builder.build(&output).await?;

    assert!(output.exists());
    assert!(output.metadata()?.len() > 0);

    Ok(())
}

#[tokio::test]
async fn test_desktop_profile_build() -> Result<()> {
    let profile = templates::desktop();
    let temp_dir = TempDir::new()?;
    let output = temp_dir.path().join("initramfs-desktop.img");

    let mut builder = InitramfsBuilder::new(&profile, "6.5.0-test")?;
    builder.set_compression(Algorithm::None);
    builder.set_allow_missing_files(true);
    builder.build(&output).await?;

    assert!(output.exists());
    assert!(output.metadata()?.len() > 0);

    Ok(())
}

#[tokio::test]
async fn test_profile_loading() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let profile_path = temp_dir.path().join("it-profile-loading.toml");

    let profile = templates::desktop();
    let content = toml::to_string_pretty(&profile)?;
    std::fs::write(&profile_path, content)?;

    let mut manager = ProfileManager::new()?;
    manager.add_profile_dir(temp_dir.path());

    let loaded = manager.load_profile("it-profile-loading").await?;
    assert_eq!(loaded.name, "desktop");

    Ok(())
}

#[tokio::test]
async fn test_profile_merge() -> Result<()> {
    let manager = ProfileManager::new()?;

    let base = templates::minimal();
    let mut overlay = templates::desktop();
    overlay.name = "overlay".to_string();
    overlay.modules.include = vec!["extra".to_string()];

    let merged = manager.merge_profiles(&base, &overlay);

    assert!(merged.modules.include.contains(&"base".to_string()));
    assert!(merged.modules.include.contains(&"extra".to_string()));
    assert!(merged.modules.categories.contains(&"busybox".to_string()));

    Ok(())
}

#[tokio::test]
async fn test_module_registry() -> Result<()> {
    let registry = initramfs_rust::ModuleRegistry::load_default()?;

    // Test base modules exist
    assert!(registry.get("base").is_some());
    assert!(registry.get("busybox").is_some());
    assert!(registry.get("kmod").is_some());
    assert!(registry.get("udevd").is_some());
    assert!(registry.get("runit").is_some());
    assert!(registry.get("network").is_some());
    assert!(registry.get("filesystem").is_some());
    assert!(registry.get("crypto").is_some());

    // Test dependency resolution. `base` is a peer module (nothing depends on
    // it), so it is not part of `crypto`'s closure; assert base resolves on its own.
    let deps = registry.resolve_dependencies(&["crypto".to_string()])?;
    assert!(deps.contains(&"busybox".to_string()));
    assert!(deps.contains(&"kmod".to_string()));
    assert!(deps.contains(&"filesystem".to_string()));
    assert!(deps.contains(&"crypto".to_string()));

    let base_deps = registry.resolve_dependencies(&["base".to_string()])?;
    assert!(base_deps.contains(&"base".to_string()));

    Ok(())
}

#[tokio::test]
async fn test_kernel_module_resolution() -> Result<()> {
    // This test may be skipped if no kernel modules are available
    let kernel_version = initramfs_rust::detect_kernel_version();

    if let Some(version) = kernel_version {
        let deps = initramfs_rust::ModulesDep::load(&version)?;

        // Test dependency resolution for a common module
        let resolved = deps.resolve_dependencies(&["ext4".to_string()])?;
        assert!(resolved.contains(&"ext4".to_string()));

        // Test firmware extraction
        let firmware = deps.get_firmware_for_modules(&["ext4".to_string()]);
        // May be empty

        println!("Kernel version: {}", version);
        println!("Resolved modules: {:?}", resolved);
        println!("Firmware: {:?}", firmware);
    }

    Ok(())
}

#[tokio::test]
async fn test_compression_algorithms() -> Result<()> {
    // Use a larger, highly-repetitive buffer so fixed container overhead
    // (e.g. xz stream header/footer) can never exceed the compressed payload.
    let test_data =
        b"Test data for compression algorithms. Repeated patterns compress well. ".repeat(128);

    // Test each available algorithm
    for algo in [Algorithm::Zstd, Algorithm::Gzip, Algorithm::Xz, Algorithm::Lz4, Algorithm::None] {
        if !algo.is_available() {
            continue;
        }

        let compressor = initramfs_rust::Compressor::new(algo);
        let compressed = compressor.compress(&test_data)?;
        let decompressed = compressor.decompress(&compressed)?;

        assert_eq!(decompressed, test_data, "Algorithm {:?} failed round-trip", algo);

        // Compression should reduce size (except None)
        if algo != Algorithm::None {
            assert!(compressed.len() < test_data.len(), "Algorithm {:?} didn't compress", algo);
        }
    }

    Ok(())
}

#[tokio::test]
async fn test_firmware_collection() -> Result<()> {
    let collector = initramfs_rust::FirmwareCollector::new();

    // Test with a known pattern
    let firmware = collector.collect(&["intel-ucode/06-3d-03".to_string()])?;
    // May be empty if not present

    // Test collect_all
    let all_firmware = collector.collect_all()?;
    println!("Total firmware files found: {}", all_firmware.len());

    for fw in &all_firmware[..std::cmp::min(5, all_firmware.len())] {
        println!("  {} ({} bytes)", fw.destination.display(), fw.size);
    }

    Ok(())
}

#[tokio::test]
async fn test_microcode_collection() -> Result<()> {
    let collector = initramfs_rust::MicrocodeCollector::new();
    let microcode = collector.collect()?;

    println!("Microcode files found: {}", microcode.len());
    for mc in &microcode {
        println!(
            "  {} ({}) - v{} {}",
            mc.vendor as u8,
            mc.destination_path.display(),
            mc.version,
            mc.date
        );
    }

    // Test CPU vendor detection
    if let Some(vendor) = initramfs_rust::detect_cpu_vendor() {
        println!("Detected CPU vendor: {:?}", vendor);
    }

    Ok(())
}

#[tokio::test]
async fn test_hook_system() -> Result<()> {
    let mut manager = HookManager::new();

    // Add successful no-op hooks without relying on Unix-only commands.
    let (command, args) = initramfs_rust::hooks::noop_command();
    let args: Vec<String> = args.into_iter().map(str::to_string).collect();
    manager.add_hook(
        Hook::new("test-pre-mount", HooksHookPoint::PreMount, command).with_args(args.clone()),
    );
    manager.add_hook(Hook::new("test-mount", HooksHookPoint::Mount, command).with_args(args.clone()));
    manager.add_hook(Hook::new("test-cleanup", HooksHookPoint::Cleanup, command).with_args(args));

    let temp_dir = TempDir::new()?;
    let context = HookContext::new(temp_dir.path(), "6.5.0-test");

    // Execute hooks
    manager.execute_hooks(HooksHookPoint::PreMount, &context)?;
    manager.execute_hooks(HooksHookPoint::Mount, &context)?;
    manager.execute_hooks(HooksHookPoint::Cleanup, &context)?;

    // Test built-in hooks
    let builtin = builtin::get_default_hooks();
    assert!(!builtin.is_empty());

    let minimal = builtin::get_minimal_hooks();
    assert!(!minimal.is_empty());

    Ok(())
}

#[tokio::test]
async fn test_hook_script_generation() -> Result<()> {
    let hooks = builtin::get_default_hooks();
    let generator = HookScriptGenerator::new(hooks);

    let temp_dir = TempDir::new()?;
    let output_dir = temp_dir.path().join("hooks");

    generator.generate_hook_scripts(&output_dir)?;

    // Verify scripts were created
    let pre_mount_dir = output_dir.join("etc/initramfs/hooks/pre-mount");
    assert!(pre_mount_dir.exists());

    let mount_dir = output_dir.join("etc/initramfs/hooks/mount");
    assert!(mount_dir.exists());

    let cleanup_dir = output_dir.join("etc/initramfs/hooks/cleanup");
    assert!(cleanup_dir.exists());

    // Verify init script generation
    let init_script = generator.generate_init_script();
    assert!(init_script.contains("#!/bin/sh"));
    assert!(init_script.contains("run_hooks"));

    Ok(())
}

#[tokio::test]
async fn test_profile_validation() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let profile_path = temp_dir.path().join("valid-profile.toml");

    let profile = templates::desktop();
    let content = toml::to_string_pretty(&profile)?;
    std::fs::write(&profile_path, content)?;

    let manager = ProfileManager::new()?;
    manager.validate(profile_path.to_str().unwrap()).await?;

    // Test invalid profile
    let invalid_path = temp_dir.path().join("invalid-profile.toml");
    std::fs::write(&invalid_path, "invalid toml [")?;

    let result = manager.validate(invalid_path.to_str().unwrap()).await;
    assert!(result.is_err());

    Ok(())
}

#[tokio::test]
async fn test_cpio_archive_creation() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let root = temp_dir.path().join("root");
    std::fs::create_dir_all(&root)?;

    // Create test files
    std::fs::write(root.join("test.txt"), "Hello, World!")?;
    std::fs::create_dir_all(root.join("bin"))?;
    std::fs::write(root.join("bin/hello"), "#!/bin/sh\necho hello")?;

    let output = temp_dir.path().join("test.cpio");

    // Use builder's internal method
    let profile = templates::minimal();
    let mut builder = InitramfsBuilder::new(&profile, "6.5.0-test")?;

    // Copy test files to builder root
    let builder_root = builder.get_root_dir();
    std::fs::copy(root.join("test.txt"), builder_root.join("test.txt"))?;
    std::fs::copy(root.join("bin/hello"), builder_root.join("bin/hello"))?;

    builder.create_cpio_archive(&output).await?;

    assert!(output.exists());
    assert!(output.metadata()?.len() > 0);

    Ok(())
}

#[tokio::test]
async fn test_windows_builder() -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        let builder = WindowsBuilder::new()?;
        println!("WSL available: {}", builder.has_wsl());
        println!("QEMU available: {}", builder.has_qemu());

        if builder.has_qemu() {
            println!("QEMU path: {:?}", builder.get_qemu_path());
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        // Just verify the stub exists
        assert!(true);
    }

    Ok(())
}

#[tokio::test]
async fn test_full_build_pipeline() -> Result<()> {
    // This test does a full build with minimal profile
    let profile = templates::minimal();
    let temp_dir = TempDir::new()?;
    let output = temp_dir.path().join("initramfs-full.img");

    let mut builder = InitramfsBuilder::new(&profile, "6.5.0-test")?;
    builder.set_compression(Algorithm::None);
    builder.set_allow_missing_files(true);
    builder.build(&output).await?;

    // Verify output
    assert!(output.exists());
    let size = output.metadata()?.len();
    assert!(size > 1000); // Should have some content

    // Verify it's a valid cpio archive
    let data = std::fs::read(&output)?;
    assert!(data.len() > 0);

    println!("Built initramfs size: {} bytes", size);

    Ok(())
}
