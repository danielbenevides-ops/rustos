#!/bin/bash
# Step 9: mkiso profile for RISC-V64 (OpenSBI + u-boot)
# Creates bootable RISC-V64 ISO images

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

# Configuration
ISO_NAME="rustos-riscv64"
ISO_VERSION="bootstrap"
ISO_LABEL="RUSTOS_RISCV64"
OUTPUT_DIR="${DIST_DIR}/iso/riscv64"
WORK_DIR="${BUILD_DIR}/iso-riscv64"

# Boot components
OPENSBI_VERSION="1.5"
UBOOT_VERSION="2024.01"
KERNEL_DIR="${DIST_DIR}/kernel/riscv64"
BUSYBOX_DIR="${DIST_DIR}/busybox/riscv64-musl"

log "Creating RISC-V64 mkiso profile: ${ISO_NAME}-${ISO_VERSION}"

# Install dependencies
install_deps() {
    log "Installing ISO build dependencies..."
    if command -v apt-get &>/dev/null; then
        apt-get update
        apt-get install -y \
            build-essential git wget curl \
            xorriso isolinux syslinux-common \
            grub-efi-riscv64-bin grub-common \
            u-boot-tools device-tree-compiler \
            qemu-efi-riscv64 qemu-system-riscv64 \
            dosfstools mtools parted gdisk \
            cpio gzip xz-utils zstd
    elif command -v dnf &>/dev/null; then
        dnf install -y \
            gcc make git wget curl \
            xorriso syslinux grub2-efi-riscv64 \
            uboot-tools dtc \
            qemu-efi-riscv64 qemu-system-riscv64 \
            dosfstools mtools parted gdisk \
            cpio gzip xz zstd
    elif command -v pacman &>/dev/null; then
        pacman -Sy --noconfirm \
            base-devel git wget curl \
            xorriso syslinux grub-riscv64-efi \
            uboot-tools dtc \
            qemu-efi-riscv64 qemu-system-riscv64 \
            dosfstools mtools parted gdisk \
            cpio gzip xz zstd
    else
        warn "Unknown package manager, assuming dependencies are installed"
    fi
}

# Download OpenSBI
download_opensbi() {
    local src_dir="${BUILD_DIR}/src"
    mkdir -p "${src_dir}"
    cd "${src_dir}"
    
    local tarball="opensbi-${OPENSBI_VERSION}.tar.gz"
    if [[ ! -f "${tarball}" ]]; then
        log "Downloading OpenSBI ${OPENSBI_VERSION}..."
        download "https://github.com/riscv/opensbi/archive/refs/tags/v${OPENSBI_VERSION}.tar.gz" "${tarball}"
    fi
}

# Extract OpenSBI
extract_opensbi() {
    local src_dir="${BUILD_DIR}/src"
    local work_dir="${BUILD_DIR}/work"
    mkdir -p "${work_dir}"
    
    if [[ ! -d "${work_dir}/opensbi-${OPENSBI_VERSION}" ]]; then
        log "Extracting OpenSBI..."
        extract "${src_dir}/opensbi-${OPENSBI_VERSION}.tar.gz" "${work_dir}"
    fi
}

# Build OpenSBI
build_opensbi() {
    local work_dir="${BUILD_DIR}/work/opensbi-${OPENSBI_VERSION}"
    local build_dir="${BUILD_DIR}/build-opensbi-riscv64"
    local output_dir="${WORK_DIR}/boot"
    
    log "Building OpenSBI for RISC-V64"
    
    # Load cross-env
    if [[ -f "${SCRIPT_DIR}/../cross-env.sh" ]]; then
        source "${SCRIPT_DIR}/../cross-env.sh"
    fi
    
    mkdir -p "${build_dir}" "${output_dir}"
    cd "${work_dir}"
    
    # Clean
    make CROSS_COMPILE="${RISCV64_TARGET}-" O="${build_dir}" clean 2>/dev/null || true
    
    # Build for QEMU virt machine (generic)
    make CROSS_COMPILE="${RISCV64_TARGET}-" O="${build_dir}" \
        PLATFORM=generic \
        FW_PAYLOAD_PATH="${build_dir}/u-boot.bin" \
        -j"${MAKE_JOBS}" \
        2>&1 | tee "${LOG_DIR}/opensbi-riscv64-build.log"
    
    # Copy firmware
    cp "${build_dir}/platform/generic/firmware/fw_payload.bin" "${output_dir}/fw_payload.bin"
    cp "${build_dir}/platform/generic/firmware/fw_payload.elf" "${output_dir}/fw_payload.elf" 2>/dev/null || true
    cp "${build_dir}/platform/generic/firmware/fw_dynamic.bin" "${output_dir}/fw_dynamic.bin" 2>/dev/null || true
    
    success "OpenSBI built for RISC-V64"
}

