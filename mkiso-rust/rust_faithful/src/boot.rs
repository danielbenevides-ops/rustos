//! Bootloader configuration for rustos-mkiso
//! GRUB2 for BIOS and UEFI with theme support

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use log::{info, warn};
use crate::config::{Config, Profile};
use crate::error::{MkisoError, Result};
use crate::util::*;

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
    let profile = &ctx.profile;
    let bootloader = &profile.bootloader;
    let kernel_version = ctx.kernel_version.as_deref().unwrap_or("unknown");
    
    let kernel_params = profile.kernel_params.join(" ");
    
    let grub_cfg = format!(r#"
set timeout={}
set default=0

insmod all_video
insmod png
insmod gfxterm
set gfxmode=auto
terminal_output gfxterm
terminal_input console

menuentry "RUSTOS Live" {{
    linux /boot/kernel {} console=ttyS0,115200 console=tty0
    initrd /boot/initramfs-{}.img
}}

menuentry "RUSTOS Live (text mode)" {{
    linux /boot/kernel {} text console=ttyS0,115200 console=tty0
    initrd /boot/initramfs-{}.img
}}

menuentry "RUSTOS Live (debug)" {{
    linux /boot/kernel {} debug console=ttyS0,115200 console=tty0
    initrd /boot/initramfs-{}.img
}}
"#, 
        bootloader.grub_timeout,
        kernel_params,
        kernel_version,
        kernel_params,
        kernel_version,
        kernel_params,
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
terminal_output gfxterm
terminal_input console

menuentry "RUSTOS Live" {{
    loopback loop /void.squashfs
    set root=(loop)
    linux /boot/kernel {} console=ttyS0,115200 console=tty0
    initrd /boot/initramfs-{}.img
}}
"#, 
        bootloader.grub_timeout,
        kernel_params,
        kernel_version,
    );
    
    fs::write(grub_dir.join("loopback.cfg"), loopback_cfg)?;
    
    Ok(())
}

/// Build GRUB BIOS image
fn build_grub_bios(ctx: &crate::rootfs::BuildContext, grub_dir: &Path) -> Result<()> {
    let iso_dir = &ctx.iso_dir;
    let boot_dir = iso_dir.join("boot");
    
    // Create BIOS boot directory
    let bios_dir = boot_dir.join("grub/i386-pc");
    fs::create_dir_all(&bios_dir)?;
    
    // Generate core.img
    let mut cmd = Command::new("grub-mkimage");
    cmd.arg("-O").arg("i386-pc");
    cmd.arg("-o").arg(bios_dir.join("core.img"));
    cmd.arg("-p").arg("/boot/grub");
    cmd.args(&[
        "biosdisk", "part_msdos", "part_gpt", "fat", "ext2", "iso9660",
        "normal", "configfile", "linux", "chain", "search", "loopback",
        "all_video", "png", "gfxterm"
    ]);
    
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
    
    // Copy boot_hybrid.img for hybrid ISO
    let boot_hybrid = PathBuf::from("/usr/lib/grub/i386-pc/boot_hybrid.img");
    if boot_hybrid.exists() {
        fs::copy(&boot_hybrid, bios_dir.join("boot_hybrid.img"))?;
    }
    
    Ok(())
}

/// Build GRUB UEFI image
fn build_grub_efi(ctx: &crate::rootfs::BuildContext, grub_dir: &Path, efi_dir: &Path) -> Result<()> {
    // Generate GRUB UEFI executable
    let mut cmd = Command::new("grub-mkimage");
    cmd.arg("-O").arg("x86_64-efi");
    cmd.arg("-o").arg(efi_dir.join("BOOTX64.EFI"));
    cmd.arg("-p").arg("/boot/grub");
    cmd.args(&[
        "part_gpt", "part_msdos", "fat", "ext2", "iso9660",
        "normal", "configfile", "linux", "chain", "search", "loopback",
        "efi_gop", "all_video", "gfxterm", "png"
    ]);
    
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

/// Copy GRUB theme
fn copy_grub_theme(ctx: &crate::rootfs::BuildContext, theme_path: &str, grub_dir: &Path) -> Result<()> {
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
        1
    );
    
    fs::write(&grub_cfg_path, content)?;
    
    Ok(())
}

