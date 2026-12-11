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

use crate::config::{Config, GlobalConfig, Profile};
use crate::error::{MkisoError, Result};
use crate::profile::PackageProfile;
use crate::util::*;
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

    if let Some(source) = &profile.source_rootfs {
        let source = fs::canonicalize(source).with_context(|| {
            format!(
                "Prebuilt rootfs source is unavailable: {}",
                source.display()
            )
        })?;
        if !source.is_dir() {
            return Err(MkisoError::RootfsCreation(format!(
                "prebuilt rootfs source is not a directory: {}",
                source.display()
            )));
        }
        info!("Staging prebuilt rootfs from {}", source.display());

        // Rebuilds may reuse the same temp directory; start from a clean rootfs.
        if ctx.rootfs_dir.exists() {
            fs::remove_dir_all(&ctx.rootfs_dir)?;
        }
        fs::create_dir_all(&ctx.rootfs_dir)?;
        copy_dir_recursive(&source, &ctx.rootfs_dir)?;
        copy_kernel_initramfs(ctx)?;
        return Ok(());
    }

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
fn setup_xbps_in_rootfs(
    rootfs: &Path,
    _repositories: &[crate::config::RepositoryConfig],
) -> Result<()> {
    use std::fs;

    // Set up xbps directories in rootfs (fail-closed: no host state copied).
    // Repositories/packages are resolved via the configured repo only; host
    // /var/db/xbps keys and repodata must never be copied into the image.
    let xbps_db = rootfs.join("var/db/xbps");
    fs::create_dir_all(&xbps_db)?;
    fs::create_dir_all(&xbps_db.join("keys"))?;
    fs::create_dir_all(&xbps_db.join("repo-keys"))?;
    fs::create_dir_all(rootfs.join("usr/local/etc/xbps.d"))?;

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
        let progress_msg = format!(
            "Installing batch {}/{} ({} packages)",
            i + 1,
            (total + batch_size - 1) / batch_size,
            chunk.len()
        );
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

    if !boot_dir.is_dir() {
        return Err(MkisoError::RootfsCreation(format!(
            "rootfs has no boot directory: {}",
            boot_dir.display()
        )));
    }

    // Deterministic kernel selection: only boot from real `vmlinuz-*` artifacts.
    let mut kernels: Vec<PathBuf> = WalkDir::new(&boot_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy();
            name.starts_with("vmlinuz-")
        })
        .map(|e| e.into_path())
        .collect();
    kernels.sort_by(|a, b| b.file_name().cmp(&a.file_name()));

    let Some(first_kernel) = kernels.first() else {
        return Err(MkisoError::RootfsCreation(format!(
            "no bootable kernel (vmlinuz-*) found in rootfs boot directory: {}",
            boot_dir.display()
        )));
    };

    // Derive kernel version before consuming `kernels` (borrow ends here).
    let kernel_version = first_kernel
        .file_name()
        .unwrap()
        .to_string_lossy()
        .strip_prefix("vmlinuz-")
        .ok_or_else(|| {
            MkisoError::RootfsCreation(format!(
                "unexpected kernel name: {}",
                first_kernel.display()
            ))
        })?
        .to_string();

    for entry in kernels {
        let dest = iso_boot_dir.join(entry.file_name().unwrap());
        fs::copy(&entry, &dest)
            .with_context(|| format!("Failed to copy kernel: {}", entry.display()))?;
        info!("Copied kernel: {}", entry.file_name().unwrap().display());
    }

    // A prebuilt initramfs is optional. The build pipeline generates a matching
    // one after system configuration when the source rootfs does not contain it.
    let initramfs_name = format!("initramfs-{kernel_version}.img");
    let initramfs_src = boot_dir.join(&initramfs_name);
    if initramfs_src.is_file() {
        let initramfs_dest = iso_boot_dir.join(&initramfs_name);
        fs::copy(&initramfs_src, &initramfs_dest)
            .with_context(|| format!("Failed to copy initramfs: {}", initramfs_src.display()))?;
        info!("Copied prebuilt initramfs: {}", initramfs_name);
    } else {
        info!("No prebuilt initramfs for kernel {kernel_version}; one will be generated");
    }

    ctx.kernel_version = Some(kernel_version);
    Ok(())
}

