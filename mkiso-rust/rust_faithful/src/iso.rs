//! ISO creation for rustos-mkiso
//! SquashFS + xorriso for hybrid ISO9660+UDF

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use chrono::Utc;
use indicatif::{ProgressBar, ProgressStyle};
use log::{info, warn};

use crate::config::{Config, Profile};
use crate::error::{MkisoError, Result};
use crate::util::*;

/// Create SquashFS filesystem
pub fn create_squashfs(ctx: &mut crate::rootfs::BuildContext) -> Result<()> {
    crate::rootfs::update_progress(ctx, "Creating squashfs filesystem");

    let fs_config = &ctx.profile.filesystem;
    let rootfs = &ctx.rootfs_dir;
    let squashfs_path = ctx.iso_dir.join("void.squashfs");

    let mut cmd = Command::new("mksquashfs");
    cmd.arg(rootfs);
    cmd.arg(&squashfs_path);
    cmd.arg("-comp").arg(&fs_config.squashfs_compression);
    cmd.arg("-b").arg(fs_config.squashfs_block_size.to_string());
    cmd.arg("-noappend");
    cmd.arg("-no-xattrs");
    // jobs == 0 means auto-detect. mksquashfs rejects an explicit
    // "-processors 0"; omitting the flag lets it use all available CPUs.
    if ctx.config.global.jobs > 0 {
        cmd.arg("-processors")
            .arg(ctx.config.global.jobs.to_string());
    }

    // Exclude boot directory (already copied)
    cmd.arg("-e").arg("boot");

    // Exclude other directories that don't need to be in squashfs
    cmd.arg("-e").arg("proc");
    cmd.arg("-e").arg("sys");
    cmd.arg("-e").arg("dev");
    cmd.arg("-e").arg("run");
    cmd.arg("-e").arg("tmp");
    cmd.arg("-e").arg("mnt");
    cmd.arg("-e").arg("media");
    cmd.arg("-e").arg("var/cache");
    cmd.arg("-e").arg("var/tmp");

    // Set SOURCE_DATE_EPOCH for reproducible builds
    if let Some(epoch) = ctx.config.global.source_date_epoch {
        cmd.env("SOURCE_DATE_EPOCH", epoch.to_string());
    }

    info!("Running mksquashfs...");
    let output = cmd.output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::SquashfsCreation(format!(
            "mksquashfs failed: {}",
            stderr
        )));
    }

    info!(
        "Created squashfs: {} ({})",
        squashfs_path.display(),
        format_bytes(fs::metadata(&squashfs_path)?.len())
    );
    Ok(())
}

/// Create ISO9660 + UDF hybrid image
pub fn create_iso(ctx: &mut crate::rootfs::BuildContext) -> Result<PathBuf> {
    crate::rootfs::update_progress(ctx, "Creating ISO image");

    let profile = &ctx.profile;
    let iso_dir = &ctx.iso_dir;
    let output_dir = &ctx.output_dir;
    let bootloader = &profile.bootloader;

    let iso_name = ctx.config.global.iso_name.clone().unwrap_or_else(|| {
        format!(
            "rustos-live-{}-{}.iso",
            ctx.config.global.arch,
            Utc::now().format("%Y%m%d")
        )
    });
    if iso_name.is_empty()
        || Path::new(&iso_name)
            .file_name()
            .and_then(|name| name.to_str())
            != Some(iso_name.as_str())
    {
        return Err(MkisoError::IsoCreation(format!(
            "ISO name must be a plain file name: {iso_name}"
        )));
    }

    let iso_path = output_dir.join(&iso_name);

    // Build xorriso command
    let mut cmd = Command::new("xorriso");
    cmd.arg("-as").arg("mkisofs");
    cmd.arg("-iso-level").arg("3");
    cmd.arg("-full-iso9660-filenames");
    cmd.arg("-volid").arg(&profile.iso_label);
    cmd.arg("-publisher").arg(&profile.iso_publisher);
    cmd.arg("-preparer").arg("rustos-mkiso");
    cmd.arg("-appid").arg(&profile.iso_application);
    cmd.arg("-output").arg(&iso_path);

    // Hybrid boot - BIOS
    if bootloader.grub_bios {
        cmd.arg("-eltorito-boot")
            .arg("boot/grub/i386-pc/eltorito.img");
        cmd.arg("-eltorito-catalog").arg("boot.catalog");
        cmd.arg("-no-emul-boot");
        cmd.arg("-boot-load-size").arg("4");
        cmd.arg("-boot-info-table");
        cmd.arg("--grub2-boot-info");
        cmd.arg("--grub2-mbr")
            .arg("/usr/lib/grub/i386-pc/boot_hybrid.img");
    }

    // UEFI boot via FAT El Torito image (efiboot.img), not a raw EFI binary.
    if bootloader.grub_efi {
        cmd.arg("-eltorito-alt-boot");
        cmd.arg("-e").arg("EFI/BOOT/efiboot.img");
        cmd.arg("-no-emul-boot");
        cmd.arg("-isohybrid-gpt-basdat");
    }

    // UDF - disabled for xorriso 1.5.6 compatibility
    // cmd.arg("-udf");

    // Reproducible builds
    if let Some(epoch) = ctx.config.global.source_date_epoch {
        cmd.env("SOURCE_DATE_EPOCH", epoch.to_string());
    }

    cmd.arg(iso_dir);

    info!("Running xorriso...");
    let output = cmd.output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::IsoCreation(format!(
            "xorriso failed: {}",
            stderr
        )));
    }

    info!(
        "Created ISO: {} ({})",
        iso_path.display(),
        format_bytes(fs::metadata(&iso_path)?.len())
    );
    Ok(iso_path)
}

