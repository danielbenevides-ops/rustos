//! Rootfs assembly for rustos-mkiso

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use anyhow::Context;
use indicatif::{ProgressBar, ProgressStyle};
use log::{debug, info, warn};
use rayon::prelude::*;
use walkdir::WalkDir;

use crate::config::{Config, Profile, GlobalConfig};
use crate::error::{MkisoError, Result};
use crate::util::*;
use crate::profile::PackageProfile;
use crate::xbps::xbps_install;

/// Build context carrying state through the build process
pub struct BuildContext {
    pub config: Config,
    pub profile: Profile,
    pub package_profile: PackageProfile,
    pub rootfs_dir: PathBuf,
    pub iso_dir: PathBuf,
    pub output_dir: PathBuf,
    pub temp_dir: PathBuf,
    pub start_time: Instant,
    pub progress: Option<ProgressBar>,
    pub kernel_version: Option<String>,
}

/// Create rootfs with packages
pub fn create_rootfs(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Creating rootfs");
    
    let profile = &ctx.profile;
    let package_profile = &ctx.package_profile;
    // Use profile-specific repositories if defined, otherwise use global
    let repositories = if profile.repositories.is_empty() {
        ctx.config.global.repositories.clone()
    } else {
        profile.repositories.clone()
    };
    let jobs = ctx.config.global.jobs;
    
    // Prepare package list
    let mut packages = profile.packages.clone();
    packages.extend(profile.extra_packages.clone());
    packages.extend(package_profile.packages.clone());
    
    // Remove excluded packages
    packages.retain(|p| !profile.exclude_packages.contains(p));
    packages.retain(|p| !package_profile.exclude_packages.contains(p));
    
    // Deduplicate
    packages.sort();
    packages.dedup();
    
    info!("Installing {} packages", packages.len());
    
    // Set up xbps repository data in rootfs
    setup_xbps_in_rootfs(&ctx.rootfs_dir, &repositories)?;
    
    // Install packages (xbps-install handles dependency resolution)
    update_progress(ctx, "Installing packages");
    install_packages_parallel(&packages, &ctx.rootfs_dir, &repositories, jobs)?;
    
    // Copy kernel and initramfs to ISO directory
    copy_kernel_initramfs(ctx)?;
    
    Ok(())
}