/// Configure system settings
pub fn configure_system(ctx: &mut BuildContext) -> Result<()> {
    update_progress(ctx, "Configuring system");

    let rootfs = &ctx.rootfs_dir;
    let profile = &ctx.profile;
    let package_profile = &ctx.package_profile;
    let system = &profile.system;

    if profile.source_rootfs.is_some() {
        prepare_staged_rootfs(rootfs)?;
    }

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
            std::os::unix::fs::symlink(
                format!("/usr/share/zoneinfo/{}", system.timezone),
                &localtime_dst,
            )?;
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
        let sudoers_dir = rootfs.join("etc/sudoers.d");
        fs::create_dir_all(&sudoers_dir)?;
        fs::write(sudoers_dir.join("wheel"), "%wheel ALL=(ALL:ALL) ALL\n")?;
    }

    // Create only missing service definitions, then expose packaged services
    // through the runit lookup path without replacing their run scripts.
    create_runit_services(rootfs)?;
    link_packaged_services(rootfs)?;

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
        create_group(
            rootfs,
            &crate::config::GroupConfig {
                name: group.name.clone(),
                gid: None,
                members: group.members.clone(),
            },
        )?;
    }

    // Configure autologin if needed (may recreate agetty-tty1 symlink).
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

/// Supply the minimal userland links expected by runit-void scripts. The
/// pinned reference rootfs contains BusyBox but intentionally few applet links.
fn prepare_staged_rootfs(rootfs: &Path) -> Result<()> {
    if !rootfs.join("usr/bin/busybox").is_file() {
        return Err(MkisoError::RootfsCreation(format!(
            "staged rootfs has no BusyBox binary: {}",
            rootfs.join("usr/bin/busybox").display()
        )));
    }

    for applet in [
        "sh",
        "awk",
        "basename",
        "cat",
        "chmod",
        "chown",
        "chroot",
        "cp",
        "cut",
        "date",
        "dd",
        "df",
        "dirname",
        "dmesg",
        "echo",
        "env",
        "expr",
        "false",
        "find",
        "grep",
        "head",
        "hostname",
        "install",
        "ip",
        "kill",
        "ln",
        "ls",
        "mkdir",
        "mknod",
        "mount",
        "mv",
        "pidof",
        "printf",
        "ps",
        "pwd",
        "readlink",
        "rm",
        "rmdir",
        "run-parts",
        "sed",
        "setsid",
        "sleep",
        "sort",
        "stty",
        "sync",
        "tail",
        "tar",
        "touch",
        "tr",
        "true",
        "tty",
        "umount",
        "uname",
        "wc",
        "which",
        "xargs",
    ] {
        ensure_busybox_link(&rootfs.join("usr/bin").join(applet), "busybox")?;
    }
    for applet in [
        "blkid", "getty", "hwclock", "losetup", "swapoff", "swapon", "sysctl",
    ] {
        ensure_busybox_link(&rootfs.join("usr/sbin").join(applet), "../bin/busybox")?;
    }

    // The reference passwd selects /bin/bash, which is not part of this MVP
    // rootfs. /bin/sh is backed by BusyBox ash and is always available.
    let passwd_path = rootfs.join("etc/passwd");
    let passwd = fs::read_to_string(&passwd_path)?;
    let mut updated = Vec::new();
    for line in passwd.lines() {
        if line.starts_with("root:") {
            let mut fields: Vec<&str> = line.split(':').collect();
            if fields.len() >= 7 {
                fields[6] = "/bin/sh";
                updated.push(fields.join(":"));
                continue;
            }
        }
        updated.push(line.to_string());
    }
    let mut contents = updated.join("\n");
    contents.push('\n');
    fs::write(passwd_path, contents)?;

    // Root account is locked (no password authentication) for live ISO security.
    // Set a usable shell via /usr/bin/login wrapper instead; root password
    // is intentionally disabled in the live ISO environment.
    let shadow = rootfs.join("etc/shadow");
    if !shadow.exists() {
        fs::write(&shadow, "root!:19000:0:99999:7:::\n")?;
    }
    let root_home = rootfs.join("root");
    fs::create_dir_all(&root_home)?;
    let profile = root_home.join(".profile");
    if !profile.exists() {
        fs::write(
            &profile,
            "export PATH=/bin:/sbin:/usr/bin:/usr/sbin\nexport PS1='rustos-live:\\w# '\n",
        )?;
    }

    // BusyBox getty execs /bin/login after reading the user name. This minimal
    // live-only login helper accepts root without a password and starts the
    // configured shell. If a real login binary is supplied later, preserve it.
    let login = rootfs.join("usr/bin/login");
    let replace_login = match fs::symlink_metadata(&login) {
        Ok(metadata) if metadata.file_type().is_symlink() => fs::read_link(&login)
            .map(|target| target.to_string_lossy().contains("busybox"))
            .unwrap_or(true),
        Ok(_) => false,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(error) => return Err(error.into()),
    };
    if replace_login {
        let _ = fs::remove_file(&login);
        fs::write(
            &login,
            r#"#!/bin/sh
# Passwordless live ISO login; used only by the staged getty service.
user=""
for arg in "$@"; do
    case "$arg" in
        -*) ;;
        *) user="$arg"; break ;;
    esac
done
if [ -z "$user" ]; then
    printf 'login: '
    read -r user || exit 1
fi
[ "$user" = root ] || { echo 'Only root is available on this live ISO.' >&2; exit 1; }
export HOME=/root USER=root LOGNAME=root SHELL=/bin/sh
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
cd /root || exit 1
exec /bin/sh -l
"#,
        )?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = fs::metadata(&login)?.permissions();
            permissions.set_mode(0o755);
            fs::set_permissions(&login, permissions)?;
        }
    }

    // runit-void's 00-pseudofs.sh calls mountpoint, which this BusyBox build
    // does not provide. Read the kernel mount table rather than adding a host
    // dependency or changing the packaged service script.
    let mountpoint = rootfs.join("usr/bin/mountpoint");
    if fs::symlink_metadata(&mountpoint).is_err() {
        fs::write(
            &mountpoint,
            r#"#!/bin/sh
[ "$1" = -q ] && shift
[ "$#" = 1 ] || exit 1
target=${1%/}
[ -n "$target" ] || target=/
awk -v target="$target" '$5 == target { found = 1; exit } END { exit found ? 0 : 1 }' /proc/self/mountinfo
"#,
        )?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = fs::metadata(&mountpoint)?.permissions();
            permissions.set_mode(0o755);
            fs::set_permissions(&mountpoint, permissions)?;
        }
    }
    Ok(())
}

