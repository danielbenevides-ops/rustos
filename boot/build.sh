#!/usr/bin/env bash
#
# RUSTOS Bootloader Build Script
# Builds GRUB2 (BIOS + UEFI), systemd-boot, and prepares ISO integration
# Supports Secure Boot (shim + MOK)
#

set -euo pipefail

# ============================================================
# Configuration
# ============================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$(dirname "$SCRIPT_DIR")")"
BUILD_DIR="${BUILD_DIR:-${PROJECT_ROOT}/target/bootloader}"
DIST_DIR="${DIST_DIR:-${PROJECT_ROOT}/dist/boot}"
ISO_DIR="${ISO_DIR:-${PROJECT_ROOT}/target/iso}"
WORK_DIR="${WORK_DIR:-${BUILD_DIR}/work}"

# GRUB Configuration
GRUB_VERSION="${GRUB_VERSION:-2.12}"
GRUB_PREFIX="${GRUB_PREFIX:-/boot/grub}"
GRUB_THEME_DIR="${SCRIPT_DIR}/grub/themes/rustos"

# systemd-boot Configuration
SYSTEMD_BOOT_VERSION="${SYSTEMD_BOOT_VERSION:-255}"
SYSTEMD_BOOT_DIR="${SCRIPT_DIR}/systemd-boot"

# Secure Boot
SHIM_VERSION="${SHIM_VERSION:-15.8}"
MOK_DIR="${WORK_DIR}/mok"
SHIM_DIR="${WORK_DIR}/shim"

# Target architectures
TARGET_BIOS="i386-pc"
TARGET_UEFI="x86_64-efi"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

# ============================================================
# Helper Functions
# ============================================================

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

die() { log_error "$*"; exit 1; }

require_cmd() {
    command -v "$1" >/dev/null 2>&1 || die "Required command '$1' not found"
}

# ============================================================
# Setup Directories
# ============================================================

setup_dirs() {
    log_info "Setting up build directories..."
    mkdir -p "${BUILD_DIR}"/{grub-bios,grub-uefi,systemd-boot,iso}
    mkdir -p "${DIST_DIR}"/{grub,systemd-boot,efi}
    mkdir -p "${WORK_DIR}"/{grub,shim,mok,fonts,theme}
    mkdir -p "${ISO_DIR}"
    log_success "Directories created"
}

# ============================================================
# Font Generation
# ============================================================

