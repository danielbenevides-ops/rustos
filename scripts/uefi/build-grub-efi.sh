#!/usr/bin/env bash
#
# Build GRUB EFI binary (x86_64-efi) with required modules for RUSTOS
# Modules: part_gpt, part_msdos, fat, ext2, normal, chain, efi_gop, efi_uga,
#          video, gfxterm, font, png, jpeg, search, search_fs_uuid,
#          search_label, search_fs_file, linux, linuxefi, configfile,
#          terminal, echo, test, true, false, help, halt, reboot, sleep,
#          keystatus, ls, cat, printf, echo, test
#

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$(dirname "$(dirname "$SCRIPT_DIR")")")"
BUILD_DIR="${BUILD_DIR:-${PROJECT_ROOT}/target/bootloader/grub-uefi}"
DIST_DIR="${DIST_DIR:-${PROJECT_ROOT}/dist/boot/grub/uefi}"
WORK_DIR="${WORK_DIR:-${BUILD_DIR}/work}"
GRUB_PREFIX="${GRUB_PREFIX:-/boot/grub}"
RUSTOS_VERSION="${RUSTOS_VERSION:-dev}"

# GRUB modules for UEFI (as specified)
GRUB_MODULES=(
    part_gpt part_msdos fat ext2
    normal chain
    efi_gop efi_uga
    video gfxterm font
    png jpeg
    search search_fs_uuid search_label search_fs_file
    linux linuxefi
    configfile
    terminal
    echo test true false help
    halt reboot sleep
    keystatus ls cat printf
    # Additional useful modules
    gzio xzio lzopio zstd
    loopback
    datetime time datehook
    acpi cpuid fdt
    videoinfo videomode videomode_efi
    bitmap bitmap_scale
    gfxterm_background gfxterm_menu gfxterm_loader
    gettext regexp
    all_video
    luks luks2 gcry_rijndael gcry_sha256 gcry_sha512 pbkdf2 cryptodisk
    lvm mdraid09 mdraid1x raid5rec raid6rec
    btrfs xfs ntfs ntfscomp hfs hfsplus jfs minix reiserfs zfs zfsinfo zfscrypt
    part_apple part_bsd part_sun part_sunpc
    multiboot multiboot2
)

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN[SUCCESS]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
die() { log_error "$*"; exit 1; }

require_cmd() {
    command -v "$1" >/dev/null 2>&1 || die "Required command '$1' not found"
}

setup_dirs() {
    log_info "Setting up directories..."
    mkdir -p "${BUILD_DIR}" "${DIST_DIR}" "${WORK_DIR}"
    log_success "Directories ready"
}

build_grub_standalone() {
    log_info "Building GRUB standalone EFI binary (grubx64.efi)..."

    local grub_cfg="${WORK_DIR}/grub.cfg"
    local theme_dir="${PROJECT_ROOT}/boot/grub/themes/rustos"
    local font_dir="${theme_dir}/fonts"

    # Generate minimal grub.cfg for embedding
    cat > "${grub_cfg}" << 'GRUBCFG'
# Minimal GRUB config embedded in standalone binary
set timeout=5
set default=0

# Load theme if available
if [ -f /boot/grub/themes/rustos/theme.txt ]; then
    insmod png
    insmod jpeg
    loadfont /boot/grub/themes/rustos/fonts/unifont-regular-16.pf2
    loadfont /boot/grub/themes/rustos/fonts/noto-sans-16.pf2
    set theme=/boot/grub/themes/rustos/theme.txt
fi

# Platform detection
if [ "$grub_platform" = "efi" ]; then
    insmod efi_gop
    insmod efi_uga
    set gfxmode=auto
else
    insmod vbe
    set gfxmode=1920x1080x32,auto
fi

terminal_output gfxterm
set gfxpayload=keep

# Default entry - will be overridden by external grub.cfg
menuentry "RUSTOS" {
    echo "Loading RUSTOS..."
    # External config will provide actual boot logic
}
GRUBCFG

    # Build module list string
    local modules_str="${GRUB_MODULES[*]}"

    # Build standalone GRUB EFI
    grub-mkstandalone \
        -O x86_64-efi \
        -o "${DIST_DIR}/grubx64.efi" \
        --modules="${modules_str}" \
        --themes="/themes/rustos/theme.txt" \
        --fonts="/fonts/unifont-regular-16.pf2 /fonts/unifont-bold-16.pf2 /fonts/noto-sans-16.pf2 /fonts/noto-sans-bold-16.pf2 /fonts/noto-sans-14.pf2 /fonts/noto-sans-12.pf2 /fonts/noto-sans-11.pf2 /fonts/noto-sans-10.pf2 /fonts/noto-sans-bold-24.pf2 /fonts/noto-sans-bold-20.pf2 /fonts/noto-sans-bold-14.pf2" \
        "boot/grub/grub.cfg=${grub_cfg}" \
        "boot/grub/themes/rustos/theme.txt=${theme_dir}/theme.txt" \
        "boot/grub/themes/rustos/fonts/unifont-regular-16.pf2=${font_dir}/unifont-regular-16.pf2" \
        "boot/grub/themes/rustos/fonts/unifont-bold-16.pf2=${font_dir}/unifont-bold-16.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-16.pf2=${font_dir}/noto-sans-16.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-bold-16.pf2=${font_dir}/noto-sans-bold-16.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-14.pf2=${font_dir}/noto-sans-14.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-12.pf2=${font_dir}/noto-sans-12.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-11.pf2=${font_dir}/noto-sans-11.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-10.pf2=${font_dir}/noto-sans-10.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-bold-24.pf2=${font_dir}/noto-sans-bold-24.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-bold-20.pf2=${font_dir}/noto-sans-bold-20.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-bold-14.pf2=${font_dir}/noto-sans-bold-14.pf2" \
        "boot/grub/themes/rustos/background.png=${theme_dir}/background.png" \
        "boot/grub/themes/rustos/logo.png=${theme_dir}/logo.png" 2>/dev/null || \
        die "Failed to build GRUB UEFI standalone"

    log_success "GRUB standalone built: ${DIST_DIR}/grubx64.efi"
}