# Download U-Boot
download_uboot() {
    local src_dir="${BUILD_DIR}/src"
    mkdir -p "${src_dir}"
    cd "${src_dir}"
    
    local tarball="u-boot-${UBOOT_VERSION}.tar.bz2"
    if [[ ! -f "${tarball}" ]]; then
        log "Downloading U-Boot ${UBOOT_VERSION}..."
        download "https://ftp.denx.de/pub/u-boot/u-boot-${UBOOT_VERSION}.tar.bz2" "${tarball}"
    fi
}

# Extract U-Boot
extract_uboot() {
    local src_dir="${BUILD_DIR}/src"
    local work_dir="${BUILD_DIR}/work"
    mkdir -p "${work_dir}"
    
    if [[ ! -d "${work_dir}/u-boot-${UBOOT_VERSION}" ]]; then
        log "Extracting U-Boot..."
        extract "${src_dir}/u-boot-${UBOOT_VERSION}.tar.bz2" "${work_dir}"
    fi
}

# Build U-Boot for RISC-V64
build_uboot() {
    local work_dir="${BUILD_DIR}/work/u-boot-${UBOOT_VERSION}"
    local build_dir="${BUILD_DIR}/build-uboot-riscv64"
    local output_dir="${WORK_DIR}/boot"
    
    log "Building U-Boot for RISC-V64"
    
    # Load cross-env
    if [[ -f "${SCRIPT_DIR}/../cross-env.sh" ]]; then
        source "${SCRIPT_DIR}/../cross-env.sh"
    fi
    
    mkdir -p "${build_dir}" "${output_dir}"
    cd "${work_dir}"
    
    # Clean
    make CROSS_COMPILE="${RISCV64_TARGET}-" O="${build_dir}" distclean 2>/dev/null || true
    
    # Configure for QEMU virt machine
    make CROSS_COMPILE="${RISCV64_TARGET}-" O="${build_dir}" qemu-riscv64_defconfig \
        2>&1 | tee "${LOG_DIR}/uboot-riscv64-config.log"
    
    # Build
    make CROSS_COMPILE="${RISCV64_TARGET}-" O="${build_dir}" -j"${MAKE_JOBS}" \
        2>&1 | tee "${LOG_DIR}/uboot-riscv64-build.log"
    
    # Copy artifacts
    cp "${build_dir}/u-boot.bin" "${output_dir}/"
    cp "${build_dir}/u-boot.dtb" "${output_dir}/" 2>/dev/null || true
    cp "${build_dir}/spl/u-boot-spl.bin" "${output_dir}/" 2>/dev/null || true
    
    success "U-Boot built for RISC-V64"
}

# Build GRUB for RISC-V64 EFI
build_grub_efi() {
    local output_dir="${WORK_DIR}/boot/grub"
    
    log "Building GRUB EFI for RISC-V64"
    
    mkdir -p "${output_dir}"
    
    # GRUB modules to include
    local modules="normal linux minicmd help configfile search search_fs_file search_fs_uuid search_label chain efi_gop efi_uga gzio part_gpt part_msdos fat ext2 ntfs iso9660"
    
    # Create GRUB EFI image
    grub-mkimage \
        -O riscv64-efi \
        -o "${output_dir}/grubriscv64.efi" \
        -p "/boot/grub" \
        ${modules} \
        2>&1 | tee "${LOG_DIR}/grub-riscv64-efi.log"
    
    # Copy GRUB modules
    local grub_mod_dir="/usr/lib/grub/riscv64-efi"
    if [[ -d "${grub_mod_dir}" ]]; then
        cp -r "${grub_mod_dir}" "${output_dir}/"
    fi
    
    success "GRUB EFI built for RISC-V64"
}

