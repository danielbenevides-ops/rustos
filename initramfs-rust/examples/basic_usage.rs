//! Basic usage example for initramfs-rust library

use initramfs_rust::{
    templates, Algorithm, FirmwareCollector, Hook, HookContext, HookManager, HooksHookPoint,
    InitramfsBuilder, MicrocodeCollector, ModuleRegistry, Profile, ProfileManager,
};
use std::path::Path;
use tempfile::TempDir;

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    println!("=== initramfs-rust Basic Usage Examples ===\n");

    // Example 1: Using built-in templates
    println!("1. Using built-in templates:");
    let minimal = templates::minimal();
    let desktop = templates::desktop();
    let server = templates::server();
    let live = templates::live();

    println!("   Minimal profile: {} modules", minimal.modules.include.len());
    println!("   Desktop profile: {} modules", desktop.modules.include.len());
    println!("   Server profile: {} modules", server.modules.include.len());
    println!("   Live profile: {} modules", live.modules.include.len());

    // Example 2: Load profile from file
    println!("\n2. Loading profile from TOML:");
    let profile_toml = r#"
name = "custom"
version = "1.0"
description = "Custom profile"

[kernel]
version = "6.5.0"

[modules]
include = ["base", "busybox", "kmod", "udevd"]
categories = ["base", "busybox", "kmod", "udevd"]

[compression]
algorithm = "zstd"
level = 3
"#;

    let profile: Profile = toml::from_str(profile_toml)?;
    println!("   Loaded profile: {}", profile.name);

    // Example 3: Build initramfs programmatically
    println!("\n3. Building initramfs programmatically:");
    let temp_dir = TempDir::new()?;
    let output = temp_dir.path().join("initramfs-demo.img");

    let mut builder = InitramfsBuilder::new(&minimal, "6.5.0-demo")?;
    builder.set_compression(Algorithm::None); // Fast for demo
    builder.build(&output).await?;

    let size = std::fs::metadata(&output)?.len();
    println!("   Built initramfs: {} ({} bytes)", output.display(), size);

    // Example 4: Module registry usage
    println!("\n4. Module registry:");
    let registry = ModuleRegistry::load_default()?;
    let modules = registry.get_all();
    println!("   Available modules: {}", modules.len());

    for module in modules {
        println!("   - {} [{}]", module.name, module.category);
    }

    // Example 5: Dependency resolution
    println!("\n5. Dependency resolution:");
    let deps = registry.resolve_dependencies(&["crypto".to_string()])?;
    println!("   Dependencies for 'crypto': {:?}", deps);

    // Example 6: Firmware collection
    println!("\n6. Firmware collection:");
    let collector = FirmwareCollector::new();
    let firmware = collector.collect_all()?;
    println!("   Found {} firmware files", firmware.len());
    for fw in firmware.iter().take(5) {
        println!("   - {} ({} bytes)", fw.destination.display(), fw.size);
    }

    // Example 7: Microcode collection
    println!("\n7. Microcode collection:");
    let mc_collector = MicrocodeCollector::new();
    let microcode = mc_collector.collect()?;
    println!("   Found {} microcode files", microcode.len());
    for mc in &microcode {
        println!("   - {:?} {} v{}", mc.vendor, mc.destination_path.display(), mc.version);
    }

    // Example 8: Hook system
    println!("\n8. Hook system:");
    let mut hook_manager = HookManager::new();

    hook_manager.add_hook(
        Hook::new("custom-pre-mount", HooksHookPoint::PreMount, "echo")
            .with_args(vec!["Hello from pre-mount hook!".to_string()]),
    );

    hook_manager.add_hook(
        Hook::new("custom-mount", HooksHookPoint::Mount, "echo")
            .with_args(vec!["Hello from mount hook!".to_string()]),
    );

    let context = HookContext::new(Path::new("/tmp"), "6.5.0");
    hook_manager.execute_hooks(HooksHookPoint::PreMount, &context)?;
    hook_manager.execute_hooks(HooksHookPoint::Mount, &context)?;
    println!("   Hooks executed successfully");

    // Example 9: Profile manager
    println!("\n9. Profile manager:");
    let manager = ProfileManager::new()?;
    let profiles = manager.list_profiles();
    println!("   Available profiles: {:?}", profiles);

    println!("\n=== All examples completed successfully! ===");
    Ok(())
}
