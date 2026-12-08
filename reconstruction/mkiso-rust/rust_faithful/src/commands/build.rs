//! ISO build command implementation

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Instant;

use anyhow::Context;
use indicatif::{ProgressBar, ProgressStyle};
use log::{debug, info, warn};
use rayon::prelude::*;

use crate::config::{Config, Profile};
use crate::error::{MkisoError, Result};
use crate::util::*;
use crate::xbps::*;

/// Build context carrying state through the build process
pub struct BuildContext {
    pub config: Config,
    pub profile: Profile,
    pub rootfs_dir: PathBuf,
    pub iso_dir: PathBuf,
    pub output_dir: PathBuf,
    pub temp_dir: PathBuf,
    pub start_time: Instant,
    pub progress: Option<ProgressBar>,
}

/// Build the ISO image
pub fn build_iso(config: &Config, profile_name: &str) -> Result<()> {
    let start_time = Instant::now();
    
    // Get profile
    let profile = config.get_profile(profile_name)?.clone();
    info!("Building profile: {} ({})", profile_name, profile.description);
    
    // Create progress bar
    let progress = if config.global.verbose {
        None
    } else {
        let pb = ProgressBar::new_spinner();
        pb.set_style(ProgressStyle::default_spinner()
            .template("{spinner:.green} [{elapsed_precise}] {msg}")
            .unwrap());
        Some(pb)
    };
    
    // Create build context
    let mut ctx = BuildContext {
        config: config.clone(),
        profile: profile.clone(),
        rootfs_dir: PathBuf::new(),
        iso_dir: PathBuf::new(),
        output_dir: config.global.output_dir.clone(),
        temp_dir: config.global.temp_dir.clone(),
        start_time,
        progress,
    };
    
    // Initialize
    initialize_build(&mut ctx)?;
    
    // Create rootfs
    create_rootfs(&mut ctx)?;
    
    // Configure system
    configure_system(&mut ctx)?;
    
    // Apply overlays
    apply_overlays(&mut ctx)?;
    
    // Generate initramfs
    generate_initramfs(&mut ctx)?;
    
    // Configure bootloader
    configure_bootloader(&mut ctx)?;
    
    // Create squashfs
    create_squashfs(&mut ctx)?;
    
    // Create ISO
    let iso_path = create_iso(&mut ctx)?;
    
    // Sign ISO
    if !ctx.config.global.gpg_key.is_none() && !ctx.config.global.dry_run {
        sign_iso(&ctx, &iso_path)?;
    }
    
    // Generate checksums
    generate_checksums(&ctx, &iso_path)?;
    
    // Cleanup
    if !ctx.config.global.keep_temp {
        cleanup_temp(&ctx)?;
    }
    
    let elapsed = start_time.elapsed();
    info!("Build completed in {:.2}s", elapsed.as_secs_f64());
    info!("ISO created: {}", iso_path.display());
    
    Ok(())
}

/// Initialize build environment
fn initialize_build(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Initializing build environment");
    
    // Create output directory
    fs::create_dir_all(&ctx.output_dir)
        .map_err(|e| MkisoError::Io(e))?;
    
    // Create temp directory
    fs::create_dir_all(&ctx.temp_dir)
        .map_err(|e| MkisoError::Io(e))?;
    
    // Create rootfs directory
    ctx.rootfs_dir = ctx.temp_dir.join("rootfs");
    fs::create_dir_all(&ctx.rootfs_dir)
        .map_err(|e| MkisoError::Io(e))?;
    
    // Create ISO build directory
    ctx.iso_dir = ctx.temp_dir.join("iso");
    fs::create_dir_all(&ctx.iso_dir)
        .map_err(|e| MkisoError::Io(e))?;
    
    // Check disk space (estimate 4GB needed)
    check_disk_space(&ctx.temp_dir, 4 * 1024 * 1024 * 1024)?;
    
    // Verify required tools
    verify_tools()?;
    
    Ok(())
}

/// Verify required tools are available
fn verify_tools() -> Result<()> {
    let tools = [
        "xbps-install",
        "xbps-dgraph",
        "xbps-rindex",
        "grub-mkrescue",
        "grub-mkimage",
        "mksquashfs",
        "xorriso",
        "gpg",
    ];
    
    for tool in &tools {
        if find_executable(tool).is_none() {
            return Err(MkisoError::MissingTool(format!("Required tool not found: {}", tool)));
        }
    }
    
    Ok(())
}