/// Sign ISO with GPG
pub fn sign_iso(ctx: &mut crate::rootfs::BuildContext, iso_path: &Path) -> Result<()> {
    crate::rootfs::update_progress(ctx, "Signing ISO");

    let gpg_key = ctx.config.global.gpg_key.as_deref();
    let passphrase = ctx.config.global.gpg_passphrase.as_deref();

    gpg_sign_file(iso_path, gpg_key, passphrase)?;

    info!("ISO signed successfully");
    Ok(())
}

/// Generate checksums
pub fn generate_checksums(ctx: &mut crate::rootfs::BuildContext, iso_path: &Path) -> Result<()> {
    crate::rootfs::update_progress(ctx, "Generating checksums");

    let (sha256, sha512) = calculate_checksums(iso_path)?;

    let iso_name = iso_path.file_name().unwrap().to_string_lossy();
    write_checksums_file(&ctx.output_dir, &iso_name, &sha256, &sha512)?;

    info!("SHA256: {}", sha256);
    info!("SHA512: {}", sha512);

    Ok(())
}

/// Cleanup temporary files
pub fn cleanup_temp(ctx: &mut crate::rootfs::BuildContext) -> Result<()> {
    crate::rootfs::update_progress(ctx, "Cleaning up temporary files");

    if ctx.temp_dir.exists() {
        fs::remove_dir_all(&ctx.temp_dir)?;
    }

    Ok(())
}

/// Verify ISO image
pub fn verify_iso(iso_path: &Path) -> Result<()> {
    info!("Verifying ISO: {}", iso_path.display());

    // Check file exists
    if !iso_path.exists() {
        return Err(MkisoError::Verification("ISO file not found".to_string()));
    }

    // Check it's a valid ISO
    let mut cmd = Command::new("xorriso");
    cmd.arg("-indev").arg(iso_path);
    cmd.arg("-toc");

    let output = cmd.output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::Verification(format!(
            "ISO verification failed: {}",
            stderr
        )));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    info!("ISO TOC:\n{}", stdout);

    // Verify checksums if present
    let sha256_file = iso_path.with_extension("SHA256SUMS");
    if sha256_file.exists() {
        verify_checksums(iso_path, &sha256_file)?;
    }

    info!("ISO verification successful");
    Ok(())
}

/// Verify checksums
fn verify_checksums(iso_path: &Path, checksum_file: &Path) -> Result<()> {
    let content = fs::read_to_string(checksum_file)?;
    let iso_name = iso_path.file_name().unwrap().to_string_lossy();

    for line in content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 && parts[1] == iso_name.as_ref() {
            let expected = parts[0];
            let (actual_sha256, _actual_sha512) = calculate_checksums(iso_path)?;

            if expected == actual_sha256 {
                info!("Checksum verified: {}", expected);
            } else {
                return Err(MkisoError::Verification(format!(
                    "Checksum mismatch: expected {}, got {}",
                    expected, actual_sha256
                )));
            }
            break;
        }
    }

    Ok(())
}

/// Test ISO in QEMU
pub fn test_iso_qemu(iso_path: &Path, uefi: bool) -> Result<()> {
    info!("Testing ISO in QEMU: {}", iso_path.display());

    let mut cmd = Command::new("qemu-system-x86_64");

    if uefi {
        // UEFI boot with OVMF
        cmd.arg("-bios").arg("/usr/share/OVMF/OVMF_CODE.fd");
    }

    cmd.arg("-cdrom").arg(iso_path);
    cmd.arg("-m").arg("2G");
    cmd.arg("-smp").arg("2");
    cmd.arg("-display").arg("gtk");
    cmd.arg("-boot").arg("d");

    // For automated testing, use -nographic and -serial stdio
    // cmd.arg("-nographic").arg("-serial").arg("stdio");

    let status = cmd.status()?;

    if !status.success() {
        return Err(MkisoError::Other("QEMU test failed".to_string()));
    }

    Ok(())
}