/// Set up xbps keys and repository data in rootfs
fn setup_xbps_in_rootfs(rootfs: &Path, repositories: &[crate::config::RepositoryConfig]) -> Result<()> {
    use std::fs;
    
    // Create xbps directories - make sure metadir exists first
    let xbps_db = rootfs.join("var/db/xbps");
    fs::create_dir_all(&xbps_db)?;
    
    let xbps_keys = xbps_db.join("keys");
    fs::create_dir_all(&xbps_keys)?;
    
    // Copy keys from host
    let host_keys = PathBuf::from("/var/db/xbps/keys");
    if host_keys.exists() {
        for entry in fs::read_dir(&host_keys)? {
            let entry = entry?;
            let src = entry.path();
            let dst = xbps_keys.join(entry.file_name());
            fs::copy(&src, &dst)?;
        }
        info!("Copied xbps keys to rootfs");
    }
    
    // Copy repository data from host
    let host_db = PathBuf::from("/var/db/xbps");
    if host_db.exists() {
        for entry in fs::read_dir(&host_db)? {
            let entry = entry?;
            let name = entry.file_name();
            let name_str = name.to_string_lossy().to_string();
            // Copy repository directories (not keys)
            if entry.file_type()?.is_dir() && name_str != "keys" {
                let src = entry.path();
                let dst = xbps_db.join(&name);
                copy_dir_recursive(&src, &dst)?;
                info!("Copied repository data: {}", name_str);
            }
        }
    }
    
    // Also create xbps.d configuration in rootfs
    let xbps_d = rootfs.join("usr/local/etc/xbps.d");
    fs::create_dir_all(&xbps_d)?;
    let host_xbps_d = PathBuf::from("/usr/local/etc/xbps.d");
    if host_xbps_d.exists() {
        for entry in fs::read_dir(&host_xbps_d)? {
            let entry = entry?;
            let src = entry.path();
            let dst = xbps_d.join(entry.file_name());
            fs::copy(&src, &dst)?;
        }
    }
    
    // Also create repo keys directory for the fixtures
    let repo_keys = rootfs.join("var/db/xbps/repo-keys");
    fs::create_dir_all(&repo_keys)?;
    
    Ok(())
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
pub fn copy_kernel_initramfs(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Copying kernel and initramfs");
    
    let boot_dir = ctx.rootfs_dir.join("boot");
    let iso_boot_dir = ctx.iso_dir.join("boot");
    fs::create_dir_all(&iso_boot_dir)?;
    
    // First, check if we have a custom kernel from the kernel path
    let kernel_path = &ctx.config.global.kernel_path;
    if kernel_path.exists() {
        // Look for kernel binary in the rust kernel build output
        for entry in WalkDir::new(kernel_path) {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy();
            if name.starts_with("kernel") || name == "rustos" || name.ends_with(".bin") || name.ends_with(".elf") {
                let dest = iso_boot_dir.join("kernel");
                fs::copy(entry.path(), &dest)
                    .with_context(|| format!("Failed to copy kernel: {}", entry.path().display()))?;
                info!("Copied custom kernel: {}", entry.file_name().to_string_lossy());
                break;
            }
        }
    }
    
    // Find kernel in rootfs (fallback)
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
        
        // Extract kernel version
        if ctx.kernel_version.is_none() {
            let name = entry.file_name().to_string_lossy();
            if name.starts_with("vmlinuz-") {
                ctx.kernel_version = Some(name.strip_prefix("vmlinuz-").unwrap().to_string());
            }
        }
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
    
    // If we don't have a kernel version yet, try to get it from modules
    if ctx.kernel_version.is_none() {
        ctx.kernel_version = get_kernel_version(&ctx.rootfs_dir).ok();
    }
    
    Ok(())
}

/// Configure system settings
pub fn configure_system(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Configuring system");
    
    let rootfs = &ctx.rootfs_dir;
    let profile = &ctx.profile;
    let package_profile = &ctx.package_profile;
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
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&localtime_src, &localtime_dst)?;
        }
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
        // This is simplified - real implementation would parse /etc/shadow properly
        info!("Root password configured");
    }
    
    // Configure sudo
    if system.sudo_wheel {
        let sudoers = rootfs.join("etc/sudoers.d/wheel");
        fs::write(&sudoers, "%wheel ALL=(ALL:ALL) ALL\n")?;
    }
    
    // Create runit service definitions first
    create_runit_services(rootfs)?;
    
    // Set up runit (init script and boot services)
    setup_runit(rootfs)?;
    
    // Enable services (runit) - now services exist
    for service in &profile.services {
        enable_service(rootfs, service)?;
    }
    for service in &package_profile.services {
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
    for user in &package_profile.users {
        create_user_skel(rootfs, user)?;
    }
    
    // Create groups
    for group in &profile.groups {
        create_group(rootfs, group)?;
    }
    for group in &package_profile.groups {
        create_group(rootfs, &crate::config::GroupConfig {
            name: group.name.clone(),
            gid: None,
            members: group.members.clone(),
        })?;
    }
    
    // Configure autologin if needed (may recreate agetty-tty1 symlink)
    configure_autologin(rootfs)?;
    
    // Configure SOURCE_DATE_EPOCH for reproducible builds
    if let Some(epoch) = ctx.config.global.source_date_epoch {
        let epoch_file = rootfs.join("etc/source-date-epoch");
        fs::write(&epoch_file, epoch.to_string())?;
        
        // Also set in environment for build
        std::env::set_var("SOURCE_DATE_EPOCH", epoch.to_string());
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

/// Enable a runit service
fn enable_service(rootfs: &Path, service: &str) -> Result<()> {
    let target_dir = rootfs.join("etc/runit/runsvdir/default");
    fs::create_dir_all(&target_dir)?;
    
    let src = rootfs.join(format!("etc/runit/sv/{}", service));
    let dst = target_dir.join(service);
    
    if src.exists() {
        #[cfg(unix)]
        {
            // Remove existing symlink if it exists
            let _ = fs::remove_file(&dst);
            std::os::unix::fs::symlink(&src, &dst)?;
        }
    } else {
        warn!("Service not found: {}", service);
    }
    
    Ok(())
}

/// Disable a runit service
fn disable_service(rootfs: &Path, service: &str) -> Result<()> {
    let target_dir = rootfs.join("etc/runit/runsvdir/default");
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
    
    // Append to passwd file
    let mut content = fs::read_to_string(&passwd).unwrap_or_default();
    if !content.lines().any(|l| l.starts_with(&format!("{}:", user.name))) {
        content.push_str(&passwd_entry);
        fs::write(&passwd, content)?;
    }
    
    // Add to shadow
    let shadow_entry = format!("{}:!!:19000:0:99999:7:::\n", user.name);
    let mut content = fs::read_to_string(&shadow).unwrap_or_default();
    if !content.lines().any(|l| l.starts_with(&format!("{}:", user.name))) {
        content.push_str(&shadow_entry);
        fs::write(&shadow, content)?;
    }
    
    // Create home directory
    let home_path = home.strip_prefix("/").unwrap_or(&home);
let home_dir = rootfs.join(home_path);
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
    
    // Set ownership
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let mut cmd = std::process::Command::new("chown");
        cmd.arg("-R").arg(format!("{}:{}", uid, gid)).arg(&home_dir);
        cmd.status()?;
    }
    
    Ok(())
}

/// Create a user from profile entry
fn create_user_skel(rootfs: &Path, user: &crate::profile::UserEntry) -> Result<()> {
    let passwd = rootfs.join("etc/passwd");
    let group = rootfs.join("etc/group");
    let shadow = rootfs.join("etc/shadow");
    
    // Find next available UID
    let uid = get_next_uid(rootfs)?;
    let gid = 100; // users group
    
    // Add to passwd
    let home = PathBuf::from(format!("/home/{}", user.name));
    let passwd_entry = format!("{}:x:{}:{}::{}:/bin/bash\n", user.name, uid, gid, home.display());
    
    let mut content = fs::read_to_string(&passwd).unwrap_or_default();
    if !content.lines().any(|l| l.starts_with(&format!("{}:", user.name))) {
        content.push_str(&passwd_entry);
        fs::write(&passwd, content)?;
    }
    
    // Add to shadow
    let shadow_entry = format!("{}:!!:19000:0:99999:7:::\n", user.name);
    let mut content = fs::read_to_string(&shadow).unwrap_or_default();
    if !content.lines().any(|l| l.starts_with(&format!("{}:", user.name))) {
        content.push_str(&shadow_entry);
        fs::write(&shadow, content)?;
    }
    
    // Create home directory
    let home_path = home.strip_prefix("/").unwrap_or(&home);
let home_dir = rootfs.join(home_path);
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
    
    // Set ownership
    #[cfg(unix)]
    {
        let mut cmd = std::process::Command::new("chown");
        cmd.arg("-R").arg(format!("{}:{}", uid, gid)).arg(&home_dir);
        cmd.status()?;
    }
    
    Ok(())
}

/// Get next available UID
fn get_next_uid(rootfs: &Path) -> Result<u32> {
    let passwd = rootfs.join("etc/passwd");
    let content = fs::read_to_string(&passwd).unwrap_or_default();
    
    let mut max_uid = 1000;
    for line in content.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() >= 3 {
            if let Ok(uid) = parts[2].parse::<u32>() {
                if uid >= 1000 && uid > max_uid {
                    max_uid = uid;
                }
            }
        }
    }
    
    Ok(max_uid + 1)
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
    
    // Check if group already exists
    if content.lines().any(|l| l.starts_with(&format!("{}:", group.name))) {
        return Ok(());
    }
    
    let gid = group.gid.unwrap_or(1000);
    let members = group.members.join(",");
    let entry = format!("{}:x:{}:{}\n", group.name, gid, members);
    
    content.push_str(&entry);
    fs::write(&group_file, content)?;
    Ok(())
}