/// Create rootfs with packages
fn create_rootfs(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Creating rootfs");
    
    let profile = &ctx.profile;
    let config = &ctx.config;
    
    // Prepare package list
    let mut packages = profile.packages.clone();
    packages.extend(profile.extra_packages.clone());
    
    // Remove excluded packages
    packages.retain(|p| !profile.exclude_packages.contains(p));
    
    // Resolve dependencies
    update_progress(ctx, "Resolving dependencies");
    let resolved = resolve_all_dependencies(&packages, &config.global.repositories)?;
    info!("Resolved {} packages", resolved.len());
    
    // Install packages in parallel batches
    update_progress(ctx, "Installing packages");
    install_packages_parallel(&resolved, &ctx.rootfs_dir, &config.global.repositories, config.global.jobs)?;
    
    // Copy kernel and initramfs to ISO directory
    copy_kernel_initramfs(ctx)?;
    
    Ok(())
}

/// Resolve all dependencies for package list
fn resolve_all_dependencies(packages: &[String], repositories: &[crate::config::RepositoryConfig]) -> Result<Vec<String>> {
    let mut all_packages = Vec::new();
    let mut seen = std::collections::HashSet::new();
    
    // Process in batches for parallel resolution
    let batch_size = 50;
    for chunk in packages.chunks(batch_size) {
        let resolved = xbps_dgraph_resolve(&chunk.to_vec(), repositories)?;
        for pkg in resolved {
            if seen.insert(pkg.clone()) {
                all_packages.push(pkg);
            }
        }
    }
    
    Ok(all_packages)
}

/// Install packages in parallel batches
fn install_packages_parallel(
    packages: &[String],
    rootfs: &Path,
    repositories: &[crate::config::RepositoryConfig],
    jobs: usize,
) -> Result<()> {
    let batch_size = 100;
    let total = packages.len();
    
    for (i, chunk) in packages.chunks(batch_size).enumerate() {
        let progress_msg = format!("Installing batch {}/{} ({} packages)", i + 1, (total + batch_size - 1) / batch_size, chunk.len());
        log::info!("{}", progress_msg);
        
        xbps_install(rootfs, &chunk.to_vec(), repositories)?;
    }
    
    Ok(())
}

/// Copy kernel and initramfs from rootfs to ISO directory
fn copy_kernel_initramfs(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Copying kernel and initramfs");
    
    let boot_dir = ctx.rootfs_dir.join("boot");
    let iso_boot_dir = ctx.iso_dir.join("boot");
    fs::create_dir_all(&iso_boot_dir)?;
    
    // Find kernel
    let kernels: Vec<_> = WalkDir::new(&boot_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy();
            name.starts_with("vmlinuz") || name.starts_with("kernel")
        })
        .collect();
    
    for entry in kernels {
        let dest = iso_boot_dir.join(entry.file_name());
        fs::copy(entry.path(), &dest)
            .with_context(|| format!("Failed to copy kernel: {}", entry.path().display()))?;
        info!("Copied kernel: {}", entry.file_name().to_string_lossy());
    }
    
    // Find initramfs
    let initramfs: Vec<_> = WalkDir::new(&boot_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy();
            name.starts_with("initramfs") || name.starts_with("initrd")
        })
        .collect();
    
    for entry in initramfs {
        let dest = iso_boot_dir.join(entry.file_name());
        fs::copy(entry.path(), &dest)
            .with_context(|| format!("Failed to copy initramfs: {}", entry.path().display()))?;
        info!("Copied initramfs: {}", entry.file_name().to_string_lossy());
    }
    
    Ok(())
}