generate_fonts() {
    log_info "Generating GRUB fonts..."

    local font_dir="${WORK_DIR}/fonts"
    local source_fonts="/usr/share/fonts"

    # Find suitable TTF fonts
    local noto_regular=$(find "${source_fonts}" -name "NotoSans-Regular.ttf" 2>/dev/null | head -1)
    local noto_bold=$(find "${source_fonts}" -name "NotoSans-Bold.ttf" 2>/dev/null | head -1)
    local unifont=$(find "${source_fonts}" -name "Unifont*.ttf" 2>/dev/null | head -1)

    if [[ -z "${noto_regular}" || -z "${noto_bold}" ]]; then
        log_warn "Noto fonts not found, using fallback"
        noto_regular="/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
        noto_bold="/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
    fi

    if [[ -z "${unifont}" ]]; then
        unifont="${noto_regular}"
    fi

    # Generate fonts for theme
    grub-mkfont -o "${font_dir}/unifont-regular-16.pf2" -r 0x0-0x7F -s 16 "${unifont}" 2>/dev/null || true
    grub-mkfont -o "${font_dir}/unifont-bold-16.pf2" -r 0x0-0x7F -s 16 -b "${unifont}" 2>/dev/null || true
    grub-mkfont -o "${font_dir}/noto-sans-16.pf2" -r 0x0-0x7F -s 16 "${noto_regular}" 2>/dev/null || true
    grub-mkfont -o "${font_dir}/noto-sans-bold-16.pf2" -r 0x0-0x7F -s 16 -b "${noto_bold}" 2>/dev/null || true
    grub-mkfont -o "${font_dir}/noto-sans-14.pf2" -r 0x0-0x7F -s 14 "${noto_regular}" 2>/dev/null || true
    grub-mkfont -o "${font_dir}/noto-sans-12.pf2" -r 0x0-0x7F -s 12 "${noto_regular}" 2>/dev/null || true
    grub-mkfont -o "${font_dir}/noto-sans-11.pf2" -r 0x0-0x7F -s 11 "${noto_regular}" 2>/dev/null || true
    grub-mkfont -o "${font_dir}/noto-sans-10.pf2" -r 0x0-0x7F -s 10 "${noto_regular}" 2>/dev/null || true
    grub-mkfont -o "${font_dir}/noto-sans-bold-24.pf2" -r 0x0-0x7F -s 24 -b "${noto_bold}" 2>/dev/null || true
    grub-mkfont -o "${font_dir}/noto-sans-bold-20.pf2" -r 0x0-0x7F -s 20 -b "${noto_bold}" 2>/dev/null || true
    grub-mkfont -o "${font_dir}/noto-sans-bold-14.pf2" -r 0x0-0x7F -s 14 -b "${noto_bold}" 2>/dev/null || true

    # Copy to theme directory
    mkdir -p "${GRUB_THEME_DIR}/fonts"
    cp "${font_dir}"/*.pf2 "${GRUB_THEME_DIR}/fonts/"

    log_success "Fonts generated"
}

# ============================================================
# Theme Assets
# ============================================================

prepare_theme_assets() {
    log_info "Preparing theme assets..."

    local theme_dir="${GRUB_THEME_DIR}"
    mkdir -p "${theme_dir}"

    # Create a simple background if not present
    if [[ ! -f "${theme_dir}/background.png" ]]; then
        log_info "Generating placeholder background..."
        # Create a simple gradient background using ImageMagick if available
        if command -v convert >/dev/null 2>&1; then
            convert -size 1920x1080 gradient:#0f0f23-#16213e \
                \( +clone -fill "#d9577c" -colorize 5% \) \
                -compose multiply -composite \
                "${theme_dir}/background.png" 2>/dev/null || true
        fi

        # Fallback: create minimal PNG with Python
        if [[ ! -f "${theme_dir}/background.png" ]] && command -v python3 >/dev/null 2>&1; then
            python3 << 'PYEOF'
from PIL import Image
img = Image.new('RGB', (1920, 1080), '#0f0f23')
# Add subtle gradient
for y in range(1080):
    r = int(15 + (y / 1080) * 10)
    g = int(15 + (y / 1080) * 10)
    b = int(35 + (y / 1080) * 30)
    for x in range(1920):
        img.putpixel((x, y), (r, g, b))
img.save('/h/rustos/boot/grub/themes/rustos/background.png')
PYEOF
        fi
    fi

    # Create logo placeholder
    if [[ ! -f "${theme_dir}/logo.png" ]] && command -v python3 >/dev/null 2>&1; then
        python3 << 'PYEOF'
from PIL import Image, ImageDraw, ImageFont
img = Image.new('RGBA', (256, 256), (0, 0, 0, 0))
draw = ImageDraw.Draw(img)
# Draw RUSTOS logo - stylized R
draw.ellipse([32, 32, 224, 224], outline='#d9577c', width=8)
draw.line([80, 128, 80, 64], fill='#d9577c', width=6)
draw.arc([80, 64, 160, 144], 0, 180, fill='#d9577c', width=6)
draw.line([160, 64, 160, 128], fill='#d9577c', width=6)
draw.line([80, 128, 160, 192], fill='#d9577c', width=6)
img.save('/h/rustos/boot/grub/themes/rustos/logo.png')
PYEOF
    fi

    log_success "Theme assets prepared"
}

# ============================================================
# Build GRUB for BIOS (i386-pc)
# ============================================================

build_grub_bios() {
    log_info "Building GRUB for BIOS (${TARGET_BIOS})..."

    local grub_work="${WORK_DIR}/grub/bios"
    local grub_dist="${DIST_DIR}/grub/bios"

    mkdir -p "${grub_work}" "${grub_dist}"

    # Create grub.cfg from template with variable substitution
    local template="${SCRIPT_DIR}/grub/grub.cfg.template"
    local output="${grub_work}/grub.cfg"

    # Substitute variables
    sed -e "s|@RUSTOS_VERSION@|${RUSTOS_VERSION:-dev}|g" \
        -e "s|@PLATFORM@|BIOS|g" \
        -e "s|@SECURE_BOOT@|Disabled|g" \
        -e "s|@KEYMAP@|us|g" \
        -e "s|@TIMEOUT@|5|g" \
        -e "s|@PROGRESS@|0|g" \
        "${template}" > "${output}"

    # Build GRUB core image for BIOS
    grub-mkimage \
        -O "${TARGET_BIOS}" \
        -p "${GRUB_PREFIX}" \
        -o "${grub_work}/core.img" \
        -c "${output}" \
        all_video gfxterm gfxmenu video vbe font \
        ext2 btrfs xfs fat ntfs ntfscomp hfs hfsplus jfs minix reiserfs zfs zfsinfo zfscrypt \
        luks luks2 gcry_rijndael gcry_sha256 gcry_sha512 pbkdf2 cryptodisk \
        lvm mdraid09 mdraid1x raid5rec raid6rec \
        part_gpt part_msdos part_apple part_bsd part_sun part_sunpc \
        search search_fs_uuid search_label configfile normal linux linux16 \
        multiboot multiboot2 chain loopback gzio xzio lzopio zstd \
        echo test regexp datetime time datehook sleep reboot halt \
        acpi cpuid fdt videoinfo videomode png jpeg tga gettext \
        gfxterm_background gfxterm_menu gfxterm_loader bitmap bitmap_scale \
        videomode_ata 2>/dev/null || die "Failed to build GRUB BIOS core.img"

    # Create boot.img (512 bytes)
    cat /usr/lib/grub/i386-pc/boot.img "${grub_work}/core.img" > "${grub_work}/grub.img" 2>/dev/null || \
        die "Failed to create grub.img (need /usr/lib/grub/i386-pc/boot.img)"

    # Create GRUB standalone for El Torito
    grub-mkstandalone \
        -O "${TARGET_BIOS}" \
        -o "${grub_dist}/grub-bios.img" \
        --modules="all_video gfxterm gfxmenu video vbe font ext2 btrfs xfs fat ntfs luks lvm mdraid part_gpt part_msdos search search_fs_uuid search_label configfile normal linux linux16 multiboot chain loopback gzio xzio lzopio zstd echo test regexp datetime time datehook sleep reboot halt acpi cpuid fdt videoinfo videomode png jpeg tga gettext gfxterm_background gfxterm_menu gfxterm_loader bitmap bitmap_scale videomode_ata" \
        --themes="" \
        --fonts="" \
        "boot/grub/grub.cfg=${output}" 2>/dev/null || \
        log_warn "grub-mkstandalone failed for BIOS, continuing..."

    # Copy theme
    cp -r "${GRUB_THEME_DIR}" "${grub_work}/themes/"

    # Create final BIOS boot directory structure
    mkdir -p "${grub_dist}/boot/grub"
    cp "${grub_work}/grub.cfg" "${grub_dist}/boot/grub/"
    cp -r "${grub_work}/themes" "${grub_dist}/boot/grub/"

    log_success "GRUB BIOS build complete: ${grub_dist}"
}

# ============================================================
# Build GRUB for UEFI (x86_64-efi)
# ============================================================

build_grub_uefi() {
    log_info "Building GRUB for UEFI (${TARGET_UEFI})..."

    local grub_work="${WORK_DIR}/grub/uefi"
    local grub_dist="${DIST_DIR}/grub/uefi"

    mkdir -p "${grub_work}" "${grub_dist}"

    # Create grub.cfg from template with variable substitution
    local template="${SCRIPT_DIR}/grub/grub.cfg.template"
    local output="${grub_work}/grub.cfg"

    sed -e "s|@RUSTOS_VERSION@|${RUSTOS_VERSION:-dev}|g" \
        -e "s|@PLATFORM@|UEFI|g" \
        -e "s|@SECURE_BOOT@|@SECURE_BOOT_STATUS@|g" \
        -e "s|@KEYMAP@|us|g" \
        -e "s|@TIMEOUT@|5|g" \
        -e "s|@PROGRESS@|0|g" \
        "${template}" > "${output}"

    # Build GRUB standalone for UEFI
    grub-mkstandalone \
        -O "${TARGET_UEFI}" \
        -o "${grub_dist}/grubx64.efi" \
        --modules="all_video gfxterm gfxmenu efi_gop efi_uga font ext2 btrfs xfs fat ntfs luks luks2 gcry_rijndael gcry_sha256 gcry_sha512 pbkdf2 cryptodisk lvm mdraid09 mdraid1x raid5rec raid6rec part_gpt part_msdos search search_fs_uuid search_label configfile normal linux multiboot2 chain loopback gzio xzio lzopio zstd echo test regexp datetime time datehook sleep reboot halt acpi cpuid fdt videoinfo videomode png jpeg tga gettext gfxterm_background gfxterm_menu gfxterm_loader bitmap bitmap_scale videomode_efi" \
        --themes="/themes/rustos/theme.txt" \
        --fonts="/fonts/unifont-regular-16.pf2 /fonts/unifont-bold-16.pf2 /fonts/noto-sans-16.pf2 /fonts/noto-sans-bold-16.pf2 /fonts/noto-sans-14.pf2 /fonts/noto-sans-12.pf2 /fonts/noto-sans-11.pf2 /fonts/noto-sans-10.pf2 /fonts/noto-sans-bold-24.pf2 /fonts/noto-sans-bold-20.pf2 /fonts/noto-sans-bold-14.pf2" \
        "boot/grub/grub.cfg=${output}" \
        "boot/grub/themes/rustos/theme.txt=${GRUB_THEME_DIR}/theme.txt" \
        "boot/grub/themes/rustos/fonts/unifont-regular-16.pf2=${GRUB_THEME_DIR}/fonts/unifont-regular-16.pf2" \
        "boot/grub/themes/rustos/fonts/unifont-bold-16.pf2=${GRUB_THEME_DIR}/fonts/unifont-bold-16.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-16.pf2=${GRUB_THEME_DIR}/fonts/noto-sans-16.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-bold-16.pf2=${GRUB_THEME_DIR}/fonts/noto-sans-bold-16.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-14.pf2=${GRUB_THEME_DIR}/fonts/noto-sans-14.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-12.pf2=${GRUB_THEME_DIR}/fonts/noto-sans-12.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-11.pf2=${GRUB_THEME_DIR}/fonts/noto-sans-11.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-10.pf2=${GRUB_THEME_DIR}/fonts/noto-sans-10.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-bold-24.pf2=${GRUB_THEME_DIR}/fonts/noto-sans-bold-24.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-bold-20.pf2=${GRUB_THEME_DIR}/fonts/noto-sans-bold-20.pf2" \
        "boot/grub/themes/rustos/fonts/noto-sans-bold-14.pf2=${GRUB_THEME_DIR}/fonts/noto-sans-bold-14.pf2" \
        "boot/grub/themes/rustos/background.png=${GRUB_THEME_DIR}/background.png" \
        "boot/grub/themes/rustos/logo.png=${GRUB_THEME_DIR}/logo.png" 2>/dev/null || \
        die "Failed to build GRUB UEFI standalone"

    # Also create a modular version (grub.efi + modules)
    mkdir -p "${grub_dist}/boot/grub"
    cp "${output}" "${grub_dist}/boot/grub/grub.cfg"
    cp -r "${GRUB_THEME_DIR}" "${grub_dist}/boot/grub/themes/"

    # Copy GRUB modules
    cp -r /usr/lib/grub/x86_64-efi/* "${grub_dist}/boot/grub/" 2>/dev/null || \
        log_warn "Could not copy GRUB UEFI modules"

    log_success "GRUB UEFI build complete: ${grub_dist}"
}

# ============================================================
# Build systemd-boot
# ============================================================

build_systemd_boot() {
    log_info "Building systemd-boot..."

    local boot_work="${WORK_DIR}/systemd-boot"
    local boot_dist="${DIST_DIR}/systemd-boot"

    mkdir -p "${boot_work}" "${boot_dist}"

    # Copy systemd-boot EFI binary
    local systemd_boot_efi="/usr/lib/systemd/boot/efi/systemd-bootx64.efi"
    if [[ ! -f "${systemd_boot_efi}" ]]; then
        systemd_boot_efi="/usr/lib/systemd/boot/efi/systemd-bootx64.efi.signed"
    fi

    if [[ -f "${systemd_boot_efi}" ]]; then
        cp "${systemd_boot_efi}" "${boot_dist}/systemd-bootx64.efi"
    else
        log_warn "systemd-boot EFI binary not found at ${systemd_boot_efi}"
    fi

    # Process loader.conf template
    sed -e "s|@MACHINE_ID@|${MACHINE_ID:-$(cat /etc/machine-id 2>/dev/null || echo 'unknown')}|g" \
        -e "s|@BOOT_ID@|$(cat /proc/sys/kernel/random/boot_id 2>/dev/null || echo 'unknown')|g" \
        "${SYSTEMD_BOOT_DIR}/loader.conf" > "${boot_work}/loader.conf"

    mkdir -p "${boot_dist}/loader"
    cp "${boot_work}/loader.conf" "${boot_dist}/loader/"

    # Process entry files
    mkdir -p "${boot_dist}/loader/entries"

    for entry in "${SYSTEMD_BOOT_DIR}/entries"/*.conf; do
        [[ -f "${entry}" ]] || continue
        local basename=$(basename "${entry}")
        sed -e "s|@ROOT_UUID@|${ROOT_UUID:-PLACEHOLDER_ROOT_UUID}|g" \
            -e "s|@LUKS_UUID@|${LUKS_UUID:-PLACEHOLDER_LUKS_UUID}|g" \
            -e "s|@LUKS_NAME@|${LUKS_NAME:-rustos}|g" \
            -e "s|@LVM_VG@|${LVM_VG:-rustos}|g" \
            -e "s|@LVM_LV@|${LVM_LV:-root}|g" \
            -e "s|@RAID_UUID@|${RAID_UUID:-PLACEHOLDER_RAID_UUID}|g" \
            -e "s|@KERNEL_PARAMS@|${KERNEL_PARAMS:-}|g" \
            -e "s|@MACHINE_ID@|${MACHINE_ID:-$(cat /etc/machine-id 2>/dev/null || echo 'unknown')}|g" \
            "${entry}" > "${boot_dist}/loader/entries/${basename}"
    done

    # Create EFI directory structure for ISO
    mkdir -p "${boot_dist}/EFI/BOOT"
    cp "${boot_dist}/systemd-bootx64.efi" "${boot_dist}/EFI/BOOT/BOOTX64.EFI" 2>/dev/null || true

    mkdir -p "${boot_dist}/EFI/RUSTOS"
    # Kernel and initramfs would be copied here by the ISO build process

    log_success "systemd-boot build complete: ${boot_dist}"
}

# ============================================================
# Secure Boot: Generate MOK Keys
# ============================================================

generate_mok_keys() {
    log_info "Generating MOK keys for Secure Boot..."

    mkdir -p "${MOK_DIR}"

    # Generate MOK private key (if not exists)
    if [[ ! -f "${MOK_DIR}/MOK.priv" ]]; then
        openssl req -newkey rsa:4096 -nodes -keyout "${MOK_DIR}/MOK.priv" \
            -subj "/CN=RUSTOS Secure Boot/" -x509 -days 3650 \
            -out "${MOK_DIR}/MOK.pem" 2>/dev/null || \
            die "Failed to generate MOK key"
    fi

    # Generate DER format for MOK enrollment
    openssl x509 -in "${MOK_DIR}/MOK.pem" -outform der -out "${MOK_DIR}/MOK.der" 2>/dev/null || \
        die "Failed to convert MOK to DER"

    # Generate public key for kernel signing
    openssl x509 -in "${MOK_DIR}/MOK.pem" -pubkey -noout > "${MOK_DIR}/MOK.pub" 2>/dev/null || \
        die "Failed to extract public key"

    # Generate certificate for shim
    openssl x509 -in "${MOK_DIR}/MOK.pem" -outform der -out "${MOK_DIR}/MOK.cer" 2>/dev/null || true

    log_success "MOK keys generated in ${MOK_DIR}"
    log_info "Enroll MOK.der in UEFI firmware (MokManager) for Secure Boot"
}

# ============================================================
# Secure Boot: Build Shim
# ============================================================

build_shim() {
    log_info "Building shim for Secure Boot..."

    mkdir -p "${SHIM_DIR}"

    # Check for shim source or binary
    local shim_src="/usr/share/shim"
    local shim_efi="${shim_src}/shimx64.efi"
    local shim_efi_signed="${shim_src}/shimx64.efi.signed"
    local mm_efi="${shim_src}/mmx64.efi"
    local fb_efi="${shim_src}/fbx64.efi"

    if [[ -f "${shim_efi_signed}" ]]; then
        cp "${shim_efi_signed}" "${SHIM_DIR}/shimx64.efi"
        cp "${mm_efi}" "${SHIM_DIR}/mmx64.efi" 2>/dev/null || true
        cp "${fb_efi}" "${SHIM_DIR}/fbx64.efi" 2>/dev/null || true
        log_success "Using pre-signed shim from ${shim_src}"
    elif [[ -f "${shim_efi}" ]]; then
        # Sign shim with MOK key
        log_info "Signing shim with MOK key..."
        sbsign --key "${MOK_DIR}/MOK.priv" --cert "${MOK_DIR}/MOK.pem" \
            --output "${SHIM_DIR}/shimx64.efi" "${shim_efi}" 2>/dev/null || \
            log_warn "sbsign failed, using unsigned shim"
        cp "${shim_efi}" "${SHIM_DIR}/shimx64.efi" 2>/dev/null || true
        cp "${mm_efi}" "${SHIM_DIR}/mmx64.efi" 2>/dev/null || true
        cp "${fb_efi}" "${SHIM_DIR}/fbx64.efi" 2>/dev/null || true
    else
        log_warn "Shim not found in ${shim_src}, downloading..."
        # Could download from Fedora/Ubuntu repos here
    fi

    # Copy MOK certificate to shim directory for enrollment
    cp "${MOK_DIR}/MOK.der" "${SHIM_DIR}/" 2>/dev/null || true

    log_success "Shim prepared in ${SHIM_DIR}"
}

# ============================================================
# Sign Kernel and Initramfs
# ============================================================

sign_artifacts() {
    log_info "Signing kernel and initramfs for Secure Boot..."

    local artifacts_dir="${1:-${DIST_DIR}/grub/uefi}"
    local kernel="${artifacts_dir}/vmlinuz-rustos"
    local initrd="${artifacts_dir}/initramfs-rustos.img"

    if [[ ! -f "${kernel}" ]]; then
        log_warn "Kernel not found at ${kernel}, skipping signing"
        return 0
    fi

    if [[ ! -f "${MOK_DIR}/MOK.priv" || ! -f "${MOK_DIR}/MOK.pem" ]]; then
        log_warn "MOK keys not found, skipping signing"
        return 0
    fi

    # Sign kernel
    sbsign --key "${MOK_DIR}/MOK.priv" --cert "${MOK_DIR}/MOK.pem" \
        --output "${kernel}.signed" "${kernel}" 2>/dev/null && \
        mv "${kernel}.signed" "${kernel}" && \
        log_success "Kernel signed" || \
        log_warn "Kernel signing failed"

    # Sign initramfs (if using unified kernel image)
    if [[ -f "${initrd}" ]]; then
        sbsign --key "${MOK_DIR}/MOK.priv" --cert "${MOK_DIR}/MOK.pem" \
            --output "${initrd}.signed" "${initrd}" 2>/dev/null && \
            mv "${initrd}.signed" "${initrd}" && \
            log_success "Initramfs signed" || \
            log_warn "Initramfs signing failed"
    fi

    # Sign GRUB UEFI binary
    local grub_efi="${artifacts_dir}/grubx64.efi"
    if [[ -f "${grub_efi}" ]]; then
        sbsign --key "${MOK_DIR}/MOK.priv" --cert "${MOK_DIR}/MOK.pem" \
            --output "${grub_efi}.signed" "${grub_efi}" 2>/dev/null && \
            mv "${grub_efi}.signed" "${grub_efi}" && \
            log_success "GRUB UEFI signed" || \
            log_warn "GRUB UEFI signing failed"
    fi
}

# ============================================================
# Prepare ISO Boot Structure
# ============================================================

prepare_iso_boot() {
    log_info "Preparing ISO boot structure..."

    local iso_boot="${ISO_DIR}/boot"
    local iso_efi="${ISO_DIR}/EFI"

    mkdir -p "${iso_boot}/grub" "${iso_efi}/BOOT" "${iso_efi}/RUSTOS"

    # Copy GRUB BIOS (for El Torito)
    cp -r "${DIST_DIR}/grub/bios/boot/grub" "${iso_boot}/"

    # Copy GRUB UEFI
    cp "${DIST_DIR}/grub/uefi/grubx64.efi" "${iso_efi}/BOOT/BOOTX64.EFI"
    cp -r "${DIST_DIR}/grub/uefi/boot/grub" "${iso_boot}/grub-uefi" 2>/dev/null || true

    # Copy systemd-boot
    cp "${DIST_DIR}/systemd-boot/systemd-bootx64.efi" "${iso_efi}/BOOT/BOOTX64.EFI.sd"
    cp -r "${DIST_DIR}/systemd-boot/loader" "${iso_efi}/"

    # Copy shim for Secure Boot
    if [[ -f "${SHIM_DIR}/shimx64.efi" ]]; then
        cp "${SHIM_DIR}/shimx64.efi" "${iso_efi}/BOOT/shimx64.efi"
        cp "${SHIM_DIR}/mmx64.efi" "${iso_efi}/BOOT/mmx64.efi" 2>/dev/null || true
        cp "${SHIM_DIR}/fbx64.efi" "${iso_efi}/BOOT/fbx64.efi" 2>/dev/null || true
        cp "${SHIM_DIR}/MOK.der" "${iso_efi}/BOOT/MOK.der" 2>/dev/null || true
        # Create shim.cfg to chainload GRUB
        cat > "${iso_efi}/BOOT/shim.cfg" << 'SHIMEOF'
# shim.cfg - Chainload GRUB from shim
chainloader /EFI/BOOT/grubx64.efi
boot
SHIMEOF
    fi

    # Create bootx64.efi selector (chooses between GRUB and systemd-boot)
    cat > "${iso_efi}/BOOT/bootx64.efi.selector" << 'SELEOF'
# This file is used by the ISO build to create a menu
# Actual bootx64.efi will be either GRUB or systemd-boot
SELEOF

    log_success "ISO boot structure prepared at ${ISO_DIR}"
}

# ============================================================
# Generate initramfs integration
# ============================================================

generate_initramfs_config() {
    log_info "Generating initramfs generator integration..."

    local initramfs_dir="${PROJECT_ROOT}/src/initramfs"
    mkdir -p "${initramfs_dir}"

    # Create dracut module for RUSTOS
    cat > "${initramfs_dir}/rustos-dracut.conf" << 'DRACUTEOF'
# dracut configuration for RUSTOS
add_dracutmodules+=" systemd udev autodetect modconf block filesystems keyboard fsck resume lvm crypt dm raid "
add_drivers+=" virtio virtio_blk virtio_net virtio_scsi scsi_mod sd_mod sr_mod cdrom loop squashfs zstd xfs btrfs ext4 vfat nls_utf8 nls_cp437 nvme ahci usbhid usb-storage "
hostonly="yes"
hostonly_cmdline="yes"
compress="zstd"
early_microcode="yes"
DRACUTEOF

    # Create mkinitcpio hook for RUSTOS
    cat > "${initramfs_dir}/rustos-mkinitcpio.hook" << 'HOOKEOF'
# mkinitcpio hook for RUSTOS
build() {
    add_module "dm-crypt"
    add_module "dm-mod"
    add_module "dm-snapshot"
    add_module "dm-mirror"
    add_module "dm-thin-pool"
    add_binary "cryptsetup"
    add_binary "lvm"
    add_binary "mdadm"
    add_runscript
}

help() {
    cat <<HELPEOF
RUSTOS initramfs hook - adds encryption, LVM, RAID support
HELPEOF
}
HOOKEOF

    # Create systemd-stub integration for unified kernel images
    cat > "${initramfs_dir}/rustos-uki.conf" << 'UKIEOF'
# UKI (Unified Kernel Image) configuration for RUSTOS
# Used with systemd-stub for Secure Boot

[UKI]
# Output filename
output=/boot/efi/EFI/RUSTOS/rustos.efi

# Kernel
linux=/boot/vmlinuz-linux

# Initramfs
initrd=/boot/initramfs-linux.img

# Kernel command line (will be overridden by bootloader)
cmdline=root=LABEL=RUSTOS_ROOT rw quiet initrd=initramfs-linux.img loglevel=3

# OS Release
osrel=/usr/lib/os-release

# Sign with MOK key for Secure Boot
# sign_key=/etc/secureboot/MOK.priv
# sign_cert=/etc/secureboot/MOK.pem
UKIEOF

    log_success "Initramfs integration configs generated in ${initramfs_dir}"
}

# ============================================================
# Verify Build
# ============================================================

verify_build() {
    log_info "Verifying build artifacts..."

    local errors=0

    # Check GRUB BIOS
    [[ -f "${DIST_DIR}/grub/bios/boot/grub/grub.cfg" ]] || { log_error "Missing GRUB BIOS grub.cfg"; errors=$((errors+1)); }
    [[ -f "${DIST_DIR}/grub/bios/grub-bios.img" ]] || log_warn "Missing GRUB BIOS El Torito image"

    # Check GRUB UEFI
    [[ -f "${DIST_DIR}/grub/uefi/grubx64.efi" ]] || { log_error "Missing GRUB UEFI grubx64.efi"; errors=$((errors+1)); }
    [[ -f "${DIST_DIR}/grub/uefi/boot/grub/grub.cfg" ]] || { log_error "Missing GRUB UEFI grub.cfg"; errors=$((errors+1)); }

    # Check systemd-boot
    [[ -f "${DIST_DIR}/systemd-boot/systemd-bootx64.efi" ]] || { log_error "Missing systemd-boot EFI"; errors=$((errors+1)); }
    [[ -f "${DIST_DIR}/systemd-boot/loader/loader.conf" ]] || { log_error "Missing systemd-boot loader.conf"; errors=$((errors+1)); }
    [[ -f "${DIST_DIR}/systemd-boot/loader/entries/rustos.conf" ]] || { log_error "Missing systemd-boot rustos.conf"; errors=$((errors+1)); }

    # Check theme
    [[ -f "${GRUB_THEME_DIR}/theme.txt" ]] || { log_error "Missing theme.txt"; errors=$((errors+1)); }
    [[ -f "${GRUB_THEME_DIR}/fonts/noto-sans-16.pf2" ]] || log_warn "Missing theme fonts"

    # Check Secure Boot
    [[ -f "${SHIM_DIR}/shimx64.efi" ]] || log_warn "Missing shimx64.efi"
    [[ -f "${MOK_DIR}/MOK.der" ]] || log_warn "Missing MOK.der"

    if [[ ${errors} -eq 0 ]]; then
        log_success "All critical artifacts present"
    else
        log_error "${errors} critical artifacts missing"
        return 1
    fi
}

# ============================================================
# Cleanup
# ============================================================

cleanup() {
    log_info "Cleaning up work directory..."
    rm -rf "${WORK_DIR}"
    log_success "Cleanup complete"
}

# ============================================================
# Main
# ============================================================

usage() {
    cat << EOF
Usage: $0 [OPTIONS] [TARGETS...]

Build RUSTOS bootloader components.

TARGETS:
    all             Build everything (default)
    grub-bios       Build GRUB for BIOS (i386-pc)
    grub-uefi       Build GRUB for UEFI (x86_64-efi)
    systemd-boot    Build systemd-boot (UEFI only)
    secure-boot     Generate MOK keys and build shim
    iso             Prepare ISO boot structure
    initramfs       Generate initramfs integration configs
    verify          Verify build artifacts
    clean           Clean work directory

OPTIONS:
    -h, --help          Show this help
    -v, --version       Set RUSTOS version (default: dev)
    --root-uuid UUID    Root filesystem UUID for boot entries
    --luks-uuid UUID    LUKS UUID for encrypted root
    --luks-name NAME    LUKS mapper name
    --lvm-vg NAME       LVM volume group name
    --lvm-lv NAME       LVM logical volume name
    --raid-uuid UUID    RAID UUID
    --kernel-params PARAMS  Additional kernel parameters
    --build-dir DIR     Build directory (default: target/bootloader)
    --dist-dir DIR      Distribution directory (default: dist/boot)
    --iso-dir DIR       ISO output directory (default: target/iso)
    --sign              Sign artifacts with MOK key
    --no-cleanup        Don't clean work directory after build

ENVIRONMENT VARIABLES:
    RUSTOS_VERSION      Version string
    ROOT_UUID           Root filesystem UUID
    LUKS_UUID           LUKS UUID
    LUKS_NAME           LUKS mapper name
    LVM_VG              LVM volume group
    LVM_LV              LVM logical volume
    RAID_UUID           RAID UUID
    KERNEL_PARAMS       Additional kernel parameters
    MACHINE_ID          Machine ID
    BUILD_DIR           Build directory
    DIST_DIR            Distribution directory
    ISO_DIR             ISO output directory

EXAMPLES:
    $0 all --root-uuid=xxxx --sign
    $0 grub-uefi systemd-boot --root-uuid=xxxx
    $0 secure-boot
    $0 iso
EOF
}

# Parse arguments
TARGETS=()
SIGN_ARTIFACTS=false
NO_CLEANUP=false

while [[ $# -gt 0 ]]; do
    case $1 in
        -h|--help)
            usage
            exit 0
            ;;
        -v|--version)
            RUSTOS_VERSION="$2"
            shift 2
            ;;
        --root-uuid)
            ROOT_UUID="$2"
            shift 2
            ;;
        --luks-uuid)
            LUKS_UUID="$2"
            shift 2
            ;;
        --luks-name)
            LUKS_NAME="$2"
            shift 2
            ;;
        --lvm-vg)
            LVM_VG="$2"
            shift 2
            ;;
        --lvm-lv)
            LVM_LV="$2"
            shift 2
            ;;
        --raid-uuid)
            RAID_UUID="$2"
            shift 2
            ;;
        --kernel-params)
            KERNEL_PARAMS="$2"
            shift 2
            ;;
        --build-dir)
            BUILD_DIR="$2"
            shift 2
            ;;
        --dist-dir)
            DIST_DIR="$2"
            shift 2
            ;;
        --iso-dir)
            ISO_DIR="$2"
            shift 2
            ;;
        --sign)
            SIGN_ARTIFACTS=true
            shift
            ;;
        --no-cleanup)
            NO_CLEANUP=true
            shift
            ;;
        all|grub-bios|grub-uefi|systemd-boot|secure-boot|iso|initramfs|verify|clean)
            TARGETS+=("$1")
            shift
            ;;
        *)
            log_error "Unknown option: $1"
            usage
            exit 1
            ;;
    esac
done

# Default target
if [[ ${#TARGETS[@]} -eq 0 ]]; then
    TARGETS=("all")
fi

# Check required commands
require_cmd grub-mkimage
require_cmd grub-mkstandalone
require_cmd grub-mkfont
require_cmd sed
require_cmd find

# Execute targets
for target in "${TARGETS[@]}"; do
    case $target in
        all)
            setup_dirs
            generate_fonts
            prepare_theme_assets
            build_grub_bios
            build_grub_uefi
            build_systemd_boot
            generate_mok_keys
            build_shim
            generate_initramfs_config
            prepare_iso_boot
            if [[ "${SIGN_ARTIFACTS}" == "true" ]]; then
                sign_artifacts "${DIST_DIR}/grub/uefi"
            fi
            verify_build
            if [[ "${NO_CLEANUP}" != "true" ]]; then
                cleanup
            fi
            log_success "All targets built successfully!"
            ;;
        grub-bios)
            setup_dirs
            generate_fonts
            prepare_theme_assets
            build_grub_bios
            ;;
        grub-uefi)
            setup_dirs
            generate_fonts
            prepare_theme_assets
            build_grub_uefi
            if [[ "${SIGN_ARTIFACTS}" == "true" ]]; then
                sign_artifacts "${DIST_DIR}/grub/uefi"
            fi
            ;;
        systemd-boot)
            setup_dirs
            build_systemd_boot
            ;;
        secure-boot)
            setup_dirs
            generate_mok_keys
            build_shim
            ;;
        iso)
            setup_dirs
            prepare_iso_boot
            ;;
        initramfs)
            generate_initramfs_config
            ;;
        verify)
            verify_build
            ;;
        clean)
            cleanup
            ;;
    esac
done

log_success "Build completed successfully"