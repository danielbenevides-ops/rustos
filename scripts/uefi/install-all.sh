#!/usr/bin/env bash
#
# Master script: Install complete UEFI boot for RUSTOS
# Runs all UEFI boot setup scripts in order
#

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$(dirname "$(dirname "$SCRIPT_DIR")")")"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_step() { echo -e "${CYAN}[STEP]${NC} $*"; }
die() { log_error "$*"; exit 1; }

run_script() {
    local script="$1"
    shift
    local args="$@"

    log_step "Running: ${script} ${args}"

    if [[ ! -f "${SCRIPT_DIR}/${script}" ]]; then
        log_error "Script not found: ${SCRIPT_DIR}/${script}"
        return 1
    fi

    if ! bash "${SCRIPT_DIR}/${script}" ${args}; then
        log_error "Script failed: ${script}"
        return 1
    fi

    log_success "Completed: ${script}"
    return 0
}

check_root() {
    if [[ $EUID -ne 0 ]]; then
        log_warn "Not running as root. Some operations may fail."
        log_info "Re-run with sudo for full functionality."
    fi
}

print_banner() {
    cat << 'BANNER'
╔═══════════════════════════════════════════════════════════════════════╗
║                  RUSTOS UEFI Boot Installation                        ║
║                                                                       ║
║  This script sets up complete UEFI boot support including:           ║
║  • GRUB EFI binary (x86_64-efi) with all required modules            ║
║  • GRUB configuration with UEFI entries                              ║
║  • EFI boot entry (BOOTX64.EFI in /EFI/BOOT/)                        ║
║  • Secure Boot (shim + MOK enrollment)                               ║
║  • Serial console (ttyS0,115200 + tty0)                              ║
║  • Kernel parameters (root=LABEL=RUSTOS_ROOT rw quiet initrd=...)    ║
║  • Minimal text mode GRUB theme (yamiwall)                           ║
║  • UEFI boot variables (efibootmgr)                                  ║
║  • OVMF/QEMU testing                                                 ║
║  • Fallback BIOS (grub-mkrescue i386-pc)                             ║
║  • Dual-boot detection (os-prober)                                   ║
╚═══════════════════════════════════════════════════════════════════════╝
BANNER
}