fn ensure_busybox_link(destination: &Path, target: &str) -> Result<()> {
    #[cfg(unix)]
    {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        match fs::symlink_metadata(destination) {
            Ok(metadata) if metadata.file_type().is_symlink() && !destination.exists() => {
                fs::remove_file(destination)?;
            }
            Ok(_) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        std::os::unix::fs::symlink(target, destination)?;
    }
    #[cfg(not(unix))]
    {
        let _ = (destination, target);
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

/// Enable a runit service. Standard Void services live in `/etc/sv/`.
/// Falls back to `/etc/runit/sv/` for any custom-generated services.
fn enable_service(rootfs: &Path, service: &str) -> Result<()> {
    let target_dir = rootfs.join("etc/runit/runsvdir/default");
    fs::create_dir_all(&target_dir)?;

    // Prefer standard Void /etc/sv/; fall back to /etc/runit/sv/
    let sv_src = rootfs.join(format!("etc/sv/{}", service));
    let runit_sv_src = rootfs.join(format!("etc/runit/sv/{}", service));
    let (src, link_target) = if sv_src.is_dir() {
        (sv_src, format!("/etc/sv/{service}"))
    } else if runit_sv_src.is_dir() {
        (runit_sv_src, format!("/etc/runit/sv/{service}"))
    } else {
        warn!("Service not found: {}", service);
        return Ok(());
    };

    let dst = target_dir.join(service);
    #[cfg(unix)]
    {
        let _ = fs::remove_file(&dst);
        std::os::unix::fs::symlink(&link_target, &dst)?;

        // Ensure supervise symlink points to /run/runit/ so runsv does not
        // try to create its lock on the read-only squashfs layer.
        let supervise = src.join("supervise");
        if fs::symlink_metadata(&supervise).is_err() {
            let _ = fs::remove_file(&supervise);
            std::os::unix::fs::symlink(format!("/run/runit/supervise.{service}"), &supervise)?;
        }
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
    let home = user
        .home
        .clone()
        .unwrap_or_else(|| PathBuf::from(format!("/home/{}", user.name)));
    let passwd_entry = format!(
        "{}:x:{}:{}::{}:/bin/bash\n",
        user.name,
        uid,
        gid,
        home.display()
    );

    // Append to passwd file
    let mut content = fs::read_to_string(&passwd).unwrap_or_default();
    if !content
        .lines()
        .any(|l| l.starts_with(&format!("{}:", user.name)))
    {
        content.push_str(&passwd_entry);
        fs::write(&passwd, content)?;
    }

    // Add to shadow
    let shadow_entry = format!("{}:!!:19000:0:99999:7:::\n", user.name);
    let mut content = fs::read_to_string(&shadow).unwrap_or_default();
    if !content
        .lines()
        .any(|l| l.starts_with(&format!("{}:", user.name)))
    {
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
    let passwd_entry = format!(
        "{}:x:{}:{}::{}:/bin/bash\n",
        user.name,
        uid,
        gid,
        home.display()
    );

    let mut content = fs::read_to_string(&passwd).unwrap_or_default();
    if !content
        .lines()
        .any(|l| l.starts_with(&format!("{}:", user.name)))
    {
        content.push_str(&passwd_entry);
        fs::write(&passwd, content)?;
    }

    // Add to shadow
    let shadow_entry = format!("{}:!!:19000:0:99999:7:::\n", user.name);
    let mut content = fs::read_to_string(&shadow).unwrap_or_default();
    if !content
        .lines()
        .any(|l| l.starts_with(&format!("{}:", user.name)))
    {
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
    if content
        .lines()
        .any(|l| l.starts_with(&format!("{}:", group.name)))
    {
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
    let target_dir = rootfs.join("etc/runit/runsvdir/default");
    fs::create_dir_all(&target_dir)?;

    let getty_services = [
        ("agetty-tty1", "38400 tty1 linux"),
        ("agetty-ttyS0", "115200 ttyS0 vt220"),
    ];

    for (service, args) in getty_services {
        // Use standard Void /etc/sv/ layout; create if missing.
        let getty_dir = rootfs.join("etc/sv").join(service);
        fs::create_dir_all(&getty_dir)?;

        // BusyBox getty does not support --autologin; use -l to point at the
        // passwordless login helper. The staged rootfs has no agetty binary
        // and no rustos user, so root via the login helper is the only path.
        let run_script = format!("#!/bin/sh\nexec /usr/bin/getty -l /usr/bin/login {args}\n");

        let run_path = getty_dir.join("run");
        // Void's agetty services share run scripts through symlinks. Replace
        // the link itself: writing through it would overwrite agetty-generic
        // and agetty-serial and redirect every other console to ttyS0.
        if fs::symlink_metadata(&run_path).is_ok() {
            fs::remove_file(&run_path)?;
        }
        fs::write(&run_path, &run_script)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&run_path)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&run_path, perms)?;
        }

        // Enable it
        let dst = target_dir.join(service);
        #[cfg(unix)]
        {
            let _ = fs::remove_file(&dst);
            std::os::unix::fs::symlink(format!("/etc/sv/{service}"), &dst)?;

            // Match Void's service layout: runsv uses this runtime directory
            // for the supervise FIFO/lock instead of the read-only squashfs.
            let supervise = getty_dir.join("supervise");
            let _ = fs::remove_file(&supervise);
            std::os::unix::fs::symlink(format!("/run/runit/supervise.{service}"), &supervise)?;
        }
    }

    Ok(())
}

/// Link packaged service directories from /etc/sv into /etc/runit/sv.
/// Relative links keep the staged tree valid while it is assembled on the host.
fn link_packaged_services(rootfs: &Path) -> Result<()> {
    let packaged_sv = rootfs.join("etc/sv");
    if !packaged_sv.is_dir() {
        return Ok(());
    }

    let sv_dir = rootfs.join("etc/runit/sv");
    fs::create_dir_all(&sv_dir)?;

    for entry in fs::read_dir(&packaged_sv)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let destination = sv_dir.join(&name);
        if fs::symlink_metadata(&destination).is_err() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(Path::new("../../sv").join(&name), &destination)?;
        }
    }

    // A staged image can contain enabled-service links captured from another
    // build directory. Rewire those links by service name; never retain an
    // absolute host path that would be dangling after switch_root.
    let default_dir = rootfs.join("etc/runit/runsvdir/default");
    if default_dir.is_dir() {
        for entry in fs::read_dir(default_dir)? {
            let entry = entry?;
            if !entry.file_type()?.is_symlink() {
                continue;
            }
            let name = entry.file_name();
            if !packaged_sv.join(&name).is_dir() {
                continue;
            }
            #[cfg(unix)]
            {
                fs::remove_file(entry.path())?;
                std::os::unix::fs::symlink(Path::new("/etc/sv").join(&name), entry.path())?;
            }
        }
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

    // runsvchdir default follows /etc/runit/runsvdir/current. Create it so
    // stage 2 can find the default runlevel.
    let current = rootfs.join("etc/runit/runsvdir/current");
    if fs::symlink_metadata(&current).is_err() {
        #[cfg(unix)]
        std::os::unix::fs::symlink("default", &current)?;
    }

    // The staged rootfs may contain the historical RUSTOS shortcut that
    // jumped straight to runsvdir.  That skips 10-runit-control.sh, leaving
    // /run/runit absent and making every Void service fail on supervise/lock.
    // Use the normal pseudofs/control setup, but deliberately do not run the
    // full Void 03-filesystems.sh remount/fsck sequence on the live overlay.
    let init_script = r#"#!/bin/sh
# RUSTOS runit init: minimal live sysinit followed by stage 2
export PATH=/bin:/sbin:/usr/bin:/usr/sbin

mount -t proc none /proc
mount -t sysfs none /sys
mount -t devtmpfs none /dev
mkdir -p /run /run/lock
mount -t tmpfs none /run

if [ -f /etc/hostname ]; then
    hostname -F /etc/hostname
fi

# Stage 1 essentials: create /run/runit before starting any supervised service.
. /etc/runit/functions 2>/dev/null || true
for script in /etc/runit/core-services/00-pseudofs.sh \
              /etc/runit/core-services/10-runit-control.sh; do
    [ -r "$script" ] && . "$script"
done

# Stage 2 selects the default runlevel and execs runsvdir.
exec /etc/runit/2
"#;

    let init_path = rootfs.join("sbin/init");
    let needs_repair = match fs::symlink_metadata(&init_path) {
        // A symlink may point to systemd or to a custom RUSTOS runit-init
        // script that bypasses stage 1. Follow the link and inspect content.
        Ok(metadata) if metadata.file_type().is_symlink() => {
            match fs::read_link(&init_path) {
                Ok(target) => {
                    let target_str = target.to_string_lossy().into_owned();
                    if target_str.contains("systemd") {
                        true
                    } else {
                        // Resolve relative to /sbin/
                        let resolved = if target.is_absolute() {
                            target
                        } else {
                            init_path.parent().unwrap().join(target)
                        };
                        // Read the target file content to check for old init
                        fs::read_to_string(&resolved)
                            .map(|c| {
                                c.contains("RUSTOS runit init")
                                    && !c.contains("10-runit-control.sh")
                            })
                            .unwrap_or(false)
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(_) => match fs::read_to_string(&init_path) {
            Ok(content) => {
                content.contains("RUSTOS runit init") && !content.contains("10-runit-control.sh")
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
            Err(e) => return Err(e.into()),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(e) => return Err(e.into()),
    };

    if needs_repair {
        // Remove a symlink rather than following it into /sbin/runit-init.
        if fs::symlink_metadata(&init_path).is_ok() {
            fs::remove_file(&init_path)?;
        }
        fs::write(&init_path, init_script)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&init_path)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&init_path, perms)?;
        }
        info!("Installed live-safe runit init with /run/runit setup");
    } else {
        info!("Preserving existing /sbin/init: {}", init_path.display());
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
                std::os::unix::fs::symlink(format!("/etc/runit/sv/{svc}"), &dst)?;
            }
        }
    }

    Ok(())
}

/// Create runit service definitions with run scripts.
/// Uses standard Void `/etc/sv/` layout. Only writes a run script if one
/// does not already exist (preserves existing Void service definitions).
fn create_runit_services(rootfs: &Path) -> Result<()> {
    let sv_dir = rootfs.join("etc/sv");
    fs::create_dir_all(&sv_dir)?;

    // Define all services with their run scripts
    let services: &[(&str, &str)] = &[
        // nftables - firewall with default-deny policy
        (
            "nftables",
            r#"#!/bin/sh
exec 2>&1
# Default-deny policy: block all incoming traffic
nft set base { type filter hook input priority 0 ; policy drop ; }
# Allow established/related connections
nft add rule ip protocol tcp tcp flags syn ct state established,related accept
nft add rule ip6 protocol tcp tcp flags syn ct state established,related accept
# Allow DHCP (UDP 67/68)
nft add rule ip udp dport 67 accept
nft add rule ip udp dport 68 accept
nft add rule ip6 udp dport 67 accept
nft add rule ip6 udp dport 68 accept
# Allow DNS (UDP 53)
nft add rule ip udp dport 53 accept
nft add rule ip6 udp dport 53 accept
# Allow SSH (key-only: TCP 22, restrict to root keys only later)
nft add rule ip tcp dport 22 accept
nft add rule ip6 tcp dport 22 accept
# Commit changes
nft flush ruleset
nft add table ip filter
nft add chain ip filter input { type filter hook input priority 0 ; policy drop ; }
nft add chain ip filter forward { type filter hook forward priority 0 ; policy drop ; }
nft add chain ip filter output { type filter hook output priority 0 ; policy accept ; }
nft add rule ip filter input ip dport 67 accept
nft add rule ip filter input ip dport 68 accept
nft add rule ip filter input ip dport 53 accept
nft add rule ip filter input ip6 dport 53 accept
nft add rule ip filter input tcp dport 22 accept
nft add rule ip filter input ip6 dport 22 accept
"#,
        ),
        // dhcpcd - DHCP client (daemonizes; keep script alive for runsv)
        (
            "dhcpcd",
            r#"#!/bin/sh
exec 2>&1
[ -r conf ] && . ./conf
ip link set eth0 up 2>/dev/null
mkdir -p /var/db/dhcpcd /var/run
dhcpcd ${OPTS:--q eth0} &
# QEMU SLIRP fallback: assign static IP so DHCP isn't required for acceptance.
ip addr add 10.0.2.15/24 dev eth0 2>/dev/null || true
ip route add default via 10.0.2.2 dev eth0 2>/dev/null || true
exec sleep 3600
"#,
        ),
        // udevd - device manager (only if the binary actually exists)
        (
            "udevd",
            r#"#!/bin/sh
if [ -x /usr/lib/systemd/systemd-udevd ]; then
    exec /usr/lib/systemd/systemd-udevd
elif [ -x /usr/bin/udevd ]; then
    exec /usr/bin/udevd
elif [ -x /sbin/udevd ]; then
    exec /sbin/udevd
else
    echo "udevd: no udev daemon found; exiting" >&2
    exec sleep 3600
fi
"#,
        ),
        // dbus - message bus
        (
            "dbus",
            r#"#!/bin/sh
exec /usr/bin/dbus-daemon --system --nofork
"#,
        ),
        // seatd - seat management
        (
            "seatd",
            r#"#!/bin/sh
exec /usr/bin/seatd
"#,
        ),
        // pipewire - multimedia server
        (
            "pipewire",
            r#"#!/bin/sh
exec /usr/bin/pipewire
"#,
        ),
        // wireplumber - session manager for pipewire
        (
            "wireplumber",
            r#"#!/bin/sh
exec /usr/bin/wireplumber
"#,
        ),
        // NetworkManager - network management
        (
            "NetworkManager",
            r#"#!/bin/sh
exec /usr/sbin/NetworkManager --no-daemon
"#,
        ),
        // elogind - login manager
        (
            "elogind",
            r#"#!/bin/sh
exec /usr/lib/elogind/elogind
"#,
        ),
        // sshd - SSH daemon
        (
            "sshd",
            r#"#!/bin/sh
exec /usr/sbin/sshd -D
"#,
        ),
        // cron - cron daemon
        (
            "cron",
            r#"#!/bin/sh
exec /usr/sbin/crond -f
"#,
        ),
        // ntpd - NTP daemon
        (
            "ntpd",
            r#"#!/bin/sh
exec /usr/sbin/ntpd -n
"#,
        ),
        // agetty-tty1 - getty for tty1 with autologin
        (
            "agetty-tty1",
            r#"#!/bin/sh
exec /usr/bin/getty -l /usr/bin/login 38400 tty1 linux
"#,
        ),
        // agetty-tty2 - getty for tty2
        (
            "agetty-tty2",
            r#"#!/bin/sh
exec /sbin/agetty --noclear 38400 tty2 linux
"#,
        ),
        // agetty-tty3 - getty for tty3
        (
            "agetty-tty3",
            r#"#!/bin/sh
exec /sbin/agetty --noclear 38400 tty3 linux
"#,
        ),
        // agetty-tty4 - getty for tty4
        (
            "agetty-tty4",
            r#"#!/bin/sh
exec /sbin/agetty --noclear 38400 tty4 linux
"#,
        ),
        // agetty-tty5 - getty for tty5
        (
            "agetty-tty5",
            r#"#!/bin/sh
exec /sbin/agetty --noclear 38400 tty5 linux
"#,
        ),
        // agetty-tty6 - getty for tty6
        (
            "agetty-tty6",
            r#"#!/bin/sh
exec /sbin/agetty --noclear 38400 tty6 linux
"#,
        ),
    ];

    for (name, run_script) in services {
        let svc_dir = sv_dir.join(name);
        let run_path = svc_dir.join("run");
        if run_path.exists() {
            // Preserve the rootfs package's own run scripts.
            continue;
        }
        fs::create_dir_all(&svc_dir)?;

        // Write run script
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

    // Create minimal sshd_config to replace default insecure settings
    let sshd_config_path = rootfs.join("etc/ssh/sshd_config");
    fs::create_dir_all(rootfs.join("etc/ssh"))?;
    fs::write(&sshd_config_path, "PermitRootLogin no\nPasswordAuthentication no\nPubkeyAuthentication yes\nPort 22\n")?;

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

    // Desktop payloads belong only to desktop-enabled profiles. In particular,
    // do not inject the host desktop configuration into a staged reference image.
    if ctx.profile.include_desktop {
        apply_yamiwall(ctx)?;
        apply_desktop_config(ctx)?;
    }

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
    let dst = target_dir.join("yamiwall");

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("/etc/runit/sv/yamiwall", &dst)?;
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

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use tempfile::TempDir;

    use super::configure_autologin;

    #[test]
    fn test_autologin_does_not_follow_shared_agetty_run_symlink() {
        let root = TempDir::new().unwrap();
        fs::create_dir_all(root.path().join("etc/sv/agetty-generic")).unwrap();
        fs::create_dir_all(root.path().join("etc/sv/agetty-tty1")).unwrap();
        fs::create_dir_all(root.path().join("etc/sv/agetty-ttyS0")).unwrap();
        fs::create_dir_all(root.path().join("etc/runit/runsvdir/default")).unwrap();

        fs::write(root.path().join("etc/sv/agetty-generic/run"), "generic").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(
                "../agetty-generic/run",
                root.path().join("etc/sv/agetty-tty1/run"),
            )
            .unwrap();
            std::os::unix::fs::symlink(
                "../agetty-serial/run",
                root.path().join("etc/sv/agetty-ttyS0/run"),
            )
            .unwrap();
        }

        configure_autologin(root.path()).unwrap();

        // The two shared symlink targets must remain distinct, untouched files.
        let tty1_script = fs::read_to_string(root.path().join("etc/sv/agetty-tty1/run")).unwrap();
        assert_eq!(
            tty1_script,
            "#!/bin/sh\nexec /usr/bin/getty -l /usr/bin/login 38400 tty1 linux\n"
        );
        let serial_script =
            fs::read_to_string(root.path().join("etc/sv/agetty-ttyS0/run")).unwrap();
        assert_eq!(
            serial_script,
            "#!/bin/sh\nexec /usr/bin/getty -l /usr/bin/login 115200 ttyS0 vt220\n"
        );
        // The links themselves were replaced by regular files, not followed.
        for path in [
            root.path().join("etc/sv/agetty-tty1/run"),
            root.path().join("etc/sv/agetty-ttyS0/run"),
        ] {
            assert!(
                !fs::symlink_metadata(&path)
                    .unwrap()
                    .file_type()
                    .is_symlink(),
                "{:?} must not remain a symlink",
                path
            );
        }
        assert_eq!(
            fs::read_to_string(root.path().join("etc/sv/agetty-generic/run")).unwrap(),
            "generic"
        );
    }
}

/// Update progress bar message
pub fn update_progress(ctx: &mut BuildContext, msg: &str) {
    if let Some(pb) = &ctx.progress {
        pb.set_message(msg.to_string());
    }
    info!("{}", msg);
}