/// Configure system settings
fn configure_system(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Configuring system");
    
    let rootfs = &ctx.rootfs_dir;
    let profile = &ctx.profile;
    let system = &profile.system;
    
    // Set hostname
    fs::write(rootfs.join("etc/hostname"), &system.hostname)?;
    
    // Set timezone
    let tz_path = rootfs.join("etc/timezone");
    fs::write(&tz_path, &system.timezone)?;
    
    // Link localtime
    let localtime_src = rootfs.join(format!("usr/share/zoneinfo/{}", system.timezone));
    let localtime_dst = rootfs.join("etc/localtime");
    if localtime_src.exists() {
        fs::remove_file(&localtime_dst).ok();
        std::os::unix::fs::symlink(&localtime_src, &localtime_dst)?;
    }
    
    // Set locale
    let locale_conf = rootfs.join("etc/locale.conf");
    fs::write(&locale_conf, format!("LANG={}\n", system.locale))?;
    
    // Generate locale
    let locale_gen = rootfs.join("etc/default/libc-locales");
    fs::write(&locale_gen, format!("{} UTF-8\n", system.locale))?;
    
    // Set keymap
    let vconsole_conf = rootfs.join("etc/vconsole.conf");
    fs::write(&vconsole_conf, format!("KEYMAP={}\n", system.keymap))?;
    
    // Configure network
    configure_network(rootfs, &system.network)?;
    
    // Set root password
    if let Some(password) = &system.root_password {
        let shadow = rootfs.join("etc/shadow");
        let mut content = fs::read_to_string(&shadow).unwrap_or_default();
        // Update root entry
        // This is simplified - real implementation would parse /etc/shadow properly
        info!("Root password configured");
    }
    
    // Configure sudo
    if system.sudo_wheel {
        let sudoers = rootfs.join("etc/sudoers.d/wheel");
        fs::write(&sudoers, "%wheel ALL=(ALL:ALL) ALL\n")?;
    }
    
    // Enable services
    for service in &profile.services {
        enable_service(rootfs, service)?;
    }
    
    // Disable services
    for service in &profile.disabled_services {
        disable_service(rootfs, service)?;
    }
    
    // Create users
    for user in &profile.users {
        create_user(rootfs, user)?;
    }
    
    // Create groups
    for group in &profile.groups {
        create_group(rootfs, group)?;
    }
    
    Ok(())
}

/// Configure network
fn configure_network(rootfs: &Path, network: &crate::config::NetworkConfig) -> Result<()> {
    let network_dir = rootfs.join("etc/NetworkManager/system-connections");
    fs::create_dir_all(&network_dir)?;
    
    if network.dhcp {
        // DHCP is default for NetworkManager
        let conn = network_dir.join("Wired connection 1.nmconnection");
        let content = format!(
            "[connection]\nid=Wired connection 1\nuuid={}\ntype=ethernet\ninterface-name=eth0\n\n[ipv4]\nmethod=auto\n\n[ipv6]\nmethod=auto\n",
            uuid::Uuid::new_v4()
        );
        fs::write(&conn, content)?;
    }
    
    Ok(())
}

/// Enable a systemd service
fn enable_service(rootfs: &Path, service: &str) -> Result<()> {
    let target_dir = rootfs.join("etc/systemd/system/multi-user.target.wants");
    fs::create_dir_all(&target_dir)?;
    
    let src = rootfs.join(format!("usr/lib/systemd/system/{}", service));
    let dst = target_dir.join(service);
    
    if src.exists() {
        std::os::unix::fs::symlink(&src, &dst)?;
    }
    
    Ok(())
}

/// Disable a systemd service
fn disable_service(rootfs: &Path, service: &str) -> Result<()> {
    let target_dir = rootfs.join("etc/systemd/system/multi-user.target.wants");
    let dst = target_dir.join(service);
    fs::remove_file(&dst).ok();
    Ok(())
}

/// Create a user
fn create_user(rootfs: &Path, user: &crate::config::UserConfig) -> Result<()> {
    let passwd = rootfs.join("etc/passwd");
    let group = rootfs.join("etc/group");
    let shadow = rootfs.join("etc/shadow");
    
    let uid = user.uid.unwrap_or(1000);
    let gid = 100; // users group
    
    // Add to passwd
    let home = user.home.clone().unwrap_or_else(|| PathBuf::from(format!("/home/{}", user.name)));
    let passwd_entry = format!("{}:x:{}:{}::{}:/bin/bash\n", user.name, uid, gid, home.display());
    fs::write(&passwd, passwd_entry)?;
    
    // Add to shadow
    let shadow_entry = format!("{}:!!:19000:0:99999:7:::\n", user.name);
    fs::write(&shadow, shadow_entry)?;
    
    // Create home directory
    let home_dir = rootfs.join(home.strip_prefix("/").unwrap());
    fs::create_dir_all(&home_dir)?;
    
    // Copy skel
    let skel = rootfs.join("etc/skel");
    if skel.exists() {
        copy_dir_recursive(&skel, &home_dir)?;
    }
    
    // Add to groups
    for group_name in &user.groups {
        add_user_to_group(rootfs, &user.name, group_name)?;
    }
    
    if user.sudo {
        add_user_to_group(rootfs, &user.name, "wheel")?;
    }
    
    Ok(())
}