/// Generate initramfs (dracut replacement in Rust)
pub fn generate_initramfs(ctx: &mut crate::rootfs::BuildContext) -> Result<()> {
    crate::rootfs::update_progress(ctx, "Generating initramfs");
    
    let rootfs = &ctx.rootfs_dir;
    let profile = &ctx.profile;
    let kernel_version = ctx.kernel_version.as_deref().unwrap_or("unknown");
    
    // Create initramfs directory structure
    let initramfs_dir = ctx.temp_dir.join("initramfs");
    fs::create_dir_all(&initramfs_dir)?;
    
    // Create basic directory structure
    for dir in &["bin", "sbin", "etc", "lib", "lib64", "proc", "sys", "dev", "run", "mnt", "root", "tmp"] {
        fs::create_dir_all(initramfs_dir.join(dir))?;
    }
    
    // Copy kernel modules
    copy_kernel_modules(rootfs, &initramfs_dir, kernel_version, &profile.initramfs_modules)?;
    
    // Copy firmware
    copy_firmware(rootfs, &initramfs_dir)?;
    
    // Copy essential binaries
    copy_essential_binaries(rootfs, &initramfs_dir)?;
    
    // Create init script
    create_init_script(&initramfs_dir, profile, kernel_version)?;
    
    // Create CPIO archive
    let initramfs_path = ctx.iso_dir.join("boot").join(format!("initramfs-{}.img", kernel_version));
    create_cpio_archive(&initramfs_dir, &initramfs_path, profile.initramfs_hostonly)?;
    
    // Compress with zstd
    compress_initramfs(&initramfs_path)?;
    
    info!("Generated initramfs: {}", initramfs_path.display());
    Ok(())
}