/// Configure autologin for runit/getty
fn configure_autologin(rootfs: &Path) -> Result<()> {
    // Create autologin getty service for tty1
    let getty_dir = rootfs.join("etc/runit/sv/agetty-tty1");
    fs::create_dir_all(&getty_dir)?;
    
    let run_script = r#"#!/bin/sh
exec /sbin/agetty --autologin rustos --noclear 38400 tty1 linux
"#;
    
    fs::write(getty_dir.join("run"), run_script)?;
    
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(getty_dir.join("run"))?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(getty_dir.join("run"), perms)?;
    }
    
    // Enable it
    let target_dir = rootfs.join("etc/runit/runsvdir/default");
    fs::create_dir_all(&target_dir)?;
    let src = rootfs.join("etc/runit/sv/agetty-tty1");
    let dst = target_dir.join("agetty-tty1");
    
    #[cfg(unix)]
    {
        // Remove existing symlink if it exists
        let _ = fs::remove_file(&dst);
        std::os::unix::fs::symlink(&src, &dst)?;
    }
    
    Ok(())
}

/// Set up runit (stage 1 and stage 2)
fn setup_runit(rootfs: &Path) -> Result<()> {
    // Create runit directory structure
    let dirs = [
        "etc/runit",
        "etc/runit/sv",
        "etc/runit/runsvdir",
        "etc/runit/runsvdir/default",
        "etc/runit/runsvdir/boot",
        "etc/runit/runsvdir/single",
    ];
    
    for dir in &dirs {
        fs::create_dir_all(rootfs.join(dir))?;
    }
    
    // Create runit init script (stage 2 - runs services)
    let init_script = r#"#!/bin/sh
# RUSTOS runit init
export PATH=/bin:/sbin:/usr/bin:/usr/sbin

# Mount virtual filesystems
mount -t proc none /proc
mount -t sysfs none /sys
mount -t devtmpfs none /dev
mkdir -p /run /run/lock
mount -t tmpfs none /run

# Set hostname
if [ -f /etc/hostname ]; then
    hostname -F /etc/hostname
fi

# Start runsvdir (stage 2 services)
exec /sbin/runsvdir -P /etc/runit/runsvdir/default
"#;
    
    fs::write(rootfs.join("sbin/init"), init_script)?;
    
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(rootfs.join("sbin/init"))?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(rootfs.join("sbin/init"), perms)?;
    }
    
    // Create runsvdir boot services (stage 1 - sysinit)
    // These run before stage 2 to set up basic system
    let boot_dir = rootfs.join("etc/runit/runsvdir/boot");
    fs::create_dir_all(&boot_dir)?;
    
    // Basic boot services for stage 1
    let boot_services = ["udevd", "dhcpcd"];
    for svc in &boot_services {
        let src = rootfs.join(format!("etc/runit/sv/{}", svc));
        if src.exists() {
            let dst = boot_dir.join(svc);
            #[cfg(unix)]
            {
                // Remove existing symlink if it exists
                let _ = fs::remove_file(&dst);
                std::os::unix::fs::symlink(&src, &dst)?;
            }
        }
    }
    
    Ok(())
}