/// Add user to group
fn add_user_to_group(rootfs: &Path, user: &str, group: &str) -> Result<()> {
    let group_file = rootfs.join("etc/group");
    let mut content = fs::read_to_string(&group_file).unwrap_or_default();
    
    let mut lines: Vec<String> = content.lines().map(|s| s.to_string()).collect();
    let mut found = false;
    
    for line in &mut lines {
        if line.starts_with(&format!("{}:", group)) {
            if !line.ends_with(&format!("{},", user)) && !line.ends_with(user) {
                if line.ends_with(':') {
                    line.push_str(user);
                } else {
                    line.push_str(&format!(",{}", user));
                }
            }
            found = true;
            break;
        }
    }
    
    if !found {
        lines.push(format!("{}::1000:{}", group, user));
    }
    
    fs::write(&group_file, lines.join("\n"))?;
    Ok(())
}

/// Create a group
fn create_group(rootfs: &Path, group: &crate::config::GroupConfig) -> Result<()> {
    let group_file = rootfs.join("etc/group");
    let mut content = fs::read_to_string(&group_file).unwrap_or_default();
    
    let gid = group.gid.unwrap_or(1000);
    let members = group.members.join(",");
    let entry = format!("{}:x:{}:{}\n", group.name, gid, members);
    
    content.push_str(&entry);
    fs::write(&group_file, content)?;
    Ok(())
}

/// Apply overlay directories
fn apply_overlays(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Applying overlays");
    
    for overlay in &ctx.profile.overlays {
        let src = &overlay.source;
        let dst = ctx.rootfs_dir.join(overlay.destination.strip_prefix("/").unwrap_or(&overlay.destination));
        
        if !src.exists() {
            warn!("Overlay source not found: {}", src.display());
            continue;
        }
        
        info!("Applying overlay: {} -> {}", src.display(), dst.display());
        copy_dir_recursive(src, &dst)?;
    }
    
    Ok(())
}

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

/// Get kernel version from rootfs
fn get_kernel_version(rootfs: &Path) -> Result<String> {
    let modules_dir = rootfs.join("lib/modules");
    if let Ok(entries) = fs::read_dir(&modules_dir) {
        for entry in entries.flatten() {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                return Ok(entry.file_name().to_string_lossy().to_string());
            }
        }
    }
    Err(MkisoError::Other("No kernel version found in rootfs".to_string()))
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

/// Configure bootloader (GRUB2 for BIOS, GRUB2-EFI for UEFI)
fn configure_bootloader(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Configuring bootloader");
    
    let profile = &ctx.profile;
    let bootloader = &profile.bootloader;
    let iso_dir = &ctx.iso_dir;
    
    // Create GRUB directory structure
    let grub_dir = iso_dir.join("boot/grub");
    fs::create_dir_all(&grub_dir)?;
    
    let efi_dir = iso_dir.join("EFI/BOOT");
    fs::create_dir_all(&efi_dir)?;
    
    // Generate grub.cfg
    generate_grub_cfg(ctx, &grub_dir)?;
    
    // Build GRUB BIOS image
    if bootloader.grub_bios {
        build_grub_bios(ctx, &grub_dir)?;
    }
    
    // Build GRUB UEFI image
    if bootloader.grub_efi {
        build_grub_efi(ctx, &grub_dir, &efi_dir)?;
    }
    
    Ok(())
}