/// Copy kernel modules to initramfs
fn copy_kernel_modules(rootfs: &Path, initramfs_dir: &Path, kernel_version: &str, modules: &[String]) -> Result<()> {
    let src = rootfs.join("lib/modules").join(kernel_version);
    let dst = initramfs_dir.join("lib/modules").join(kernel_version);
    
    if !src.exists() {
        return Ok(());
    }
    
    fs::create_dir_all(&dst)?;
    
    // Copy modules.dep and related files
    for file in ["modules.dep", "modules.alias", "modules.symbols", "modules.builtin", "modules.order"] {
        let src_file = src.join(file);
        let dst_file = dst.join(file);
        if src_file.exists() {
            fs::copy(&src_file, &dst_file)?;
        }
    }
    
    // Copy kernel directory structure
    let kernel_dir = src.join("kernel");
    if kernel_dir.exists() {
        copy_dir_recursive(&kernel_dir, &dst.join("kernel"))?;
    }
    
    // If specific modules requested, filter
    if !modules.is_empty() {
        // TODO: Filter modules based on list
    }
    
    Ok(())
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

/// Copy essential binaries to initramfs
fn copy_essential_binaries(rootfs: &Path, initramfs_dir: &Path) -> Result<()> {
    let essential = [
        "bin/busybox",
        "sbin/blkid",
        "sbin/mount",
        "sbin/fsck",
        "sbin/fsck.ext4",
        "sbin/switch_root",
        "bin/sh",
        "bin/mount",
        "bin/umount",
    ];
    
    for bin in &essential {
        let src = rootfs.join(bin);
        if src.exists() {
            let dst = initramfs_dir.join(bin);
            fs::create_dir_all(dst.parent().unwrap())?;
            fs::copy(&src, &dst)?;
        }
    }
    
    Ok(())
}

/// Create init script for initramfs
fn create_init_script(initramfs_dir: &Path, profile: &Profile, kernel_version: &str) -> Result<()> {
    let init_script = r#"#!/bin/sh
# RUSTOS initramfs init script for live ISO

mount -t proc none /proc
mount -t sysfs none /sys
mount -t devtmpfs none /dev

# Load kernel modules
for mod in $(cat /etc/modules-load.d/*.conf 2>/dev/null); do
    modprobe $mod 2>/dev/null
done

# Wait a bit for devices to settle
sleep 2

# Find the ISO device (CD-ROM)
ISO_DEV=""
for dev in /dev/sr* /dev/cdrom /dev/dvd; do
    if [ -b "$dev" ]; then
        echo "Found ISO device: $dev"
        ISO_DEV="$dev"
        break
    fi
done

if [ -z "$ISO_DEV" ]; then
    # Try to find by label
    for dev in /dev/sd* /dev/nvme* /dev/vd* /dev/mmcblk*; do
        if blkid "$dev" 2>/dev/null | grep -q 'LABEL="RUSTOS_ROOT"'; then
            echo "Found RUSTOS_ROOT device: $dev"
            ISO_DEV="$dev"
            break
        fi
    done
fi

if [ -z "$ISO_DEV" ]; then
    echo "Boot device not found! Available block devices:"
    ls -la /dev/sd* /dev/sr* /dev/vd* /dev/nvme* 2>/dev/null || true
    blkid 2>/dev/null || true
    exec sh
fi

# Mount the ISO filesystem
mkdir -p /run/iso
echo "Mounting ISO device: $ISO_DEV"
mount -o ro "$ISO_DEV" /run/iso

# Find the squashfs file
SQUASHFS_FILE=""
for f in /run/iso/void.squashfs /run/iso/live/void.squashfs /run/iso/*.squashfs; do
    if [ -f "$f" ]; then
        echo "Found squashfs: $f"
        SQUASHFS_FILE="$f"
        break
    fi
done

if [ -z "$SQUASHFS_FILE" ]; then
    echo "Squashfs not found! Contents of /run/iso:"
    ls -la /run/iso/
    exec sh
fi

# Set up loopback device for squashfs
losetup /dev/loop0 "$SQUASHFS_FILE"
mount -o ro /dev/loop0 /mnt

# Switch root
exec switch_root /mnt /sbin/init
"#;
    
    let init_path = initramfs_dir.join("init");
    fs::write(&init_path, init_script)?;
    
    // Make executable
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&init_path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&init_path, perms)?;
    }
    
    // Create modules-load.d directory
    let modload_dir = initramfs_dir.join("etc/modules-load.d");
    fs::create_dir_all(&modload_dir)?;
    
    // Write module list - include virtio drivers for QEMU/virtualization support
    let mut all_modules = profile.initramfs_modules.clone();
    // Add essential modules for booting in QEMU and on real hardware
    all_modules.extend([
        "virtio_blk".to_string(),
        "virtio_pci".to_string(),
        "virtio_net".to_string(),
        "virtio_ring".to_string(),
        "virtio".to_string(),
        "virtio_mmio".to_string(),
        "virtio_input".to_string(),
        "virtio_balloon".to_string(),
        "virtio_mem".to_string(),
        "virtio_dma_buf".to_string(),
        "virtio_pci_legacy_dev".to_string(),
        "virtio_pci_modern_dev".to_string(),
        "scsi_mod".to_string(),
        "sd_mod".to_string(),
        "sr_mod".to_string(),
        "cdrom".to_string(),
        "loop".to_string(),
        "squashfs".to_string(),
        "isofs".to_string(),
        "ext4".to_string(),
        "fat".to_string(),
        "vfat".to_string(),
        "nls_cp437".to_string(),
        "nls_iso8859_1".to_string(),
        "nls_utf8".to_string(),
    ]);
    all_modules.sort();
    all_modules.dedup();
    
    let modlist = all_modules.join("\n");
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
        return Err(MkisoError::InitramfsGeneration(format!("cpio failed: {}", stderr)));
    }
    
    Ok(())
}

/// Compress initramfs with zstd
fn compress_initramfs(path: &Path) -> Result<()> {
    let mut cmd = Command::new("zstd");
    cmd.arg("-f").arg("--rm").arg("-19").arg("--threads=0").arg(path);
    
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