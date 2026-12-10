//! Bootloader configuration for rustos-mkiso
//! GRUB2 for BIOS and UEFI with theme support

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::{Config, Profile};
use crate::error::{MkisoError, Result};
use crate::util::*;
use anyhow::Context;
use log::{info, warn};

/// Configure bootloader (GRUB2 for BIOS, GRUB2-EFI for UEFI)
pub fn configure_bootloader(ctx: &mut crate::rootfs::BuildContext) -> Result<()> {
    crate::rootfs::update_progress(ctx, "Configuring bootloader");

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

    // Copy GRUB theme if specified
    if let Some(theme_path) = &bootloader.grub_theme {
        copy_grub_theme(ctx, theme_path, &grub_dir)?;
    }

    Ok(())
}

/// Generate GRUB configuration
fn generate_grub_cfg(ctx: &crate::rootfs::BuildContext, grub_dir: &Path) -> Result<()> {
    let kernel_version = ctx.kernel_version.as_deref().ok_or_else(|| {
        MkisoError::BootloaderConfig("kernel version is required before GRUB configuration".into())
    })?;
    let grub_cfg = grub_config(
        kernel_version,
        &ctx.profile.kernel_params.join(" "),
        ctx.profile.bootloader.grub_timeout,
    );

    fs::write(grub_dir.join("grub.cfg"), &grub_cfg)?;
    // loopback.cfg is used by some GRUB ISO entry points. It must refer to the
    // same ISO boot artifacts; /boot is not inside void.squashfs.
    fs::write(grub_dir.join("loopback.cfg"), grub_cfg)?;
    Ok(())
}

fn grub_config(kernel_version: &str, kernel_params: &str, timeout: u32) -> String {
    format!(
        r#"set timeout={timeout}
set default=0

serial --unit=0 --speed=115200 --word=8 --parity=no --stop=1
terminal_input serial console
terminal_output serial gfxterm
insmod all_video
insmod png
insmod gfxterm
set gfxmode=auto

menuentry "RUSTOS Live" {{
    linux /boot/vmlinuz-{kernel_version} {kernel_params} console=tty0 console=ttyS0,115200n8
    initrd /boot/initramfs-{kernel_version}.img
}}

menuentry "RUSTOS Live (debug)" {{
    linux /boot/vmlinuz-{kernel_version} {kernel_params} debug loglevel=7 console=tty0 console=ttyS0,115200n8
    initrd /boot/initramfs-{kernel_version}.img
}}
"#
    )
}

/// Build GRUB BIOS image
/// Early GRUB config embedded into the BIOS core.img.
///
/// Forces the serial console before `normal.mod` loads `/boot/grub/grub.cfg`,
/// so BIOS/El Torito boots produce serial output instead of garbled VGA/gfxterm.
pub(crate) fn bios_early_serial_cfg() -> String {
    "serial --unit=0 --speed=115200 --word=8 --parity=no --stop=1\n\
     terminal_input serial\n\
     terminal_output serial\n"
        .to_string()
}