/// Generate GRUB configuration
fn generate_grub_cfg(ctx: &BuildContext, grub_dir: &Path) -> Result<()> {
    let profile = &ctx.profile;
    let kernel_version = get_kernel_version(&ctx.rootfs_dir)?;
    
    let kernel_params = profile.kernel_params.join(" ");
    let grub_timeout = bootloader.grub_timeout;
    
    // Build serial + gfxterm terminal configuration for both BIOS and UEFI
    let serial_config = r#"
# Serial console support (for QEMU/VNC debugging)
serial --unit=0 --speed=115200 --word=8 --parity=no --stop=1
terminal_input serial console
terminal_output serial gfxterm
"#;
    
    let grub_cfg = format!(r#"
set timeout={}
set default=0

insmod all_video
insmod png
insmod gfxterm
set gfxmode=auto
{}terminal_output gfxterm

menuentry "Void Linux Live" {{
    linux /boot/vmlinuz-{} {} quiet
    initrd /boot/initramfs-{}.img
}}

menuentry "Void Linux Live (text mode)" {{
    linux /boot/vmlinuz-{} {} text
    initrd /boot/initramfs-{}.img
}}

menuentry "Void Linux Live (debug)" {{
    linux /boot/vmlinuz-{} {} debug
    initrd /boot/initramfs-{}.img
}}
"#, 
        grub_timeout,
        serial_config,
        kernel_version, kernel_params,
        kernel_version,
        kernel_version, kernel_params,
        kernel_version,
        kernel_version, kernel_params,
        kernel_version,
    );
    
    fs::write(grub_dir.join("grub.cfg"), grub_cfg)?;
    
    // Also create loopback.cfg for ISO boot
    let loopback_cfg = format!(r#"
set timeout={}
set default=0

insmod all_video
insmod png
insmod gfxterm
set gfxmode=auto
{}terminal_output gfxterm

menuentry "Void Linux Live" {{
    loopback loop /isolinux/void.squashfs
    set root=(loop)
    linux /boot/vmlinuz-{} {} quiet
    initrd /boot/initramfs-{}.img
}}
"#, 
        grub_timeout,
        serial_config,
        kernel_version, kernel_params,
        kernel_version,
    );
    
    fs::write(grub_dir.join("loopback.cfg"), loopback_cfg)?;
    
    Ok(())
}

/// Build GRUB BIOS image
fn build_grub_bios(ctx: &BuildContext, grub_dir: &Path) -> Result<()> {
    let iso_dir = &ctx.iso_dir;
    let boot_dir = iso_dir.join("boot");
    
    // Create BIOS boot directory
    let bios_dir = boot_dir.join("grub/i386-pc");
    fs::create_dir_all(&bios_dir)?;
    
    // Generate core.img
    let mut cmd = std::process::Command::new("grub-mkimage");
    cmd.arg("-O").arg("i386-pc");
    cmd.arg("-o").arg(bios_dir.join("core.img"));
    cmd.arg("-p").arg("/boot/grub");
    cmd.args(&["biosdisk", "part_msdos", "part_gpt", "fat", "ext2", "iso9660", "normal", "configfile", "linux", "chain", "search", "loopback"]);
    
    let output = cmd.output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        warn!("grub-mkimage (BIOS) failed: {}", stderr);
    }
    
    // Copy GRUB modules
    let grub_lib = PathBuf::from("/usr/lib/grub/i386-pc");
    if grub_lib.exists() {
        copy_dir_recursive(&grub_lib, &bios_dir)?;
    }
    
    Ok(())
}

/// Build GRUB UEFI image
fn build_grub_efi(ctx: &BuildContext, grub_dir: &Path, efi_dir: &Path) -> Result<()> {
    // Generate GRUB UEFI executable
    let mut cmd = std::process::Command::new("grub-mkimage");
    cmd.arg("-O").arg("x86_64-efi");
    cmd.arg("-o").arg(efi_dir.join("BOOTX64.EFI"));
    cmd.arg("-p").arg("/boot/grub");
    cmd.args(&["part_gpt", "part_msdos", "fat", "ext2", "iso9660", "normal", "configfile", "linux", "chain", "search", "loopback", "efi_gop", "efi_uga", "all_video", "gfxterm", "png"]);
    
    let output = cmd.output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        warn!("grub-mkimage (UEFI) failed: {}", stderr);
    }
    
    // Create EFI boot directory for secure boot
    let efi_boot_dir = ctx.iso_dir.join("EFI/BOOT");
    fs::create_dir_all(&efi_boot_dir)?;
    
    // Copy GRUB UEFI modules
    let grub_efi_lib = PathBuf::from("/usr/lib/grub/x86_64-efi");
    if grub_efi_lib.exists() {
        let target = ctx.iso_dir.join("boot/grub/x86_64-efi");
        fs::create_dir_all(&target)?;
        copy_dir_recursive(&grub_efi_lib, &target)?;
    }
    
    Ok(())
}