# Create GRUB configuration
create_grub_config() {
    local output_dir="${WORK_DIR}/boot/grub"
    
    log "Creating GRUB configuration"
    
    mkdir -p "${output_dir}"
    
    cat > "${output_dir}/grub.cfg" <<'EOF'
# GRUB configuration for rustos RISC-V64

set default=0
set timeout=5
set gfxmode=auto
insmod all_video
insmod gfxterm
terminal_output gfxterm

# Colors
set color_normal=white/black
set color_highlight=black/light-gray

menuentry "rustos RISC-V64 (Linux ${KERNEL_VERSION})" {
    echo "Loading Linux kernel..."
    linux /boot/Image console=ttyS0,115200 root=/dev/vda ro quiet
    echo "Loading initramfs..."
    initrd /boot/initramfs-riscv64-musl.cpio.gz
}

menuentry "rustos RISC-V64 (Rescue Mode)" {
    echo "Loading Linux kernel (rescue)..."
    linux /boot/Image console=ttyS0,115200 root=/dev/vda ro single
    echo "Loading initramfs..."
    initrd /boot/initramfs-riscv64-musl.cpio.gz
}

menuentry "rustos RISC-V64 (Debug)" {
    echo "Loading Linux kernel (debug)..."
    linux /boot/Image console=ttyS0,115200 root=/dev/vda ro debug
    echo "Loading initramfs..."
    initrd /boot/initramfs-riscv64-musl.cpio.gz
}

submenu "Advanced Options" {
    menuentry "rustos RISC-V64 (Kernel ${KERNEL_VERSION} - verbose)" {
        linux /boot/Image console=ttyS0,115200 root=/dev/vda ro loglevel=7
        initrd /boot/initramfs-riscv64-musl.cpio.gz
    }
    
    menuentry "rustos RISC-V64 (Kernel ${KERNEL_VERSION} - no initramfs)" {
        linux /boot/Image console=ttyS0,115200 root=/dev/vda ro init=/bin/sh
    }
}
EOF
    
    # Replace KERNEL_VERSION placeholder
    if [[ -f "${KERNEL_DIR}/config-"* ]]; then
        local kernel_ver=$(basename "${KERNEL_DIR}/config-"* | sed 's/config-//')
        sed -i "s/\${KERNEL_VERSION}/${kernel_ver}/g" "${output_dir}/grub.cfg"
    fi
    
    success "GRUB configuration created"
}

# Create UEFI boot structure
create_uefi_structure() {
    local output_dir="${WORK_DIR}"
    
    log "Creating UEFI boot structure"
    
    # EFI directory structure
    mkdir -p "${output_dir}/EFI/BOOT"
    mkdir -p "${output_dir}/EFI/rustos"
    
    # Copy GRUB EFI as BOOTRISCV64.EFI (standard UEFI fallback)
    cp "${output_dir}/boot/grub/grubriscv64.efi" "${output_dir}/EFI/BOOT/BOOTRISCV64.EFI"
    cp "${output_dir}/boot/grub/grubriscv64.efi" "${output_dir}/EFI/rustos/grubriscv64.efi"
    
    # Create startup.nsh for UEFI shell
    cat > "${output_dir}/startup.nsh" <<'EOF'
@echo off
echo Starting rustos RISC-V64...
fs0:\EFI\BOOT\BOOTRISCV64.EFI
EOF
    
    success "UEFI structure created"
}