fn build_grub_bios(ctx: &crate::rootfs::BuildContext, _grub_dir: &Path) -> Result<()> {
    let iso_dir = &ctx.iso_dir;
    let boot_dir = iso_dir.join("boot");

    // Create BIOS boot directory
    let bios_dir = boot_dir.join("grub/i386-pc");
    fs::create_dir_all(&bios_dir)?;

    // Embed an early GRUB config so the BIOS console switches to serial
    // *before* normal.mod loads /boot/grub/grub.cfg. Without this, core.img
    // emits its early output (and gfxterm, which has no font yet) to VGA,
    // producing garbled video and no serial output on SeaBIOS/El Torito boots.
    let early_cfg = iso_dir.join("boot/grub/bios-early.cfg");
    fs::write(&early_cfg, bios_early_serial_cfg())?;

    // Generate the El Torito boot image with the early config embedded.
    // BIOS CD boot must use the `i386-pc-eltorito` target (matching
    // grub-mkrescue), which produces `eltorito.img`. Using the plain
    // `i386-pc` `core.img` boots to a garbled VGA console with no serial
    // output on SeaBIOS/El Torito no-emulation boots.
    let mut cmd = Command::new("grub-mkimage");
    cmd.arg("-O").arg("i386-pc-eltorito");
    cmd.arg("-o").arg(bios_dir.join("eltorito.img"));
    cmd.arg("-p").arg("/boot/grub");
    cmd.arg("-c").arg(&early_cfg);
    cmd.args(&[
        "biosdisk",
        "part_msdos",
        "part_gpt",
        "fat",
        "ext2",
        "iso9660",
        "normal",
        "configfile",
        "linux",
        "chain",
        "search",
        "loopback",
        "all_video",
        "png",
        "gfxterm",
        "serial",
        "terminal",
    ]);

    let output = cmd.output()?;
    if !output.status.success() {
        return Err(MkisoError::BootloaderConfig(format!(
            "grub-mkimage (BIOS) failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }

    let grub_lib = PathBuf::from("/usr/lib/grub/i386-pc");
    if !grub_lib.is_dir() {
        return Err(MkisoError::BootloaderConfig(format!(
            "GRUB BIOS module directory not found: {}",
            grub_lib.display()
        )));
    }
    copy_dir_recursive(&grub_lib, &bios_dir)?;

    let boot_hybrid = grub_lib.join("boot_hybrid.img");
    if !boot_hybrid.is_file() {
        return Err(MkisoError::BootloaderConfig(format!(
            "GRUB hybrid boot image not found: {}",
            boot_hybrid.display()
        )));
    }
    fs::copy(&boot_hybrid, bios_dir.join("boot_hybrid.img"))?;
    require_non_empty_file(&bios_dir.join("eltorito.img"), "GRUB BIOS El Torito image")?;
    Ok(())
}

/// Build GRUB UEFI image
fn build_grub_efi(
    ctx: &crate::rootfs::BuildContext,
    grub_dir: &Path,
    efi_dir: &Path,
) -> Result<()> {
    let efi_binary = efi_dir.join("BOOTX64.EFI");
    let mut cmd = Command::new("grub-mkimage");
    cmd.arg("-O").arg("x86_64-efi");
    cmd.arg("-o").arg(&efi_binary);
    cmd.arg("-p").arg("/boot/grub");
    cmd.args(&[
        "part_gpt",
        "part_msdos",
        "fat",
        "ext2",
        "iso9660",
        "normal",
        "configfile",
        "linux",
        "chain",
        "search",
        "loopback",
        "efi_gop",
        "all_video",
        "gfxterm",
        "png",
        "serial",
        "terminal",
    ]);

    let output = cmd.output()?;
    if !output.status.success() {
        return Err(MkisoError::BootloaderConfig(format!(
            "grub-mkimage (UEFI) failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    require_non_empty_file(&efi_binary, "GRUB UEFI executable")?;

    let grub_efi_lib = PathBuf::from("/usr/lib/grub/x86_64-efi");
    if !grub_efi_lib.is_dir() {
        return Err(MkisoError::BootloaderConfig(format!(
            "GRUB UEFI module directory not found: {}",
            grub_efi_lib.display()
        )));
    }
    let target = ctx.iso_dir.join("boot/grub/x86_64-efi");
    fs::create_dir_all(&target)?;
    copy_dir_recursive(&grub_efi_lib, &target)?;

    create_efi_boot_image(ctx, efi_dir, &efi_binary, grub_dir.join("grub.cfg"))
}

fn create_efi_boot_image(
    ctx: &crate::rootfs::BuildContext,
    efi_dir: &Path,
    efi_binary: &Path,
    grub_cfg: PathBuf,
) -> Result<()> {
    let image = efi_dir.join("efiboot.img");
    let size_mb = ctx.profile.bootloader.esp_size_mb.max(4);
    run_tool(
        Command::new("mformat")
            .arg("-i")
            .arg(&image)
            .arg("-C")
            .arg("-h")
            .arg("64")
            .arg("-s")
            .arg("32")
            .arg("-t")
            .arg(size_mb.to_string())
            .arg("::"),
        "mformat (EFI boot image)",
    )?;
    run_tool(
        Command::new("mmd").arg("-i").arg(&image).arg("::/EFI"),
        "mmd EFI",
    )?;
    run_tool(
        Command::new("mmd").arg("-i").arg(&image).arg("::/EFI/BOOT"),
        "mmd EFI/BOOT",
    )?;
    run_tool(
        Command::new("mcopy")
            .arg("-i")
            .arg(&image)
            .arg(efi_binary)
            .arg("::/EFI/BOOT/BOOTX64.EFI"),
        "mcopy BOOTX64.EFI",
    )?;
    run_tool(
        Command::new("mcopy")
            .arg("-i")
            .arg(&image)
            .arg(grub_cfg)
            .arg("::/EFI/BOOT/grub.cfg"),
        "mcopy grub.cfg",
    )?;
    require_non_empty_file(&image, "EFI FAT boot image")
}

fn run_tool(cmd: &mut Command, description: &str) -> Result<()> {
    let output = cmd.output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(MkisoError::BootloaderConfig(format!(
            "{} failed: {}",
            description,
            String::from_utf8_lossy(&output.stderr)
        )))
    }
}

fn require_non_empty_file(path: &Path, description: &str) -> Result<()> {
    if path.is_file() && path.metadata()?.len() > 0 {
        Ok(())
    } else {
        Err(MkisoError::BootloaderConfig(format!(
            "{} missing or empty: {}",
            description,
            path.display()
        )))
    }
}

/// Copy GRUB theme
fn copy_grub_theme(
    ctx: &crate::rootfs::BuildContext,
    theme_path: &str,
    grub_dir: &Path,
) -> Result<()> {
    let src = PathBuf::from(theme_path);
    if !src.exists() {
        warn!("GRUB theme not found: {}", theme_path);
        return Ok(());
    }

    let dst = grub_dir.join("themes").join(src.file_name().unwrap());
    fs::create_dir_all(&dst)?;
    copy_dir_recursive(&src, &dst)?;

    // Update grub.cfg to use theme
    let grub_cfg_path = grub_dir.join("grub.cfg");
    let mut content = fs::read_to_string(&grub_cfg_path)?;

    // Add theme configuration
    let theme_line = format!("insmod {}\n", dst.file_name().unwrap().to_string_lossy());
    let theme_config = format!(
        "set theme=/{}/theme.txt\n",
        dst.strip_prefix(&ctx.iso_dir).unwrap().display()
    );

    // Insert after terminal_output
    content = content.replacen(
        "terminal_output gfxterm",
        &format!("terminal_output gfxterm\n{}", theme_config),
        1,
    );

    fs::write(&grub_cfg_path, content)?;

    Ok(())
}

fn required_initramfs_modules(profile: &Profile) -> Vec<String> {
    let mut modules = profile.initramfs_modules.clone();
    modules.extend(
        [
            "virtio_blk",
            "virtio_pci",
            "virtio_net",
            "virtio_ring",
            "virtio",
            "virtio_mmio",
            "virtio_input",
            "virtio_balloon",
            "virtio_mem",
            "virtio_dma_buf",
            "virtio_pci_legacy_dev",
            "virtio_pci_modern_dev",
            "scsi_mod",
            "sd_mod",
            "sr_mod",
            "cdrom",
            "loop",
            "squashfs",
            "overlay",
            "isofs",
            "ext4",
            "fat",
            "vfat",
            "nls_cp437",
            "nls_iso8859_1",
            "nls_utf8",
            "ahci",
            "libata",
            "ata_piix",
            "ata_generic",
        ]
        .into_iter()
        .map(str::to_string),
    );
    modules.sort();
    modules.dedup();
    modules
}

/// Generate initramfs (dracut replacement in Rust)
pub fn generate_initramfs(ctx: &mut crate::rootfs::BuildContext) -> Result<()> {
    crate::rootfs::update_progress(ctx, "Generating initramfs");

    let rootfs = &ctx.rootfs_dir;
    let profile = &ctx.profile;
    let kernel_version = ctx.kernel_version.as_deref().ok_or_else(|| {
        MkisoError::InitramfsGeneration(
            "kernel version is required before initramfs generation".into(),
        )
    })?;

    // Start from a clean initramfs on rebuilds.
    let initramfs_dir = ctx.temp_dir.join("initramfs");
    if initramfs_dir.exists() {
        fs::remove_dir_all(&initramfs_dir)?;
    }
    for dir in &[
        "bin", "sbin", "etc", "lib", "proc", "sys", "dev", "run", "mnt", "root", "tmp",
    ] {
        fs::create_dir_all(initramfs_dir.join(dir))?;
    }
    // The ELF interpreter is /lib64/ld-linux-x86-64.so.2 on x86_64 glibc, and
    // the staged rootfs glibc searches /usr/lib64 by default (no ld.so.cache in
    // the initramfs). Create both; copy_shared_libraries fills them.
    fs::create_dir_all(initramfs_dir.join("lib64"))?;
    fs::create_dir_all(initramfs_dir.join("usr/lib64"))?;

    // Copy the exact module set that the init script loads, plus dependencies.
    let required_modules = required_initramfs_modules(profile);
    copy_kernel_modules(rootfs, &initramfs_dir, kernel_version, &required_modules)?;

    // Copy firmware only if not a minimal test profile (to save space)
    if profile.name != "test-minimal" {
        copy_firmware(rootfs, &initramfs_dir)?;
    }

    // Copy essential binaries
    copy_essential_binaries(rootfs, &initramfs_dir)?;

    // Create init script
    create_init_script(&initramfs_dir, profile, kernel_version)?;

    // Create CPIO archive
    let initramfs_path = ctx
        .iso_dir
        .join("boot")
        .join(format!("initramfs-{}.img", kernel_version));
    create_cpio_archive(&initramfs_dir, &initramfs_path, profile.initramfs_hostonly)?;

    // Compress with zstd
    compress_initramfs(&initramfs_path)?;

    info!("Generated initramfs: {}", initramfs_path.display());
    Ok(())
}

/// Copy kernel modules to initramfs
fn copy_kernel_modules(
    rootfs: &Path,
    initramfs_dir: &Path,
    kernel_version: &str,
    modules: &[String],
) -> Result<()> {
    let src = rootfs.join("lib/modules").join(kernel_version);
    let dst = initramfs_dir.join("lib/modules").join(kernel_version);

    if !src.is_dir() {
        if modules.is_empty() {
            return Ok(());
        }
        return Err(MkisoError::InitramfsGeneration(format!(
            "kernel module directory not found: {}",
            src.display()
        )));
    }

    fs::create_dir_all(&dst)?;

    // Copy module metadata
    for file in [
        "modules.dep",
        "modules.dep.bin",
        "modules.alias",
        "modules.alias.bin",
        "modules.symbols",
        "modules.symbols.bin",
        "modules.builtin",
        "modules.builtin.bin",
        "modules.order",
        "modules.devname",
        "modules.softdep",
    ] {
        let src_file = src.join(file);
        let dst_file = dst.join(file);
        if src_file.exists() {
            fs::copy(&src_file, &dst_file)?;
        }
    }

    let kernel_dir = src.join("kernel");
    if !kernel_dir.is_dir() {
        if modules.is_empty() {
            return Ok(());
        }
        return Err(MkisoError::InitramfsGeneration(format!(
            "kernel module directory not found: {}",
            kernel_dir.display()
        )));
    }

    // An empty list preserves the historical "copy everything" behavior.
    if modules.is_empty() {
        copy_dir_recursive(&kernel_dir, &dst.join("kernel"))?;
        return Ok(());
    }

    let builtin: Vec<String> = fs::read_to_string(src.join("modules.builtin"))
        .unwrap_or_default()
        .lines()
        .map(module_name_from_path)
        .collect();
    let mut paths: std::collections::HashMap<String, Vec<PathBuf>> =
        std::collections::HashMap::new();
    let mut dependencies: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    let dep_text = fs::read_to_string(src.join("modules.dep")).unwrap_or_default();
    for line in dep_text.lines() {
        let Some((path, deps)) = line.split_once(':') else {
            continue;
        };
        let name = module_name_from_path(path);
        paths.entry(name.clone()).or_default().push(src.join(path));
        dependencies.entry(name).or_default().extend(
            deps.split_whitespace()
                .map(module_name_from_path)
                .collect::<Vec<_>>(),
        );
    }

    // Tiny fixtures may not have modules.dep; discover their modules directly.
    if paths.is_empty() {
        for entry in walkdir::WalkDir::new(&kernel_dir)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            let file_name = entry.file_name().to_string_lossy();
            if !file_name.contains(".ko") {
                continue;
            }
            let name = module_name_from_path(&file_name);
            paths
                .entry(name)
                .or_default()
                .push(entry.path().to_path_buf());
        }
    }

    // Copy the requested modules and their complete dependency closure.
    let mut pending: Vec<String> = modules.iter().map(|name| name.replace('-', "_")).collect();
    let mut processed: Vec<String> = Vec::new();
    let mut cursor = 0;
    while cursor < pending.len() {
        let requested = pending[cursor].clone();
        cursor += 1;
        if processed.contains(&requested) {
            continue;
        }
        processed.push(requested.clone());
        if builtin.contains(&requested) {
            continue;
        }

        let Some(sources) = paths.get(&requested) else {
            return Err(MkisoError::InitramfsGeneration(format!(
                "requested kernel module not found: {requested}"
            )));
        };
        for source in sources {
            let relative = source.strip_prefix(&src).map_err(|_| {
                MkisoError::InitramfsGeneration(format!(
                    "kernel module is outside module directory: {}",
                    source.display()
                ))
            })?;
            let target = dst.join(relative);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(source, &target)
                .with_context(|| format!("failed to copy kernel module {}", source.display()))?;
        }
        if let Some(deps) = dependencies.get(&requested) {
            for dep in deps {
                if !processed.contains(dep) && !pending.contains(dep) {
                    pending.push(dep.clone());
                }
            }
        }
    }

    Ok(())
}

fn module_name_from_path(path: &str) -> String {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    let stem = file_name.split(".ko").next().unwrap_or(file_name);
    stem.replace('-', "_")
}

/// Copy firmware to initramfs
fn copy_firmware(rootfs: &Path, initramfs_dir: &Path) -> Result<()> {
    let src = rootfs.join("lib/firmware");
    let dst = initramfs_dir.join("lib/firmware");

    if src.exists() {
        copy_dir_recursive(&src, &dst)?;
    }

    Ok(())
}

/// Copy essential binaries to initramfs. Minimal rootfs images commonly ship
/// BusyBox without applet links, so links are created explicitly here.
fn copy_essential_binaries(rootfs: &Path, initramfs_dir: &Path) -> Result<()> {
    let busybox = rootfs.join("bin/busybox");
    if !busybox.is_file() {
        return Err(MkisoError::InitramfsGeneration(format!(
            "missing essential binary: {}",
            busybox.display()
        )));
    }
    let busybox_dst = initramfs_dir.join("bin/busybox");
    fs::create_dir_all(busybox_dst.parent().unwrap())?;
    fs::copy(&busybox, &busybox_dst)?;
    copy_shared_libraries(rootfs, initramfs_dir, &busybox)?;

    // Create busybox applet symlinks for all applets it provides
    let bb_output = Command::new(&busybox)
        .arg("--list-full")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let mut applet_count = 0;
    for applet in bb_output.lines() {
        let applet = applet.trim();
        if applet.is_empty() {
            continue;
        }
        let dest = initramfs_dir.join(applet);
        fs::create_dir_all(dest.parent().unwrap())?;
        if !dest.exists() && fs::symlink_metadata(&dest).is_err() {
            #[cfg(unix)]
            {
                let target = format!("/bin/busybox");
                std::os::unix::fs::symlink(&target, &dest)?;
                applet_count += 1;
            }
        }
    }
    info!("Created {} busybox applet symlinks", applet_count);

    // Also ensure critical tools are in /bin even if not in --list-full output
    for applet in [
        "sh",
        "mount",
        "umount",
        "losetup",
        "blkid",
        "grep",
        "cat",
        "ls",
        "sleep",
        "mkdir",
        "ip",
        "pidof",
        "env",
        "ln",
        "cp",
        "dmesg",
        "switch_root",
    ] {
        let dest = initramfs_dir.join("bin").join(applet);
        if !dest.exists() && fs::symlink_metadata(&dest).is_err() {
            create_busybox_link(&dest)?;
        }
    }

    // Install real kmod (not busybox modprobe) for .ko.zst support.
    // kmod requires libzstd, liblzma, libz — those must be copied too.
    let kmod_src = rootfs.join("usr/bin/kmod");
    if kmod_src.is_file() {
        let kmod_dst = initramfs_dir.join("usr/bin/kmod");
        fs::create_dir_all(kmod_dst.parent().unwrap())?;
        fs::copy(&kmod_src, &kmod_dst)?;
        copy_shared_libraries(rootfs, initramfs_dir, &kmod_src)?;

        // Create kmod tool symlinks
        for tool in ["modprobe", "insmod", "lsmod", "rmmod", "depmod", "modinfo"] {
            for dir in ["usr/bin", "sbin"] {
                let link = initramfs_dir.join(dir).join(tool);
                fs::create_dir_all(link.parent().unwrap())?;
                let _ = fs::remove_file(&link);
                #[cfg(unix)]
                std::os::unix::fs::symlink("/usr/bin/kmod", &link)?;
            }
        }
        info!("Installed real kmod with modprobe/insmod/lsmod/rmmod/depmod/modinfo symlinks");
    } else {
        warn!("kmod not found in rootfs; .ko.zst modules may fail to load");
    }

    Ok(())
}

fn create_busybox_link(link: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        if fs::symlink_metadata(link).is_ok() {
            fs::remove_file(link)?;
        }
        std::os::unix::fs::symlink("busybox", link)?;
    }
    #[cfg(not(unix))]
    {
        let _ = link;
    }
    Ok(())
}

/// Resolve `ldd` dependencies by library name inside the staged rootfs. Host
/// paths from `ldd` are deliberately ignored: a multiarch host path need not
/// exist in the target rootfs and must never be copied into the initramfs.
fn copy_shared_libraries(rootfs: &Path, initramfs_dir: &Path, binary: &Path) -> Result<()> {
    let Ok(output) = Command::new("ldd").arg(binary).output() else {
        warn!(
            "ldd not available; skipping shared-library resolution for {}",
            binary.display()
        );
        return Ok(());
    };
    if !output.status.success() {
        warn!(
            "ldd failed for {}; skipping shared-library resolution",
            binary.display()
        );
        return Ok(());
    }

    let mut missing_libs = Vec::new();
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with("linux-vdso")
            || line.starts_with("statically linked")
        {
            continue;
        }
        let name = if let Some((needed, resolved)) = line.split_once(" => ") {
            if resolved.contains("not found") {
                missing_libs.push(needed.trim().to_string());
                continue;
            }
            needed.trim().to_string()
        } else if let Some(path) = parse_ldd_line(line) {
            Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            continue;
        };
        if name.is_empty() {
            continue;
        }

        let Some(source) = find_library_in_rootfs(rootfs, &name) else {
            missing_libs.push(name);
            continue;
        };
        // The staged rootfs ships a Fedora/RHEL-style glibc whose compiled-in
        // default search path is /usr/lib64 (plus glibc-hwcaps subdirs), NOT
        // /lib64 or /lib. With no /etc/ld.so.cache inside the initramfs, the
        // loader only consults that default path, so shared libraries MUST be
        // placed in /usr/lib64 or /bin/sh aborts before /init runs
        // ("libm.so.6: cannot open shared object file" -> kernel panic).
        // Also copy to /lib64 so the hardcoded ELF interpreter
        // /lib64/ld-linux-x86-64.so.2 and any /lib64 lookups resolve.
        for dir in ["usr/lib64", "lib64"] {
            let destination = initramfs_dir.join(dir).join(&name);
            fs::create_dir_all(destination.parent().unwrap())?;
            fs::copy(&source, &destination).with_context(|| {
                format!(
                    "failed to copy shared library to {dir}/ {}",
                    source.display()
                )
            })?;
        }
    }

    if !missing_libs.is_empty() {
        missing_libs.sort();
        missing_libs.dedup();
        return Err(MkisoError::InitramfsGeneration(format!(
            "shared library(s) required by {} not found in rootfs: {}",
            binary.display(),
            missing_libs.join(", ")
        )));
    }
    Ok(())
}

fn find_library_in_rootfs(rootfs: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains('/') || name.contains('\\') {
        return None;
    }
    for directory in [
        "usr/lib",
        "lib",
        "usr/lib64",
        "lib64",
        "usr/lib/x86_64-linux-gnu",
        "lib/x86_64-linux-gnu",
    ] {
        let candidate = rootfs.join(directory).join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Parse a single `ldd` output line into an absolute library path.
/// Returns `None` for vdso lines, static markers, and "not found" entries.
fn parse_ldd_line(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.is_empty()
        || line.contains("not found")
        || line.starts_with("linux-vdso")
        || line.starts_with("statically linked")
    {
        return None;
    }

    if let Some((_, after)) = line.split_once(" => ") {
        let path = after.split_whitespace().next()?;
        return if path == "not found" {
            None
        } else {
            Some(path)
        };
    }

    let path = line.split_whitespace().next()?;
    // `ldd` reports POSIX paths even when the build is driven from Windows.
    if path.starts_with('/') {
        Some(path)
    } else {
        None
    }
}

/// Create init script for initramfs
fn create_init_script(
    initramfs_dir: &Path,
    profile: &Profile,
    _kernel_version: &str,
) -> Result<()> {
    let init_script = r#"#!/bin/sh
# RUSTOS live ISO: locate SquashFS and switch to a writable overlay root.
PATH=/sbin:/bin:/usr/sbin:/usr/bin
export PATH
export PS1='RUSTOS-INITRAMFS # '

mount -t proc none /proc
mount -t sysfs none /sys
mount -t devtmpfs none /dev
mount -t tmpfs -o mode=0755 tmpfs /run
mkdir -p /mnt /run/iso

for mod in $(cat /etc/modules-load.d/*.conf 2>/dev/null); do
    modprobe "$mod" 2>/dev/null || echo "initramfs: module unavailable: $mod"
done
sleep 2

ISO_DEV=""
for dev in /dev/sr* /dev/cdrom /dev/dvd; do
    if [ -b "$dev" ]; then
        ISO_DEV="$dev"
        echo "Found ISO device: $dev"
        break
    fi
done
if [ -z "$ISO_DEV" ]; then
    for dev in /dev/sd* /dev/vd* /dev/nvme* /dev/mmcblk*; do
        if [ -b "$dev" ] && blkid "$dev" 2>/dev/null | grep -q 'LABEL="RUSTOS_ROOT"'; then
            ISO_DEV="$dev"
            break
        fi
    done
fi
if [ -z "$ISO_DEV" ]; then
    echo "Boot device not found; available devices:"
    ls -la /dev
    exec sh
fi

echo "Mounting ISO device: $ISO_DEV"
if ! mount -t iso9660 -o ro "$ISO_DEV" /run/iso; then
    echo "Could not mount $ISO_DEV as ISO9660"
    exec sh
fi

SQUASHFS_FILE=""
for file in /run/iso/void.squashfs /run/iso/live/void.squashfs /run/iso/*.squashfs; do
    if [ -f "$file" ]; then
        SQUASHFS_FILE="$file"
        echo "Found squashfs: $file"
        break
    fi
done
if [ -z "$SQUASHFS_FILE" ]; then
    echo "Squashfs not found on $ISO_DEV"
    exec sh
fi

# Mount squashfs read-only, then overlay with writable tmpfs upper layer
# so /mnt/proc /sys /dev /run can be created in place on a read-only ISO.
mkdir -p /run/sq /run/upper /run/work /mnt
losetup /dev/loop0 "$SQUASHFS_FILE"
mount -o ro /dev/loop0 /run/sq
mount -t overlay -o lowerdir=/run/sq,upperdir=/run/upper,workdir=/run/work overlay /mnt
echo "Overlay root ready on /mnt"

# Switch root: move kernel filesystems and /run into the live root.
mkdir -p /mnt/proc /mnt/sys /mnt/dev /mnt/run
mount --move /proc /mnt/proc
mount --move /sys /mnt/sys
mount --move /dev /mnt/dev
mount --move /run /mnt/run
exec switch_root /mnt /sbin/init
"#;

    let init_path = initramfs_dir.join("init");
    fs::write(&init_path, init_script)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&init_path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&init_path, perms)?;
    }

    let modload_dir = initramfs_dir.join("etc/modules-load.d");
    fs::create_dir_all(&modload_dir)?;
    let mut modlist = required_initramfs_modules(profile).join("\n");
    modlist.push('\n');
    fs::write(modload_dir.join("rustos.conf"), modlist)?;
    Ok(())
}

/// Create CPIO archive using system cpio command
fn create_cpio_archive(source_dir: &Path, output_path: &Path, _hostonly: bool) -> Result<()> {
    // Use find + cpio for better compatibility
    let mut cmd = Command::new("sh");
    cmd.arg("-c");
    cmd.arg(format!(
        "cd {} && find . -print0 | cpio --null -o --format=newc > {}",
        source_dir.display(),
        output_path.display()
    ));

    let output = cmd.output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::InitramfsGeneration(format!(
            "cpio failed: {}",
            stderr
        )));
    }

    Ok(())
}

/// Compress initramfs with zstd
fn compress_initramfs(path: &Path) -> Result<()> {
    let mut cmd = Command::new("zstd");
    cmd.arg("-f")
        .arg("--rm")
        .arg("-19")
        .arg("--threads=0")
        .arg(path);

    let output = cmd.output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::Compression(format!("zstd failed: {}", stderr)));
    }

    // Rename .zst back to original name
    let zst_path = path.with_extension("img.zst");
    if zst_path.exists() {
        fs::rename(&zst_path, path)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grub_config_enables_serial_and_gfxterm() {
        let config = grub_config("6.12.11-test", "quiet", 5);
        assert!(config.contains("serial --unit=0 --speed=115200"));
        assert!(config.contains("terminal_input serial console"));
        assert!(config.contains("terminal_output serial gfxterm"));
        assert!(config.contains("linux /boot/vmlinuz-6.12.11-test quiet"));
        assert!(config.contains("initrd /boot/initramfs-6.12.11-test.img"));
    }

    #[test]
    fn bios_early_cfg_switches_to_serial_only() {
        let cfg = bios_early_serial_cfg();
        assert!(cfg.contains("serial --unit=0 --speed=115200"));
        assert!(cfg.contains("terminal_input serial"));
        assert!(cfg.contains("terminal_output serial"));
        // Must not enable gfxterm: no font is available yet in core.img.
        assert!(!cfg.contains("gfxterm"));
        assert!(!cfg.contains("console"));
    }

    #[test]
    fn ldd_parser_extracts_rootfs_library_paths() {
        assert_eq!(
            parse_ldd_line("\tlibc.so.6 => /lib/x86_64-linux-gnu/libc.so.6 (0x1)"),
            Some("/lib/x86_64-linux-gnu/libc.so.6")
        );
        assert_eq!(
            parse_ldd_line("/lib64/ld-linux-x86-64.so.2 (0x1)"),
            Some("/lib64/ld-linux-x86-64.so.2")
        );
        assert_eq!(parse_ldd_line("libmissing.so => not found"), None);
        assert_eq!(parse_ldd_line("linux-vdso.so.1 (0x1)"), None);
        assert_eq!(parse_ldd_line("statically linked"), None);
    }

    #[test]
    fn module_filter_copies_only_requested_files() {
        let temp = tempfile::TempDir::new().unwrap();
        let rootfs = temp.path().join("rootfs");
        let initramfs = temp.path().join("initramfs");
        let drivers = rootfs.join("lib/modules/6.12.11-test/kernel/drivers/demo");
        fs::create_dir_all(&drivers).unwrap();
        fs::write(drivers.join("requested.ko.zst"), b"requested").unwrap();
        fs::write(drivers.join("other.ko"), b"other").unwrap();

        copy_kernel_modules(
            &rootfs,
            &initramfs,
            "6.12.11-test",
            &["requested".to_string()],
        )
        .unwrap();

        let copied = initramfs.join("lib/modules/6.12.11-test/kernel/drivers/demo");
        assert!(copied.join("requested.ko.zst").is_file());
        assert!(!copied.join("other.ko").exists());

        let error = copy_kernel_modules(
            &rootfs,
            &initramfs,
            "6.12.11-test",
            &["missing".to_string()],
        )
        .unwrap_err();
        assert!(error
            .to_string()
            .contains("requested kernel module not found: missing"));
    }
}