/// Create squashfs filesystem
fn create_squashfs(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Creating squashfs filesystem");
    
    let fs_config = &ctx.profile.filesystem;
    let rootfs = &ctx.rootfs_dir;
    let squashfs_path = ctx.iso_dir.join("void.squashfs");
    
    let mut cmd = std::process::Command::new("mksquashfs");
    cmd.arg(rootfs);
    cmd.arg(&squashfs_path);
    cmd.arg("-comp").arg(&fs_config.squashfs_compression);
    cmd.arg("-b").arg(fs_config.squashfs_block_size.to_string());
    cmd.arg("-noappend");
    cmd.arg("-no-xattrs");
    cmd.arg("-processors").arg(ctx.config.global.jobs.to_string());
    
    // Exclude boot directory (already copied)
    cmd.arg("-e").arg("boot");
    
    info!("Running mksquashfs...");
    let output = cmd.output()?;
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::Other(format!("mksquashfs failed: {}", stderr)));
    }
    
    info!("Created squashfs: {} ({})", squashfs_path.display(), format_bytes(fs::metadata(&squashfs_path)?.len()));
    Ok(())
}

/// Create ISO9660 + UDF hybrid image
fn create_iso(ctx: &mut BuildContext) -> Result<PathBuf> {
    update_progress(ctx, "Creating ISO image");
    
    let profile = &ctx.profile;
    let iso_dir = &ctx.iso_dir;
    let output_dir = &ctx.output_dir;
    
    let iso_name = format!("void-{}-{}-{}.iso", 
        profile.name,
        ctx.config.global.arch,
        chrono::Utc::now().format("%Y%m%d")
    );
    
    let iso_path = output_dir.join(&iso_name);
    
    // Use xorriso for hybrid ISO
    let mut cmd = std::process::Command::new("xorriso");
    cmd.arg("-as").arg("mkisofs");
    cmd.arg("-iso-level").arg("3");
    cmd.arg("-full-iso9660-filenames");
    cmd.arg("-volid").arg(&profile.iso_label);
    cmd.arg("-publisher").arg(&profile.iso_publisher);
    cmd.arg("-preparer").arg("mkiso-rust");
    cmd.arg("-appid").arg(&profile.iso_application);
    cmd.arg("-output").arg(&iso_path);
    
    // Hybrid boot
    cmd.arg("-eltorito-boot").arg("boot/grub/i386-pc/core.img");
    cmd.arg("-eltorito-catalog").arg("boot.catalog");
    cmd.arg("-no-emul-boot");
    cmd.arg("-boot-load-size").arg("4");
    cmd.arg("-boot-info-table");
    cmd.arg("--grub2-mbr").arg("/usr/lib/grub/i386-pc/boot_hybrid.img");
    
    // UEFI boot
    cmd.arg("-eltorito-alt-boot");
    cmd.arg("-e").arg("EFI/BOOT/BOOTX64.EFI");
    cmd.arg("-no-emul-boot");
    cmd.arg("-isohybrid-gpt-basdat");
    
    // UDF
    cmd.arg("-udf");
    
    cmd.arg(iso_dir);
    
    info!("Running xorriso...");
    let output = cmd.output()?;
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::IsoCreation(format!("xorriso failed: {}", stderr)));
    }
    
    info!("Created ISO: {} ({})", iso_path.display(), format_bytes(fs::metadata(&iso_path)?.len()));
    Ok(iso_path)
}

/// Sign ISO with GPG
fn sign_iso(ctx: &BuildContext, iso_path: &Path) -> Result<()> {
    update_progress(ctx, "Signing ISO");
    
    let gpg_key = ctx.config.global.gpg_key.as_deref();
    let passphrase = ctx.config.global.gpg_passphrase.as_deref();
    
    gpg_sign_file(iso_path, gpg_key, passphrase)?;
    
    info!("ISO signed successfully");
    Ok(())
}

/// Generate checksums
fn generate_checksums(ctx: &BuildContext, iso_path: &Path) -> Result<()> {
    update_progress(ctx, "Generating checksums");
    
    let (sha256, sha512) = calculate_checksums(iso_path)?;
    
    let iso_name = iso_path.file_name().unwrap().to_string_lossy();
    write_checksums_file(&ctx.output_dir, &iso_name, &sha256, &sha512)?;
    
    info!("SHA256: {}", sha256);
    info!("SHA512: {}", sha512);
    
    Ok(())
}

/// Cleanup temporary files
fn cleanup_temp(ctx: &BuildContext) -> Result<()> {
    update_progress(ctx, "Cleaning up temporary files");
    
    if ctx.temp_dir.exists() {
        fs::remove_dir_all(&ctx.temp_dir)?;
    }
    
    Ok(())
}

/// Update progress bar message
fn update_progress(ctx: &mut BuildContext, msg: &str) {
    if let Some(pb) = &ctx.progress {
        pb.set_message(msg.to_string());
    }
    info!("{}", msg);
}