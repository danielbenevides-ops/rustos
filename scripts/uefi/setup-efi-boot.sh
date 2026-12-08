#!/usr/bin/env bash
#
# Set up EFI boot entry: BOOTX64.EFI in /EFI/BOOT/
# Creates the standard UEFI fallback bootloader path
#

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$(dirname "$(dirname "$SCRIPT_DIR")")")"
DIST_DIR="${DIST_DIR:-${PROJECT_ROOT}/dist/boot/grub/uefi}"
ESP_MOUNT="${ESP_MOUNT:-/boot/efi}"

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

setup_efi_directory_structure() {
    log_info "Setting up EFI directory structure..."

    # Standard UEFI paths
    mkdir -p "${DIST_DIR}/EFI/BOOT"
    mkdir -p "${DIST_DIR}/EFI/RUSTOS"

    log_success "EFI directories created"
}

install_bootx64_efi() {
    log_info "Installing BOOTX64.EFI..."

    local source_efi="${DIST_DIR}/grubx64.efi"
    local target_efi="${DIST_DIR}/EFI/BOOT/BOOTX64.EFI"

    if [[ ! -f "${source_efi}" ]]; then
        die "Source EFI not found: ${source_efi}. Run build-grub-efi.sh first."
    fi

    cp "${source_efi}" "${target_efi}"
    cp "${source_efi}" "${DIST_DIR}/EFI/BOOT/grubx64.efi"

    # Also copy to RUSTOS directory for reference
    cp "${source_efi}" "${DIST_DIR}/EFI/RUSTOS/grubx64.efi"

    log_success "BOOTX64.EFI installed at ${target_efi}"
}

install_shim_for_secure_boot() {
    log_info "Installing shim for Secure Boot..."

    local shim_dir="${PROJECT_ROOT}/target/bootloader/shim"
    local shim_efi="${shim_dir}/shimx64.efi"
    local mm_efi="${shim_dir}/mmx64.efi"
    local fb_efi="${shim_dir}/fbx64.efi"
    local mok_der="${shim_dir}/MOK.der"

    if [[ -f "${shim_efi}" ]]; then
        cp "${shim_efi}" "${DIST_DIR}/EFI/BOOT/shimx64.efi"
        log_success "shimx64.efi installed"
    else
        log_warn "shimx64.efi not found at ${shim_efi}. Run secure-boot-setup.sh first."
    fi

    if [[ -f "${mm_efi}" ]]; then
        cp "${mm_efi}" "${DIST_DIR}/EFI/BOOT/mmx64.efi"
        log_success "mmx64.efi (MokManager) installed"
    fi

    if [[ -f "${fb_efi}" ]]; then
        cp "${fb_efi}" "${DIST_DIR}/EFI/BOOT/fbx64.efi"
        log_success "fbx64.efi (fallback) installed"
    fi

    if [[ -f "${mok_der}" ]]; then
        cp "${mok_der}" "${DIST_DIR}/EFI/BOOT/MOK.der"
        log_success "MOK.der installed for enrollment"
    fi

    # Create shim.cfg to chainload GRUB
    cat > "${DIST_DIR}/EFI/BOOT/shim.cfg" << 'SHIMEOF'
# shim.cfg - Chainload GRUB from shim for Secure Boot
# This file is read by shimx64.efi at boot

# Chainload GRUB
chainloader /EFI/BOOT/grubx64.efi
boot
SHIMEOF

    log_success "shim.cfg created"
}

install_systemd_boot() {
    log_info "Installing systemd-boot (alternative)..."

    local systemd_boot="${PROJECT_ROOT}/dist/boot/systemd-boot/systemd-bootx64.efi"

    if [[ -f "${systemd_boot}" ]]; then
        cp "${systemd_boot}" "${DIST_DIR}/EFI/BOOT/BOOTX64.EFI.sd"
        log_success "systemd-boot installed as BOOTX64.EFI.sd"
    else
        log_warn "systemd-boot not found. Run build-systemd-boot.sh first."
    fi
}

create_efi_shell_scripts() {
    log_info "Creating EFI shell helper scripts..."

    # Startup.nsh for automatic boot
    cat > "${DIST_DIR}/EFI/BOOT/startup.nsh" << 'NSEOF'
@echo off
echo Starting RUSTOS...
fs0:
cd \EFI\BOOT
grubx64.efi
NSEOF

    # Manual boot script
    cat > "${DIST_DIR}/EFI/BOOT/boot-rustos.nsh" << 'NSEOF'
@echo off
echo RUSTOS Manual Boot
echo ==================
echo.
echo Options:
echo  1. Boot RUSTOS (GRUB)
echo  2. Boot RUSTOS (systemd-boot)
echo  3. UEFI Firmware Settings
echo  4. EFI Shell
echo.
set /p choice="Select option [1-4]: "
if "%choice%"=="1" (
    fs0:
    cd \EFI\BOOT
    grubx64.efi
) else if "%choice%"=="2" (
    fs0:
    cd \EFI\BOOT
    BOOTX64.EFI.sd
) else if "%choice%"=="3" (
    fwsetup
) else if "%choice%"=="4" (
    exit
)
NSEOF

    log_success "EFI shell scripts created"
}