main() {
    local mode="${1:-full}"
    local skip_steps="${2:-}"

    print_banner
    check_root

    case "${mode}" in
        full)
            log_info "Starting full UEFI boot installation..."

            # Step 1: Build GRUB EFI binary
            run_script "build-grub-efi.sh" || die "GRUB EFI build failed"

            # Step 2: Create GRUB configuration
            run_script "create-grub-config.sh" || die "GRUB config creation failed"

            # Step 3: Set up EFI boot entry (BOOTX64.EFI)
            run_script "setup-efi-boot.sh" || die "EFI boot entry setup failed"

            # Step 4: Secure Boot setup
            run_script "secure-boot-setup.sh" all || die "Secure Boot setup failed"

            # Step 5: Add UEFI boot entries with efibootmgr
            run_script "add-efi-boot-entry.sh" all || die "UEFI boot entry creation failed"

            # Step 6: Dual-boot detection
            run_script "dual-boot-detect.sh" all || log_warn "Dual-boot detection had issues (non-fatal)"

            # Step 7: Build fallback BIOS
            run_script "fallback-bios.sh" all || die "Fallback BIOS build failed"

            log_success "═══════════════════════════════════════════════════════════════"
            log_success "  RUSTOS UEFI Boot Installation Complete!"
            log_success "═══════════════════════════════════════════════════════════════"
            echo
            log_info "Summary of created artifacts:"
            echo "  GRUB UEFI:        ${PROJECT_ROOT}/dist/boot/grub/uefi/grubx64.efi"
            echo "  BOOTX64.EFI:      ${PROJECT_ROOT}/dist/boot/grub/uefi/EFI/BOOT/BOOTX64.EFI"
            echo "  GRUB Config:      ${PROJECT_ROOT}/dist/boot/grub/uefi/boot/grub/grub.cfg"
            echo "  Secure Boot:      ${PROJECT_ROOT}/dist/boot/grub/uefi/EFI/BOOT/shimx64.efi"
            echo "  BIOS Fallback:    ${PROJECT_ROOT}/target/iso/rustos-bios.iso"
            echo "  Hybrid ISO:       ${PROJECT_ROOT}/target/iso/rustos-hybrid.iso"
            echo
            log_info "Next steps:"
            echo "  1. Deploy to ESP: sudo ESP_MOUNT=/boot/efi ${SCRIPT_DIR}/setup-efi-boot.sh"
            echo "  2. Enroll MOK:    sudo ${SCRIPT_DIR}/secure-boot-setup.sh --enroll-mok"
            echo "  3. Test with QEMU: ${SCRIPT_DIR}/test-ovmf.sh basic"
            echo "  4. Test Secure Boot: ${SCRIPT_DIR}/test-ovmf.sh secure"
            ;;
        minimal)
            log_info "Starting minimal UEFI boot installation..."

            run_script "build-grub-efi.sh" || die "GRUB EFI build failed"
            run_script "create-grub-config.sh" || die "GRUB config creation failed"
            run_script "setup-efi-boot.sh" || die "EFI boot entry setup failed"

            log_success "Minimal UEFI boot installation complete!"
            ;;
        secure-boot)
            log_info "Setting up Secure Boot only..."
            run_script "secure-boot-setup.sh" all || die "Secure Boot setup failed"
            ;;
        test)
            log_info "Running OVMF/QEMU test..."
            run_script "test-ovmf.sh" "${2:-basic}" || die "Test failed"
            ;;
        bios)
            log_info "Building fallback BIOS only..."
            run_script "fallback-bios.sh" all || die "BIOS build failed"
            ;;
        dual-boot)
            log_info "Running dual-boot detection..."
            run_script "dual-boot-detect.sh" all || die "Dual-boot detection failed"
            ;;
        deploy)
            log_info "Deploying to ESP..."
            ESP_MOUNT="${ESP_MOUNT:-/boot/efi}" run_script "setup-efi-boot.sh" || die "Deployment failed"
            ;;
        enroll-mok)
            log_info "Enrolling MOK..."
            run_script "secure-boot-setup.sh" --enroll-mok || die "MOK enrollment failed"
            ;;
        verify-mok)
            log_info "Verifying MOK enrollment..."
            run_script "secure-boot-setup.sh" --verify-mok || die "MOK verification failed"
            ;;
        clean)
            log_info "Cleaning build artifacts..."
            rm -rf "${PROJECT_ROOT}/target/bootloader"
            rm -rf "${PROJECT_ROOT}/dist/boot"
            rm -rf "${PROJECT_ROOT}/target/iso"
            log_success "Clean complete"
            ;;
        *)
            cat << EOF
Usage: $0 [MODE] [ARGS]

RUSTOS UEFI Boot Installation Master Script

MODES:
    full            Complete installation (default)
    minimal         GRUB EFI + config + BOOTX64.EFI only
    secure-boot     Secure Boot setup only (shim + MOK)
    test            Run OVMF/QEMU test (arg: basic|secure|headless)
    bios            Build fallback BIOS (i386-pc) only
    dual-boot       Run os-prober dual-boot detection
    deploy          Deploy to ESP (set ESP_MOUNT=/boot/efi)
    enroll-mok      Enroll MOK in firmware (requires reboot)
    verify-mok      Verify MOK enrollment status
    clean           Remove all build artifacts

EXAMPLES:
    $0                          # Full installation
    $0 minimal                  # Minimal (no Secure Boot, no BIOS)
    $0 secure-boot              # Secure Boot only
    $0 test basic               # Test basic UEFI boot
    $0 test secure              # Test Secure Boot
    $0 test headless            # Headless test (CI)
    $0 bios                     # Build BIOS fallback
    $0 dual-boot                # Detect other OSes
    ESP_MOUNT=/boot/efi $0 deploy  # Deploy to ESP
    sudo $0 enroll-mok          # Enroll MOK (needs root)
    $0 verify-mok               # Check MOK status
    $0 clean                    # Clean everything

ENVIRONMENT:
    PROJECT_ROOT    Project root (auto-detected)
    ESP_MOUNT       ESP mount point for deployment
    DIST_DIR        Distribution directory
    BUILD_DIR       Build directory
    WORK_DIR        Work directory

PREREQUISITES:
    - grub-mkimage, grub-mkstandalone, grub-mkrescue, grub-mkfont
    - efibootmgr, os-prober, mokutil, sbsign
    - qemu-system-x86_64, ovmf (for testing)
    - xorriso (for hybrid ISO)
    - Root privileges for efibootmgr, mokutil, os-prober
EOF
            exit 1
            ;;
    esac
}

main "$@"