build_grub_modular() {
    log_info "Building modular GRUB (grub.efi + modules)..."

    local grub_work="${WORK_DIR}/modular"
    local grub_dist="${DIST_DIR}/modular"

    mkdir -p "${grub_work}" "${grub_dist}/boot/grub" "${grub_dist}/boot/grub/themes/rustos"

    # Create full grub.cfg from template
    local template="${PROJECT_ROOT}/boot/grub/grub.cfg.template"
    local output="${grub_work}/grub.cfg"

    if [[ -f "${template}" ]]; then
        sed -e "s|@RUSTOS_VERSION@|${RUSTOS_VERSION}|g" \
            -e "s|@PLATFORM@|UEFI|g" \
            -e "s|@SECURE_BOOT@|Enabled|g" \
            -e "s|@KEYMAP@|us|g" \
            -e "s|@TIMEOUT@|5|g" \
            -e "s|@PROGRESS@|0|g" \
            "${template}" > "${output}"
    else
        log_warn "Template not found, using minimal config"
        cp "${WORK_DIR}/grub.cfg" "${output}"
    fi

    # Copy theme
    cp -r "${PROJECT_ROOT}/boot/grub/themes/rustos/"* "${grub_dist}/boot/grub/themes/rustos/" 2>/dev/null || true

    # Copy GRUB modules from system
    if [[ -d /usr/lib/grub/x86_64-efi ]]; then
        cp -r /usr/lib/grub/x86_64-efi/* "${grub_dist}/boot/grub/" 2>/dev/null || \
            log_warn "Could not copy GRUB UEFI modules"
    fi

    # Create grub.efi (core image)
    grub-mkimage \
        -O x86_64-efi \
        -p "${GRUB_PREFIX}" \
        -o "${grub_dist}/boot/grub/grub.efi" \
        -c "${output}" \
        "${GRUB_MODULES[@]}" 2>/dev/null || \
        die "Failed to build GRUB modular core image"

    # Copy config
    cp "${output}" "${grub_dist}/boot/grub/grub.cfg"

    log_success "Modular GRUB built: ${grub_dist}"
}

create_bootx64_efi() {
    log_info "Creating BOOTX64.EFI (fallback bootloader)..."

    # Copy standalone as BOOTX64.EFI (UEFI fallback path)
    cp "${DIST_DIR}/grubx64.efi" "${DIST_DIR}/BOOTX64.EFI"

    # Also create in EFI/BOOT structure
    mkdir -p "${DIST_DIR}/EFI/BOOT"
    cp "${DIST_DIR}/grubx64.efi" "${DIST_DIR}/EFI/BOOT/BOOTX64.EFI"
    cp "${DIST_DIR}/grubx64.efi" "${DIST_DIR}/EFI/BOOT/grubx64.efi"

    log_success "BOOTX64.EFI created at ${DIST_DIR}/EFI/BOOT/BOOTX64.EFI"
}

verify_build() {
    log_info "Verifying build artifacts..."

    local errors=0

    [[ -f "${DIST_DIR}/grubx64.efi" ]] || { log_error "Missing grubx64.efi"; errors=$((errors+1)); }
    [[ -f "${DIST_DIR}/BOOTX64.EFI" ]] || { log_error "Missing BOOTX64.EFI"; errors=$((errors+1)); }
    [[ -f "${DIST_DIR}/EFI/BOOT/BOOTX64.EFI" ]] || { log_error "Missing EFI/BOOT/BOOTX64.EFI"; errors=$((errors+1)); }
    [[ -f "${DIST_DIR}/modular/boot/grub/grub.efi" ]] || log_warn "Missing modular grub.efi"
    [[ -f "${DIST_DIR}/modular/boot/grub/grub.cfg" ]] || log_warn "Missing modular grub.cfg"

    if [[ ${errors} -eq 0 ]]; then
        log_success "All critical artifacts present"
    else
        log_error "${errors} critical artifacts missing"
        return 1
    fi
}

main() {
    log_info "Building GRUB UEFI for RUSTOS..."

    require_cmd grub-mkstandalone
    require_cmd grub-mkimage
    require_cmd sed

    setup_dirs
    build_grub_standalone
    build_grub_modular
    create_bootx64_efi
    verify_build

    log_success "GRUB UEFI build complete!"
    echo "Output directory: ${DIST_DIR}"
    echo "  - grubx64.efi (standalone)"
    echo "  - BOOTX64.EFI (UEFI fallback)"
    echo "  - EFI/BOOT/BOOTX64.EFI (UEFI standard path)"
    echo "  - modular/ (grub.efi + modules)"
}

main "$@"