# Copy kernel and initramfs
copy_kernel_initramfs() {
    local output_dir="${WORK_DIR}/boot"
    
    log "Copying kernel and initramfs"
    
    mkdir -p "${output_dir}"
    
    # Copy kernel
    if [[ -f "${KERNEL_DIR}/Image" ]]; then
        cp "${KERNEL_DIR}/Image" "${output_dir}/"
        success "Kernel copied"
    else
        warn "Kernel not found at ${KERNEL_DIR}/Image"
    fi
    
    if [[ -f "${KERNEL_DIR}/Image.gz" ]]; then
        cp "${KERNEL_DIR}/Image.gz" "${output_dir}/"
    fi
    
    # Copy DTBs
    if [[ -d "${KERNEL_DIR}/dtb" ]]; then
        mkdir -p "${output_dir}/dtb"
        cp "${KERNEL_DIR}/dtb"/*.dtb "${output_dir}/dtb/"
        success "DTBs copied"
    fi
    
    # Copy initramfs
    local initramfs="${BUSYBOX_DIR}/initramfs-riscv64-musl.cpio.gz"
    if [[ -f "${initramfs}" ]]; then
        cp "${initramfs}" "${output_dir}/initramfs-riscv64-musl.cpio.gz"
        success "Initramfs copied"
    else
        warn "Initramfs not found at ${initramfs}"
    fi
}

# Create ISO image
create_iso() {
    local iso_path="${OUTPUT_DIR}/${ISO_NAME}-${ISO_VERSION}.iso"
    
    log "Creating ISO image: ${iso_path}"
    
    mkdir -p "${OUTPUT_DIR}"
    
    # Create hybrid ISO with xorriso
    xorriso -as mkisofs \
        -iso-level 3 \
        -full-iso9660-filenames \
        -volid "${ISO_LABEL}" \
        -appid "rustos RISC-V64" \
        -publisher "rustos Project" \
        -preparer "rustos Bootstrap" \
        -eltorito-boot boot/grub/grubriscv64.efi \
        -eltorito-catalog boot/grub/boot.cat \
        -no-emul-boot \
        -boot-load-size 4 \
        -boot-info-table \
        --efi-boot boot/grub/grubriscv64.efi \
        --efi-boot-part --efi-boot-image \
        --protective-msdos-label \
        -output "${iso_path}" \
        "${WORK_DIR}" \
        2>&1 | tee "${LOG_DIR}/iso-riscv64-create.log"
    
    # Make ISO hybrid (bootable on USB)
    isohybrid --uefi "${iso_path}" 2>/dev/null || true
    
    success "ISO created: ${iso_path}"
    ls -lh "${iso_path}"
}

# Create disk image for direct boot
create_disk_image() {
    local disk_path="${OUTPUT_DIR}/${ISO_NAME}-${ISO_VERSION}.img"
    local size="2G"
    
    log "Creating disk image: ${disk_path}"
    
    mkdir -p "${OUTPUT_DIR}"
    
    # Create empty disk image
    qemu-img create -f raw "${disk_path}" "${size}"
    
    # Partition: ESP + root
    parted -s "${disk_path}" mklabel gpt
    parted -s "${disk_path}" mkpart ESP fat32 1MiB 513MiB
    parted -s "${disk_path}" set 1 esp on
    parted -s "${disk_path}" mkpart root ext4 513MiB 100%
    
    # Setup loop device
    local loop_dev=$(losetup -f --show -P "${disk_path}")
    
    # Format partitions
    mkfs.fat -F32 "${loop_dev}p1"
    mkfs.ext4 -F "${loop_dev}p2"
    
    # Mount and populate
    local mnt_esp=$(mktemp -d)
    local mnt_root=$(mktemp -d)
    
    mount "${loop_dev}p1" "${mnt_esp}"
    mount "${loop_dev}p2" "${mnt_root}"
    
    # Copy EFI boot files
    mkdir -p "${mnt_esp}/EFI/BOOT"
    mkdir -p "${mnt_esp}/EFI/rustos"
    mkdir -p "${mnt_esp}/boot/grub"
    mkdir -p "${mnt_esp}/boot/dtb"
    
    cp "${WORK_DIR}/EFI/BOOT/BOOTRISCV64.EFI" "${mnt_esp}/EFI/BOOT/"
    cp "${WORK_DIR}/EFI/rustos/grubriscv64.efi" "${mnt_esp}/EFI/rustos/"
    cp "${WORK_DIR}/boot/grub/grub.cfg" "${mnt_esp}/boot/grub/"
    cp "${WORK_DIR}/boot/grub/"*.mod "${mnt_esp}/boot/grub/" 2>/dev/null || true
    cp -r "${WORK_DIR}/boot/grub/riscv64-efi" "${mnt_esp}/boot/grub/" 2>/dev/null || true
    cp "${WORK_DIR}/boot/Image" "${mnt_esp}/boot/" 2>/dev/null || true
    cp "${WORK_DIR}/boot/dtb/"*.dtb "${mnt_esp}/boot/dtb/" 2>/dev/null || true
    cp "${WORK_DIR}/boot/initramfs-riscv64-musl.cpio.gz" "${mnt_esp}/boot/" 2>/dev/null || true
    
    # Copy OpenSBI + U-Boot payload
    cp "${WORK_DIR}/boot/fw_payload.bin" "${mnt_esp}/boot/" 2>/dev/null || true
    cp "${WORK_DIR}/boot/u-boot.bin" "${mnt_esp}/boot/" 2>/dev/null || true
    
    # Copy rootfs (minimal)
    mkdir -p "${mnt_root}/boot"
    cp "${WORK_DIR}/boot/Image" "${mnt_root}/boot/" 2>/dev/null || true
    cp "${WORK_DIR}/boot/initramfs-riscv64-musl.cpio.gz" "${mnt_root}/boot/" 2>/dev/null || true
    
    # Install GRUB to disk
    grub-install \
        --target=riscv64-efi \
        --efi-directory="${mnt_esp}" \
        --boot-directory="${mnt_esp}/boot" \
        --bootloader-id=rustos \
        --no-nvram \
        2>&1 | tee "${LOG_DIR}/iso-riscv64-grub-install.log" || warn "GRUB install to disk failed (expected in build env)"
    
    # Cleanup
    umount "${mnt_esp}"
    umount "${mnt_root}"
    rmdir "${mnt_esp}" "${mnt_root}"
    losetup -d "${loop_dev}"
    
    # Compress
    xz -T0 "${disk_path}"
    
    success "Disk image created: ${disk_path}.xz"
    ls -lh "${disk_path}.xz"
}

# Main
main() {
    install_deps
    download_opensbi
    extract_opensbi
    download_uboot
    extract_uboot
    
    # Clean work dir
    rm -rf "${WORK_DIR}"
    mkdir -p "${WORK_DIR}/boot"
    
    build_opensbi
    build_uboot
    build_grub_efi
    create_grub_config
    create_uefi_structure
    copy_kernel_initramfs
    create_iso
    create_disk_image
    
    success "RISC-V64 mkiso profile completed!"
    log "Output in: ${OUTPUT_DIR}"
}

main "$@"