deploy_to_esp() {
    log_info "Deploying to ESP (EFI System Partition)..."

    if [[ ! -d "${ESP_MOUNT}" ]]; then
        log_warn "ESP not mounted at ${ESP_MOUNT}. Skipping deployment."
        log_info "Mount ESP with: mount /dev/<esp-partition> ${ESP_MOUNT}"
        return 0
    fi

    if [[ ! -w "${ESP_MOUNT}" ]]; then
        log_warn "ESP not writable. Skipping deployment (need root)."
        return 0
    fi

    # Deploy EFI structure
    mkdir -p "${ESP_MOUNT}/EFI/BOOT"
    mkdir -p "${ESP_MOUNT}/EFI/RUSTOS"

    cp "${DIST_DIR}/EFI/BOOT/BOOTX64.EFI" "${ESP_MOUNT}/EFI/BOOT/"
    cp "${DIST_DIR}/EFI/BOOT/grubx64.efi" "${ESP_MOUNT}/EFI/BOOT/"

    if [[ -f "${DIST_DIR}/EFI/BOOT/shimx64.efi" ]]; then
        cp "${DIST_DIR}/EFI/BOOT/shimx64.efi" "${ESP_MOUNT}/EFI/BOOT/"
        cp "${DIST_DIR}/EFI/BOOT/mmx64.efi" "${ESP_MOUNT}/EFI/BOOT/" 2>/dev/null || true
        cp "${DIST_DIR}/EFI/BOOT/fbx64.efi" "${ESP_MOUNT}/EFI/BOOT/" 2>/dev/null || true
        cp "${DIST_DIR}/EFI/BOOT/shim.cfg" "${ESP_MOUNT}/EFI/BOOT/" 2>/dev/null || true
        cp "${DIST_DIR}/EFI/BOOT/MOK.der" "${ESP_MOUNT}/EFI/BOOT/" 2>/dev/null || true
    fi

    if [[ -f "${DIST_DIR}/EFI/BOOT/BOOTX64.EFI.sd" ]]; then
        cp "${DIST_DIR}/EFI/BOOT/BOOTX64.EFI.sd" "${ESP_MOUNT}/EFI/BOOT/"
    fi

    # Copy GRUB config and themes
    mkdir -p "${ESP_MOUNT}/boot/grub"
    cp -r "${DIST_DIR}/modular/boot/grub/"* "${ESP_MOUNT}/boot/grub/" 2>/dev/null || true

    log_success "Deployed to ESP: ${ESP_MOUNT}"
}

verify_installation() {
    log_info "Verifying EFI boot installation..."

    local errors=0

    [[ -f "${DIST_DIR}/EFI/BOOT/BOOTX64.EFI" ]] || { log_error "Missing BOOTX64.EFI"; errors=$((errors+1)); }
    [[ -f "${DIST_DIR}/EFI/BOOT/grubx64.efi" ]] || { log_error "Missing grubx64.efi"; errors=$((errors+1)); }
    [[ -f "${DIST_DIR}/EFI/BOOT/startup.nsh" ]] || log_warn "Missing startup.nsh"

    if [[ -f "${DIST_DIR}/EFI/BOOT/shimx64.efi" ]]; then
        log_success "Secure Boot shim present"
    else
        log_warn "Secure Boot shim not present (run secure-boot-setup.sh)"
    fi

    if [[ ${errors} -eq 0 ]]; then
        log_success "EFI boot installation verified"
    else
        log_error "${errors} critical files missing"
        return 1
    fi
}

main() {
    log_info "Setting up EFI boot entry (BOOTX64.EFI)..."

    require_cmd cp
    require_cmd mkdir

    setup_efi_directory_structure
    install_bootx64_efi
    install_shim_for_secure_boot
    install_systemd_boot
    create_efi_shell_scripts
    deploy_to_esp
    verify_installation

    log_success "EFI boot entry setup complete!"
    echo "Output directory: ${DIST_DIR}/EFI/BOOT"
    echo "  - BOOTX64.EFI (standard UEFI fallback)"
    echo "  - grubx64.efi (GRUB direct)"
    echo "  - shimx64.efi (Secure Boot, if available)"
    echo "  - mmx64.efi (MokManager, if available)"
    echo "  - shim.cfg (chainload config)"
    echo "  - MOK.der (for enrollment)"
    echo "  - startup.nsh (auto-boot script)"
    echo ""
    echo "To deploy to ESP: ESP_MOUNT=/boot/efi $0"
}

main "$@"