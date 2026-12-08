#!/usr/bin/env bash
#
# Fallback BIOS: grub-mkrescue with i386-pc for RUSTOS
# Creates bootable ISO/USB for legacy BIOS systems
#

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$(dirname "$(dirname "$SCRIPT_DIR")")")"
BUILD_DIR="${BUILD_DIR:-${PROJECT_ROOT}/target/bootloader/grub-bios}"
DIST_DIR="${DIST_DIR:-${PROJECT_ROOT}/dist/boot/grub/bios}"
ISO_DIR="${ISO_DIR:-${PROJECT_ROOT}/target/iso}"
WORK_DIR="${WORK_DIR:-${BUILD_DIR}/work}"
GRUB_PREFIX="${GRUB_PREFIX:-/boot/grub}"
RUSTOS_VERSION="${RUSTOS_VERSION:-dev}"

# GRUB modules for BIOS (i386-pc)
BIOS_MODULES=(
    all_video gfxterm gfxmenu video vbe font
    ext2 btrfs xfs fat ntfs ntfscomp hfs hfsplus jfs minix reiserfs zfs zfsinfo zfscrypt
    luks luks2 gcry_rijndael gcry_sha256 gcry_sha512 pbkdf2 cryptodisk
    lvm mdraid09 mdraid1x raid5rec raid6rec
    part_gpt part_msdos part_apple part_bsd part_sun part_sunpc
    search search_fs_uuid search_label configfile normal linux linux16
    multiboot multiboot2 chain loopback gzio xzio lzopio zstd
    echo test regexp datetime time datehook sleep reboot halt
    acpi cpuid fdt videoinfo videomode png jpeg tga gettext
    gfxterm_background gfxterm_menu gfxterm_loader bitmap bitmap_scale
    videomode_ata
)

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
die() { log_error "$*"; exit 1; }

require_cmd() {
    command -v "$1" >/dev/null 2>&1 || die "Required command '$1' not found"
}

setup_dirs() {
    log_info "Setting up BIOS build directories..."

    mkdir -p "${BUILD_DIR}" "${DIST_DIR}" "${WORK_DIR}" "${ISO_DIR}"
    mkdir -p "${WORK_DIR}/iso/boot/grub"
    mkdir -p "${WORK_DIR}/iso/EFI/BOOT"

    log_success "Directories ready"
}

build_grub_bios_core() {
    log_info "Building GRUB BIOS core image (i386-pc)..."

    local grub_cfg="${WORK_DIR}/grub.cfg"
    local theme_dir="${PROJECT_ROOT}/boot/grub/themes/rustos"
    local font_dir="${theme_dir}/fonts"

    # Generate minimal grub.cfg for embedding
    cat > "${grub_cfg}" << 'GRUBCFG'
# Minimal GRUB config embedded in BIOS core image
set timeout=5
set default=0

if [ -f /boot/grub/themes/rustos/theme.txt ]; then
    insmod png
    insmod jpeg
    loadfont /boot/grub/themes/rustos/fonts/unifont-regular-16.pf2
    loadfont /boot/grub/themes/rustos/fonts/noto-sans-16.pf2
    set theme=/boot/grub/themes/rustos/theme.txt
fi

insmod vbe
set gfxmode=1920x1080x32,auto
terminal_output gfxterm
set gfxpayload=keep

menuentry "RUSTOS" {
    echo "Loading RUSTOS (BIOS)..."
}
GRUBCFG

    # Build core.img
    local modules_str="${BIOS_MODULES[*]}"

    grub-mkimage \
        -O i386-pc \
        -p "${GRUB_PREFIX}" \
        -o "${WORK_DIR}/core.img" \
        -c "${grub_cfg}" \
        "${BIOS_MODULES[@]}" 2>/dev/null || \
        die "Failed to build GRUB BIOS core.img"

    # Create grub.img (boot.img + core.img)
    local boot_img="/usr/lib/grub/i386-pc/boot.img"
    if [[ ! -f "${boot_img}" ]]; then
        boot_img="/usr/lib/grub/i386-pc/bios.img"
    fi

    if [[ -f "${boot_img}" ]]; then
        cat "${boot_img}" "${WORK_DIR}/core.img" > "${WORK_DIR}/grub.img"
        log_success "Created grub.img (El Torito boot image)"
    else
        log_warn "boot.img not found at ${boot_img}. ISO may not boot on BIOS."
    fi

    log_success "GRUB BIOS core built"
}