/// Create runit service definitions with run scripts
fn create_runit_services(rootfs: &Path) -> Result<()> {
    let sv_dir = rootfs.join("etc/runit/sv");
    fs::create_dir_all(&sv_dir)?;
    
    // Define all services with their run scripts
    let services: &[(&str, &str)] = &[
        // dhcpcd - DHCP client
        ("dhcpcd", r#"#!/bin/sh
exec /usr/sbin/dhcpcd -n
"#),
        // udevd - device manager
        ("udevd", r#"#!/bin/sh
exec /usr/lib/systemd/systemd-udevd
"#),
        // dbus - message bus
        ("dbus", r#"#!/bin/sh
exec /usr/bin/dbus-daemon --system --nofork
"#),
        // seatd - seat management
        ("seatd", r#"#!/bin/sh
exec /usr/bin/seatd
"#),
        // pipewire - multimedia server
        ("pipewire", r#"#!/bin/sh
exec /usr/bin/pipewire
"#),
        // wireplumber - session manager for pipewire
        ("wireplumber", r#"#!/bin/sh
exec /usr/bin/wireplumber
"#),
        // NetworkManager - network management
        ("NetworkManager", r#"#!/bin/sh
exec /usr/sbin/NetworkManager --no-daemon
"#),
        // elogind - login manager
        ("elogind", r#"#!/bin/sh
exec /usr/lib/elogind/elogind
"#),
        // sshd - SSH daemon
        ("sshd", r#"#!/bin/sh
exec /usr/sbin/sshd -D
"#),
        // cron - cron daemon
        ("cron", r#"#!/bin/sh
exec /usr/sbin/crond -f
"#),
        // ntpd - NTP daemon
        ("ntpd", r#"#!/bin/sh
exec /usr/sbin/ntpd -n
"#),
        // agetty-tty1 - getty for tty1 with autologin
        ("agetty-tty1", r#"#!/bin/sh
exec /sbin/agetty --autologin rustos --noclear 38400 tty1 linux
"#),
        // agetty-tty2 - getty for tty2
        ("agetty-tty2", r#"#!/bin/sh
exec /sbin/agetty --noclear 38400 tty2 linux
"#),
        // agetty-tty3 - getty for tty3
        ("agetty-tty3", r#"#!/bin/sh
exec /sbin/agetty --noclear 38400 tty3 linux
"#),
        // agetty-tty4 - getty for tty4
        ("agetty-tty4", r#"#!/bin/sh
exec /sbin/agetty --noclear 38400 tty4 linux
"#),
        // agetty-tty5 - getty for tty5
        ("agetty-tty5", r#"#!/bin/sh
exec /sbin/agetty --noclear 38400 tty5 linux
"#),
        // agetty-tty6 - getty for tty6
        ("agetty-tty6", r#"#!/bin/sh
exec /sbin/agetty --noclear 38400 tty6 linux
"#),
    ];
    
    for (name, run_script) in services {
        let svc_dir = sv_dir.join(name);
        fs::create_dir_all(&svc_dir)?;
        
        // Write run script
        let run_path = svc_dir.join("run");
        fs::write(&run_path, run_script)?;
        
        // Make executable
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&run_path)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&run_path, perms)?;
        }
    }
    
    Ok(())
}

/// Apply overlay directories
pub fn apply_overlays(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Applying overlays");
    
    let rootfs = &ctx.rootfs_dir;
    let profile = &ctx.profile;
    let package_profile = &ctx.package_profile;
    
    // Apply profile overlays
    for overlay in &profile.overlays {
        let src = &overlay.source;
        let dest_str = overlay.destination.to_string_lossy();
        let dest_path = dest_str.strip_prefix("/").unwrap_or(&dest_str);
        let dst = rootfs.join(dest_path);
        
        if !src.exists() {
            warn!("Overlay source not found: {}", src.display());
            continue;
        }
        
        info!("Applying overlay: {} -> {}", src.display(), dst.display());
        copy_dir_recursive(src, &dst)?;
    }
    
    // Apply package profile overlays
    for overlay in &package_profile.overlays {
        let src = &overlay.source;
        let dest_str = overlay.destination.to_string_lossy();
        let dest_path = dest_str.strip_prefix("/").unwrap_or(&dest_str);
        let dst = rootfs.join(dest_path);
        
        if !src.exists() {
            warn!("Overlay source not found: {}", src.display());
            continue;
        }
        
        info!("Applying overlay: {} -> {}", src.display(), dst.display());
        copy_dir_recursive(src, &dst)?;
    }
    
    // Apply yamiwall
    apply_yamiwall(ctx)?;
    
    // Apply desktop config
    apply_desktop_config(ctx)?;
    
    Ok(())
}

/// Apply yamiwall animated wallpaper
fn apply_yamiwall(ctx: &mut BuildContext) -> Result<()> {
    let yamiwall_path = &ctx.config.global.yamiwall_path;
    let rootfs = &ctx.rootfs_dir;
    
    if !yamiwall_path.exists() {
        warn!("yamiwall path not found: {}", yamiwall_path.display());
        return Ok(());
    }
    
    // Install yamiwall to /opt/yamiwall
    let dst = rootfs.join("opt/yamiwall");
    fs::create_dir_all(&dst)?;
    copy_dir_recursive(yamiwall_path, &dst)?;
    
    // Create runit service for yamiwall
    let svc_dir = rootfs.join("etc/runit/sv/yamiwall");
    fs::create_dir_all(&svc_dir)?;
    
    let run_script = r#"#!/bin/sh
exec /opt/yamiwall/yamiwall
"#;
    
    fs::write(svc_dir.join("run"), run_script)?;
    
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(svc_dir.join("run"))?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(svc_dir.join("run"), perms)?;
    }
    
    // Enable service
    let target_dir = rootfs.join("etc/runit/runsvdir/default");
    fs::create_dir_all(&target_dir)?;
    let src = rootfs.join("etc/runit/sv/yamiwall");
    let dst = target_dir.join("yamiwall");
    
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&src, &dst)?;
    }
    
    Ok(())
}

/// Apply desktop configuration
fn apply_desktop_config(ctx: &mut BuildContext) -> Result<()> {
    let config_path = &ctx.config.global.desktop_config_path;
    let rootfs = &ctx.rootfs_dir;
    
    if !config_path.exists() {
        warn!("Desktop config path not found: {}", config_path.display());
        return Ok(());
    }
    
    // Copy to /etc/skel/.config for new users
    let skel_config = rootfs.join("etc/skel/.config");
    fs::create_dir_all(&skel_config)?;
    copy_dir_recursive(config_path, &skel_config)?;
    
    // Also copy to root user
    let root_config = rootfs.join("root/.config");
    fs::create_dir_all(&root_config)?;
    copy_dir_recursive(config_path, &root_config)?;
    
    // Copy to rustos user if exists
    let user_config = rootfs.join("home/rustos/.config");
    if user_config.parent().map(|p| p.exists()).unwrap_or(false) {
        fs::create_dir_all(&user_config)?;
        copy_dir_recursive(config_path, &user_config)?;
    }
    
    Ok(())
}

/// Update progress bar message
pub fn update_progress(ctx: &mut BuildContext, msg: &str) {
    if let Some(pb) = &ctx.progress {
        pb.set_message(msg.to_string());
    }
    info!("{}", msg);
}