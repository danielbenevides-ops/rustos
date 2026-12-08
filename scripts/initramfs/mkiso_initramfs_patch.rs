// Patch for mkiso-rust/src/commands/build.rs
// Replace the generate_initramfs function with initramfs-rust integration

// In mkiso-rust/src/commands/build.rs, replace the generate_initramfs function (lines 492-527)
// with this implementation:

/*
/// Generate initramfs using initramfs-rust (external generator)
fn generate_initramfs(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Generating initramfs (initramfs-rust)");
    
    let rootfs = &ctx.rootfs_dir;
    let profile = &ctx.profile;
    let kernel_version = get_kernel_version(rootfs)?;
    
    // Find initramfs-gen binary
    let initramfs_gen = find_initramfs_gen(&ctx.config.global.project_root)
        .context("initramfs-gen binary not found. Build with: cargo build --release --bin initramfs-gen")?;
    
    // Find kernel directory
    let kernel_dir = find_kernel_dir(rootfs, &kernel_version)
        .context("Kernel modules directory not found in rootfs")?;
    
    // Output path
    let output_path = ctx.iso_dir.join("boot").join(format!("initramfs-{}.img", kernel_version));
    
    // Build kernel command line
    let kernel_params = profile.kernel_params.join(" ");
    let full_cmdline = format!("{} initrd=initramfs-{}.img", kernel_params, kernel_version);
    
    // Run initramfs-gen
    let mut args = vec![
        "generate".to_string(),
        "--kernel".to_string(),
        kernel_version.clone(),
        "--kernel-dir".to_string(),
        kernel_dir.to_string_lossy().to_string(),
        "--output".to_string(),
        output_path.to_string_lossy().to_string(),
        "--compression".to_string(),
        "zstd".to_string(),
        "--compress-level".to_string(),
        "19".to_string(),
        "--host-only".to_string(),
        "hostonly".to_string(),
        "--early-microcode".to_string(),
        "--kernel-cmdline".to_string(),
        full_cmdline,
    ];
    
    // Force modules
    for module in &[
        "virtio", "virtio_blk", "virtio_net", "virtio_scsi",
        "scsi_mod", "sd_mod", "sr_mod", "cdrom",
        "loop",
        "squashfs", "zstd", "xfs", "btrfs", "ext4", "vfat",
        "nls_utf8", "nls_cp437",
    ] {
        args.push("--force-modules".to_string());
        args.push(module.to_string());
    }
    
    if ctx.config.global.verbose {
        args.push("--verbose".to_string());
    }
    
    info!("Running initramfs-gen for kernel {}", kernel_version);
    let mut cmd = Command::new(&initramfs_gen);
    cmd.args(&args)
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit());
    
    let status = cmd.status().context("Failed to execute initramfs-gen")?;
    
    if !status.success() {
        return Err(MkisoError::Other(format!("initramfs-gen failed with exit code: {:?}", status.code())));
    }
    
    info!("Generated initramfs: {}", output_path.display());
    Ok(())
}

/// Find initramfs-gen binary
fn find_initramfs_gen(project_root: &Path) -> Option<PathBuf> {
    let candidates = [
        project_root.join("reconstruction/initramfs-rust/rust_faithful/target/release/initramfs-gen"),
        project_root.join("target/release/initramfs-gen"),
        project_root.join("dist/initramfs/initramfs-gen"),
        PathBuf::from("/usr/bin/initramfs-gen"),
    ];
    
    for candidate in &candidates {
        if candidate.exists() {
            return Some(candidate.clone());
        }
    }
    None
}

/// Find kernel directory in rootfs
fn find_kernel_dir(rootfs: &Path, kernel_version: &str) -> Option<PathBuf> {
    let candidates = [
        rootfs.join("lib/modules").join(kernel_version),
        rootfs.join("usr/lib/modules").join(kernel_version),
    ];
    
    for candidate in &candidates {
        if candidate.exists() {
            return Some(candidate.clone());
        }
    }
    None
}
*/

// Also need to add these imports at the top of build.rs:
// use std::process::Command;
// use std::path::Path;

// And remove the old generate_initramfs, copy_kernel_modules, copy_firmware,
// create_init_script, create_cpio_archive, compress_initramfs functions
// since they're no longer needed.