build_grub_bios_standalone() {
    log_info "Building GRUB BIOS standalone (El Torito)..."

    local grub_cfg="${WORK_DIR}/grub.cfg"
    local theme_dir="${PROJECT_ROOT}/boot/grub/themes/rustos"
    local font_dir="${theme_dir}/fonts"

    # Use the same config as UEFI but adapted for BIOS
    local template="${PROJECT_ROOT}/boot/grub/grub.cfg.template"
    if [[ -f "${template}" ]]; then
        sed -e "s|@RUSTOS_VERSION@|${RUSTOS_VERSION}|g" \
            -e "s|@PLATFORM@|BIOS|g" \
            -e "s|@SECURE_BOOT@|Disabled|g" \
            -e "s|@KEYMAP@|us|g" \
            -e "s|@TIMEOUT@|5|g" \
            -e "s|@PROGRESS@|0|g" \
            "${template}" > "${grub_cfg}"
    fi

    local modules_str="${BIOS_MODULES[*]}"

    grub-mkstandalone \
        -O i386-pc \
        -o "${DIST_DIR}/grub-bios.img" \
        --modules="${modules_str}" \
        --themes="" \
        --fonts="" \
        "boot/grub/grub.cfg=${grub_cfg}" 2>/dev/null || \
        log_warn "grub-mkstandalone failed for BIOS, continuing..."

    # Also create modular version
    mkdir -p "${DIST_DIR}/boot/grub"
    cp "${grub_cfg}" "${DIST_DIR}/boot/grub/grub.cfg"
    cp -r "${theme_dir}" "${DIST_DIR}/boot/grub/themes/"

    # Copy GRUB modules
    if [[ -d /usr/lib/grub/i386-pc ]]; then
        cp -r /usr/lib/grub/i386-pc/* "${DIST_DIR}/boot/grub/" 2>/dev/null || \
            log_warn "Could not copy GRUB BIOS modules"
    fi

    log_success "GRUB BIOS standalone built: ${DIST_DIR}/grub-bios.img"
}

create_bios_iso() {
    log_info "Creating BIOS bootable ISO (grub-mkrescue)..."

    local iso_output="${ISO_DIR}/rustos-bios.iso"
    local iso_work="${WORK_DIR}/iso"

    # Prepare ISO structure
    mkdir -p "${iso_work}/boot/grub"
    mkdir -p "${iso_work}/EFI/BOOT"

    # Copy GRUB config and theme
    cp "${WORK_DIR}/grub.cfg" "${iso_work}/boot/grub/grub.cfg"
    cp -r "${PROJECT_ROOT}/boot/grub/themes/rustos" "${iso_work}/boot/grub/themes/"

    # Copy kernel and initramfs (placeholders for testing)
    mkdir -p "${iso_work}/boot"
    cat > "${iso_work}/boot/vmlinuz-rustos" << 'KERNELEOF'
#!/bin/sh
echo "RUSTOS Kernel (BIOS test stub)"
echo "Boot successful!"
sleep 10
poweroff -f
KERNELEOF
    chmod +x "${iso_work}/boot/vmlinuz-rustos"

    cat > "${iso_work}/boot/initramfs-rustos.img" << 'INITRDEOF'
#!/bin/sh
echo "RUSTOS Initramfs (BIOS test stub)"
INITRDEOF
    chmod +x "${iso_work}/boot/initramfs-rustos.img"

    # Create boot.img for El Torito if we have it
    local boot_img="${WORK_DIR}/grub.img"
    if [[ ! -f "${boot_img}" ]]; then
        boot_img="/usr/lib/grub/i386-pc/boot.img"
    fi

    # Build ISO with grub-mkrescue
    log_info "Running grub-mkrescue..."

    grub-mkrescue \
        -o "${iso_output}" \
        --modules="${BIOS_MODULES[*]}" \
        --themes="/boot/grub/themes/rustos/theme.txt" \
        --fonts="/boot/grub/themes/rustos/fonts/unifont-regular-16.pf2 /boot/grub/themes/rustos/fonts/noto-sans-16.pf2" \
        --locales="" \
        --install-modules="biosdisk part_msdos part_gpt" \
        "${iso_work}" 2>/dev/null || {
        log_warn "grub-mkrescue failed, trying alternative method..."

        # Alternative: use xorriso directly
        if command -v xorriso >/dev/null 2>&1; then
            xorriso -as mkisofs \
                -o "${iso_output}" \
                -b boot/grub/grub.img \
                -no-emul-boot \
                -boot-load-size 4 \
                -boot-info-table \
                --grub2-mbr /usr/lib/grub/i386-pc/boot_hybrid.img \
                "${iso_work}" 2>/dev/null || \
                die "xorriso also failed"
        else
            die "Both grub-mkrescue and xorriso failed"
        fi
    }

    log_success "BIOS ISO created: ${iso_output}"
}

create_hybrid_iso() {
    log_info "Creating hybrid ISO (UEFI + BIOS)..."

    local iso_output="${ISO_DIR}/rustos-hybrid.iso"
    local iso_work="${WORK_DIR}/iso-hybrid"

    mkdir -p "${iso_work}/boot/grub"
    mkdir -p "${iso_work}/EFI/BOOT"

    # Copy GRUB config (use the full template)
    local template="${PROJECT_ROOT}/boot/grub/grub.cfg.template"
    local grub_cfg="${iso_work}/boot/grub/grub.cfg"

    if [[ -f "${template}" ]]; then
        sed -e "s|@RUSTOS_VERSION@|${RUSTOS_VERSION}|g" \
            -e "s|@PLATFORM@|UEFI|g" \
            -e "s|@SECURE_BOOT@|Auto|g" \
            -e "s|@KEYMAP@|us|g" \
            -e "s|@TIMEOUT@|5|g" \
            -e "s|@PROGRESS@|0|g" \
            "${template}" > "${grub_cfg}"
    fi

    # Copy theme
    cp -r "${PROJECT_ROOT}/boot/grub/themes/rustos" "${iso_work}/boot/grub/themes/"

    # Copy UEFI GRUB
    if [[ -f "${PROJECT_ROOT}/dist/boot/grub/uefi/grubx64.efi" ]]; then
        cp "${PROJECT_ROOT}/dist/boot/grub/uefi/grubx64.efi" "${iso_work}/EFI/BOOT/BOOTX64.EFI"
        cp "${PROJECT_ROOT}/dist/boot/grub/uefi/grubx64.efi" "${iso_work}/EFI/BOOT/grubx64.efi"
    fi

    # Copy BIOS GRUB (El Torito)
    if [[ -f "${WORK_DIR}/grub.img" ]]; then
        cp "${WORK_DIR}/grub.img" "${iso_work}/boot/grub/grub.img"
    elif [[ -f "${DIST_DIR}/grub-bios.img" ]]; then
        cp "${DIST_DIR}/grub-bios.img" "${iso_work}/boot/grub/grub.img"
    fi

    # Copy kernel and initramfs
    mkdir -p "${iso_work}/boot"
    cat > "${iso_work}/boot/vmlinuz-rustos" << 'KERNELEOF'
#!/bin/sh
echo "RUSTOS Kernel (Hybrid test stub)"
echo "Boot successful!"
sleep 10
poweroff -f
KERNELEOF
    chmod +x "${iso_work}/boot/vmlinuz-rustos"

    cat > "${iso_work}/boot/initramfs-rustos.img" << 'INITRDEOF'
#!/bin/sh
echo "RUSTOS Initramfs (Hybrid test stub)"
INITRDEOF
    chmod +x "${iso_work}/boot/initramfs-rustos.img"

    # Build hybrid ISO
    log_info "Building hybrid ISO with grub-mkrescue..."

    grub-mkrescue \
        -o "${iso_output}" \
        --modules="all_video gfxterm gfxmenu video vbe font efi_gop efi_uga ext2 btrfs xfs fat ntfs luks lvm mdraid part_gpt part_msdos search search_fs_uuid search_label configfile normal linux linuxefi multiboot chain loopback gzio xzio lzopio zstd echo test regexp datetime time datehook sleep reboot halt acpi cpuid fdt videoinfo videomode png jpeg tga gettext gfxterm_background gfxterm_menu gfxterm_loader bitmap bitmap_scale videomode_efi" \
        --themes="/boot/grub/themes/rustos/theme.txt" \
        --fonts="/boot/grub/themes/rustos/fonts/unifont-regular-16.pf2 /boot/grub/themes/rustos/fonts/noto-sans-16.pf2 /boot/grub/themes/rustos/fonts/noto-sans-bold-16.pf2" \
        --locales="" \
        --install-modules="biosdisk part_msdos part_gpt efi_gop efi_uga" \
        --compress=xz \
        "${iso_work}" 2>/dev/null || {
        log_warn "grub-mkrescue failed, trying xorriso..."

        if command -v xorriso >/dev/null 2>&1; then
            xorriso -as mkisofs \
                -o "${iso_output}" \
                -b boot/grub/grub.img \
                -no-emul-boot \
                -boot-load-size 4 \
                -boot-info-table \
                --grub2-mbr /usr/lib/grub/i386-pc/boot_hybrid.img \
                -eltorito-alt-boot \
                -e EFI/BOOT/BOOTX64.EFI \
                -no-emul-boot \
                -isohybrid-gpt-basdat \
                "${iso_work}" 2>/dev/null || \
                die "xorriso also failed"
        else
            die "Both grub-mkrescue and xorriso failed"
        fi
    }

    log_success "Hybrid ISO created: ${iso_output}"
}

test_bios_iso() {
    log_info "Testing BIOS ISO with QEMU..."

    local iso="${ISO_DIR}/rustos-bios.iso"
    [[ -f "${iso}" ]] || die "BIOS ISO not found: ${iso}"

    qemu-system-x86_64 \
        -machine pc,accel=kvm \
        -cpu host \
        -smp 2 \
        -m 1024 \
        -display gtk \
        -serial stdio \
        -cdrom "${iso}" \
        -name "RUSTOS BIOS Test"
}

verify_build() {
    log_info "Verifying BIOS build artifacts..."

    local errors=0

    [[ -f "${WORK_DIR}/core.img" ]] || { log_error "Missing core.img"; errors=$((errors+1)); }
    [[ -f "${DIST_DIR}/grub-bios.img" ]] || log_warn "Missing grub-bios.img"
    [[ -f "${DIST_DIR}/boot/grub/grub.cfg" ]] || log_warn "Missing BIOS grub.cfg"
    [[ -f "${ISO_DIR}/rustos-bios.iso" ]] || log_warn "Missing BIOS ISO"
    [[ -f "${ISO_DIR}/rustos-hybrid.iso" ]] || log_warn "Missing hybrid ISO"

    if [[ ${errors} -eq 0 ]]; then
        log_success "BIOS build verified"
    else
        log_error "${errors} critical artifacts missing"
        return 1
    fi
}

main() {
    local action="${1:-all}"

    require_cmd grub-mkimage
    require_cmd grub-mkstandalone
    require_cmd grub-mkrescue
    require_cmd sed

    case "${action}" in
        --core)
            setup_dirs
            build_grub_bios_core
            ;;
        --standalone)
            setup_dirs
            build_grub_bios_standalone
            ;;
        --iso)
            setup_dirs
            build_grub_bios_core
            create_bios_iso
            ;;
        --hybrid)
            setup_dirs
            build_grub_bios_core
            create_hybrid_iso
            ;;
        --test)
            test_bios_iso
            ;;
        --verify)
            verify_build
            ;;
        all)
            setup_dirs
            build_grub_bios_core
            build_grub_bios_standalone
            create_bios_iso
            create_hybrid_iso
            verify_build
            log_success "BIOS fallback build complete!"
            echo "Output:"
            echo "  - ${DIST_DIR}/grub-bios.img (El Torito boot image)"
            echo "  - ${DIST_DIR}/boot/grub/ (modular GRUB)"
            echo "  - ${ISO_DIR}/rustos-bios.iso (BIOS-only ISO)"
            echo "  - ${ISO_DIR}/rustos-hybrid.iso (UEFI+BIOS hybrid ISO)"
            ;;
        *)
            cat << EOF
Usage: $0 [ACTION]

Build fallback BIOS bootloader (i386-pc) for RUSTOS

ACTIONS:
    all           Build everything (default)
    --core        Build GRUB BIOS core image only
    --standalone  Build standalone GRUB BIOS only
    --iso         Create BIOS-only ISO
    --hybrid      Create hybrid UEFI+BIOS ISO
    --test        Test BIOS ISO with QEMU
    --verify      Verify build artifacts

ENVIRONMENT:
    BUILD_DIR       Build directory (default: target/bootloader/grub-bios)
    DIST_DIR        Distribution directory (default: dist/boot/grub/bios)
    ISO_DIR         ISO output directory (default: target/iso)
    WORK_DIR        Work directory (default: target/bootloader/grub-bios/work)
    GRUB_PREFIX     GRUB prefix path (default: /boot/grub)
    RUSTOS_VERSION  Version string (default: dev)

EXAMPLES:
    $0                                    # Build all BIOS artifacts
    $0 --iso                              # Create BIOS ISO only
    $0 --hybrid                           # Create hybrid ISO
    $0 --test                             # Test BIOS ISO in QEMU

REQUIREMENTS:
    - grub-mkimage, grub-mkstandalone, grub-mkrescue
    - xorriso (for hybrid ISO fallback)
    - /usr/lib/grub/i386-pc/ (GRUB BIOS modules)
    - qemu-system-x86_64 (for testing)
EOF
            exit 1
            ;;
    esac
}

main "$@"