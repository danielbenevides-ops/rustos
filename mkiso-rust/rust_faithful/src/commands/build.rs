//! Build command implementation

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use anyhow::Context;
use indicatif::{ProgressBar, ProgressStyle};
use log::{info, warn};

use crate::config::{Config, Profile};
use crate::error::{MkisoError, Result};
use crate::profile::{get_profiles, PackageProfile};
use crate::rootfs::BuildContext;
use crate::util::*;

/// Execute build command
pub fn execute(config: &Config, profile_name: &Option<String>) -> Result<()> {
    let start_time = Instant::now();

    // Get profile name
    let profile_name = profile_name
        .clone()
        .unwrap_or_else(|| config.global.default_profile.clone());

    // Get profile
    let profile = config.get_profile(&profile_name)?.clone();
    info!(
        "Building profile: {} ({})",
        profile_name, profile.description
    );

    // Get package profile. A staged prebuilt rootfs supplies the package
    // contents itself, so an explicit package profile is optional for such
    // profiles; use an empty profile instead of failing the lookup.
    let package_profiles = get_profiles();
    let package_profile = if let Some(package_profile) = package_profiles.get(&profile_name) {
        package_profile.clone()
    } else if profile.source_rootfs.is_some() {
        PackageProfile {
            name: profile_name.clone(),
            description: format!("Staged rootfs profile ({})", profile.description),
            packages: Vec::new(),
            exclude_packages: Vec::new(),
            services: Vec::new(),
            overlays: Vec::new(),
            users: Vec::new(),
            groups: Vec::new(),
        }
    } else {
        return Err(MkisoError::InvalidProfile(format!(
            "Package profile '{}' not found",
            profile_name
        )));
    };

    // Create progress bar
    let progress = if config.global.verbose {
        None
    } else {
        let pb = ProgressBar::new_spinner();
        pb.set_style(
            ProgressStyle::default_spinner()
                .template("{spinner:.green} [{elapsed_precise}] {msg}")
                .unwrap(),
        );
        Some(pb)
    };

    // Create build context
    let mut ctx = BuildContext {
        config: config.clone(),
        profile: profile.clone(),
        package_profile,
        rootfs_dir: PathBuf::new(),
        iso_dir: PathBuf::new(),
        output_dir: config.global.output_dir.clone(),
        temp_dir: config.global.temp_dir.clone(),
        start_time,
        progress,
        kernel_version: None,
    };

    // Initialize
    initialize_build(&mut ctx)?;

    // Create rootfs
    crate::rootfs::create_rootfs(&mut ctx)?;

    // Configure system
    crate::rootfs::configure_system(&mut ctx)?;

    // Apply overlays
    crate::rootfs::apply_overlays(&mut ctx)?;

    // Dry run: skip heavy operations
    if !ctx.config.global.dry_run {
        // Generate from the configured rootfs so the initramfs always matches
        // the selected kernel. This is also required for staged rootfs sources
        // that contain a kernel and modules but no prebuilt initramfs.
        crate::boot::generate_initramfs(&mut ctx)?;

        // Configure bootloader
        crate::boot::configure_bootloader(&mut ctx)?;

        // Create squashfs
        crate::iso::create_squashfs(&mut ctx)?;

        // Create ISO
        let iso_path = crate::iso::create_iso(&mut ctx)?;

        // Sign ISO. An empty gpg_key (e.g. `gpg_key = ""`) means "no key";
        // only attempt signing when a non-empty key id is configured.
        if ctx
            .config
            .global
            .gpg_key
            .as_ref()
            .is_some_and(|key| !key.trim().is_empty())
        {
            crate::iso::sign_iso(&mut ctx, &iso_path)?;
        }

        // Generate checksums
        crate::iso::generate_checksums(&mut ctx, &iso_path)?;

        // Cleanup
        if !ctx.config.global.keep_temp {
            crate::iso::cleanup_temp(&mut ctx)?;
        }

        let elapsed = start_time.elapsed();
        info!("Build completed in {:.2}s", elapsed.as_secs_f64());
        info!("ISO created: {}", iso_path.display());
    } else {
        let elapsed = start_time.elapsed();
        info!(
            "Dry run completed in {:.2}s (skipped initramfs, squashfs, and ISO creation)",
            elapsed.as_secs_f64()
        );
    }

    Ok(())
}

/// Initialize build environment
fn initialize_build(ctx: &mut BuildContext) -> Result<()> {
    crate::rootfs::update_progress(ctx, "Initializing build environment");

    // Create output directory
    std::fs::create_dir_all(&ctx.output_dir).map_err(|e| MkisoError::Io(e))?;

    // Create temp directory
    std::fs::create_dir_all(&ctx.temp_dir).map_err(|e| MkisoError::Io(e))?;

    // Create rootfs directory
    ctx.rootfs_dir = ctx.temp_dir.join("rootfs");
    std::fs::create_dir_all(&ctx.rootfs_dir).map_err(|e| MkisoError::Io(e))?;

    // Create ISO build directory
    ctx.iso_dir = ctx.temp_dir.join("iso");
    std::fs::create_dir_all(&ctx.iso_dir).map_err(|e| MkisoError::Io(e))?;

    // Check disk space (estimate 8GB needed for full desktop, less for base profile)
    let required_space = if ctx.profile.source_rootfs.is_some()
        || ctx.profile.name == "base"
        || ctx.profile.name == "test-minimal"
    {
        2 * 1024 * 1024 * 1024 // 2GB for staged, base, and test profiles
    } else {
        8 * 1024 * 1024 * 1024 // 8GB for desktop/dev profiles
    };
    check_disk_space(&ctx.temp_dir, required_space)?;

    // Verify required tools
    verify_tools()?;

    // If source_date_epoch not set, use current time
    if ctx.config.global.source_date_epoch.is_none() {
        ctx.config.global.source_date_epoch = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        );
    }

    Ok(())
}
