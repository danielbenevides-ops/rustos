#!/usr/bin/env bash
#
# Dual-boot detection: os-prober for Windows/Linux
# Generates GRUB menu entries for detected operating systems
#

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$(dirname "$(dirname "$SCRIPT_DIR")")")"
OUTPUT_DIR="${OUTPUT_DIR:-${PROJECT_ROOT}/target/bootloader/grub-uefi/boot/grub}"
GRUB_CUSTOM="${OUTPUT_DIR}/custom.cfg"
OS_PROBER_RESULTS="${OUTPUT_DIR}/os-prober.results"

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

check_os_prober() {
    log_info "Checking os-prober availability..."

    if ! command -v os-prober >/dev/null 2>&1; then
        log_warn "os-prober not installed"
        log_info "Install: sudo apt install os-prober / sudo dnf install os-prober / sudo pacman -S os-prober"
        return 1
    fi

    # Check if os-prober can run (needs root for some detections)
    if [[ $EUID -ne 0 ]]; then
        log_warn "os-prober works best with root privileges"
        log_info "Run with sudo for complete detection"
    fi

    log_success "os-prober available"
    return 0
}

run_os_prober() {
    log_info "Running os-prober to detect other OSes..."

    local output=""
    local errors=0

    # Run os-prober
    if [[ $EUID -eq 0 ]]; then
        output=$(os-prober 2>&1) || errors=$?
    else
        output=$(sudo os-prober 2>&1) || errors=$?
    fi

    if [[ ${errors} -ne 0 && ${errors} -ne 1 ]]; then
        # os-prober returns 1 when no OSes found, which is OK
        log_warn "os-prober exited with code ${errors}"
    fi

    echo "${output}" > "${OS_PROBER_RESULTS}"

    if [[ -z "${output}" ]]; then
        log_info "No other operating systems detected"
        return 0
    fi

    log_success "os-prober completed"
    echo "${output}"
    return 0
}

parse_os_prober() {
    log_info "Parsing os-prober results..."

    if [[ ! -f "${OS_PROBER_RESULTS}" ]]; then
        log_warn "No os-prober results file"
        return 1
    fi

    local results=$(cat "${OS_PROBER_RESULTS}")

    if [[ -z "${results}" ]]; then
        log_info "No OSes detected"
        return 0
    fi

    # Parse each line: /dev/sda1:Windows 10:Windows:chain
    while IFS=: read -r device label type rest; do
        log_info "Detected: ${label} (${type}) on ${device}"

        case "${type}" in
            Windows)
                generate_windows_entry "${device}" "${label}"
                ;;
            Linux)
                generate_linux_entry "${device}" "${label}" "${rest}"
                ;;
            *)
                log_warn "Unknown OS type: ${type}"
                ;;
        esac
    done <<< "${results}"
}

generate_windows_entry() {
    local device="$1"
    local label="$2"

    log_info "Generating GRUB entry for Windows: ${label}"

    # Find EFI system partition for Windows
    local esp_device=""
    local esp_uuid=""

    # Get partition UUID
    esp_uuid=$(blkid -s UUID -o value "${device}" 2>/dev/null || true)

    # Get parent disk for EFI partition detection
    local parent_disk=$(lsblk -no PKNAME "${device}" 2>/dev/null | head -1 || true)

    if [[ -n "${parent_disk}" ]]; then
        # Find EFI partition on same disk
        local efi_part=$(lsblk -ln -o NAME,PARTTYPE "/dev/${parent_disk}" | \
            grep "c12a7328-f81f-11d2-ba4b-00a0c93ec93b" | head -1 | awk '{print $1}' || true)

        if [[ -n "${efi_part}" ]]; then
            esp_device="/dev/${efi_part}"
            esp_uuid=$(blkid -s UUID -o value "${esp_device}" 2>/dev/null || true)
        fi
    fi

    # Generate entry
    cat >> "${GRUB_CUSTOM}" << ENTROY

# Windows entry detected by os-prober
menuentry "${label}" --id osprober-windows-${device##*/} --class windows --class os {
    insmod part_gpt
    insmod part_msdos
    insmod fat
    insmod chain
    insmod search_fs_uuid
ENTROY

    if [[ -n "${esp_uuid}" ]]; then
        cat >> "${GRUB_CUSTOM}" << ENTROY
    search --fs-uuid --no-floppy --set=root ${esp_uuid}
ENTROY
    else
        cat >> "${GRUB_CUSTOM}" << ENTROY
    # ESP UUID not found, fallback to chainloading
    # set root=(hd0,gpt1)
ENTROY
    fi

    cat >> "${GRUB_CUSTOM}" << ENTROY
    chainloader /EFI/Microsoft/Boot/bootmgfw.efi
}
ENTROY

    log_success "Windows entry generated"
}

generate_linux_entry() {
    local device="$1"
    local label="$2"
    local extra="$3"

    log_info "Generating GRUB entry for Linux: ${label}"

    # Get filesystem UUID
    local fs_uuid=$(blkid -s UUID -o value "${device}" 2>/dev/null || true)

    # Try to find kernel and initramfs
    local kernel_path=""
    local initrd_path=""

    # Mount temporarily to check
    local mount_point="/mnt/osprobe-${device##*/}"
    mkdir -p "${mount_point}"

    if mount "${device}" "${mount_point}" 2>/dev/null; then
        # Look for kernels
        for k in "${mount_point}/boot/vmlinuz-"* "${mount_point}/vmlinuz-"*; do
            [[ -f "${k}" ]] && kernel_path="${k#${mount_point}}" && break
        done

        # Look for initramfs
        for i in "${mount_point}/boot/initramfs-"* "${mount_point}/boot/initrd-"* "${mount_point}/initramfs-"* "${mount_point}/initrd-"*; do
            [[ -f "${i}" ]] && initrd_path="${i#${mount_point}}" && break
        done

        umount "${mount_point}" 2>/dev/null || true
    fi

    rmdir "${mount_point}" 2>/dev/null || true

    # Generate entry
    cat >> "${GRUB_CUSTOM}" << ENTROY

# Linux entry detected by os-prober
menuentry "${label}" --id osprober-linux-${device##*/} --class gnu-linux --class gnu --class os {
    insmod part_gpt
    insmod part_msdos
    insmod ext2
ENTROY

    if [[ -n "${fs_uuid}" ]]; then
        cat >> "${GRUB_CUSTOM}" << ENTROY
    search --fs-uuid --no-floppy --set=root ${fs_uuid}
ENTROY
    else
        cat >> "${GRUB_CUSTOM}" << ENTROY
    # UUID not found, set root manually
    # set root=(hd0,gpt2)
ENTROY
    fi

    if [[ -n "${kernel_path}" ]]; then
        cat >> "${GRUB_CUSTOM}" << ENTROY
    linux ${kernel_path} root=UUID=${fs_uuid} rw quiet
ENTROY
    else
        cat >> "${GRUB_CUSTOM}" << ENTROY
    linux /boot/vmlinuz root=UUID=${fs_uuid} rw quiet
ENTROY
    fi

    if [[ -n "${initrd_path}" ]]; then
        cat >> "${GRUB_CUSTOM}" << ENTROY
    initrd ${initrd_path}
}
ENTROY
    else
        cat >> "${GRUB_CUSTOM}" << ENTROY
    initrd /boot/initramfs.img
}
ENTROY
    fi

    log_success "Linux entry generated"
}

generate_custom_cfg() {
    log_info "Generating custom.cfg for GRUB..."

    mkdir -p "${OUTPUT_DIR}"

    # Header
    cat > "${GRUB_CUSTOM}" << 'CUSTOMEOF'
#
# Custom GRUB entries - Auto-generated by dual-boot-detect.sh
# DO NOT EDIT MANUALLY - changes will be overwritten
#
# This file is sourced by grub.cfg if present
#

CUSTOMEOF

    # Run os-prober and parse results
    run_os_prober
    parse_os_prober

    # Add manual entries for common configurations
    add_manual_entries

    log_success "custom.cfg generated at ${GRUB_CUSTOM}"
}

add_manual_entries() {
    log_info "Adding manual dual-boot entries..."

    cat >> "${GRUB_CUSTOM}" << 'MANUALEOF'

# ============================================================
# Manual Dual-Boot Entries (add your own below)
# ============================================================

# Example: Windows 10/11 on separate disk
# menuentry "Windows 10" --id windows-manual --class windows --class os {
#     insmod part_gpt
#     insmod fat
#     insmod chain
#     insmod search_fs_uuid
#     search --fs-uuid --no-floppy --set=root XXXX-XXXX  # ESP UUID
#     chainloader /EFI/Microsoft/Boot/bootmgfw.efi
# }

# Example: Ubuntu on separate partition
# menuentry "Ubuntu" --id ubuntu-manual --class gnu-linux --class gnu --class os {
#     insmod part_gpt
#     insmod ext2
#     search --fs-uuid --no-floppy --set=root XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX
#     linux /boot/vmlinuz root=UUID=XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX rw quiet
#     initrd /boot/initrd.img
# }

# Example: Arch Linux
# menuentry "Arch Linux" --id arch-manual --class gnu-linux --class gnu --class os {
#     insmod part_gpt
#     insmod ext2
#     search --fs-uuid --no-floppy --set=root XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX
#     linux /boot/vmlinuz-linux root=UUID=XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX rw quiet
#     initrd /boot/initramfs-linux.img
# }

# Example: Fedora
# menuentry "Fedora Linux" --id fedora-manual --class gnu-linux --class gnu --class os {
#     insmod part_gpt
#     insmod ext2
#     search --fs-uuid --no-floppy --set=root XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX
#     linux /boot/vmlinuz root=UUID=XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX rw quiet
#     initrd /boot/initramfs.img
# }

# Example: chainload another GRUB
# menuentry "Chainload GRUB on /dev/sdb" --id chainload-sdb {
#     insmod part_gpt
#     insmod chain
#     set root=(hd1,gpt1)
#     chainloader +1
# }

MANUALEOF
}

update_grub_config() {
    log_info "Updating main GRUB config to include custom.cfg..."

    local grub_cfg="${OUTPUT_DIR}/grub.cfg"

    if [[ ! -f "${grub_cfg}" ]]; then
        log_warn "Main grub.cfg not found at ${grub_cfg}"
        return 1
    fi

    # Check if custom.cfg inclusion already exists
    if grep -q "custom.cfg" "${grub_cfg}"; then
        log_info "custom.cfg inclusion already present in grub.cfg"
    else
        # Add inclusion at end of file
        cat >> "${grub_cfg}" << 'INCLUDEEOF'

# ============================================================
# Include custom.cfg for dual-boot entries
# ============================================================
if [ -f $prefix/custom.cfg ]; then
    source $prefix/custom.cfg
fi
INCLUDEEOF

        log_success "Added custom.cfg inclusion to grub.cfg"
    fi
}

list_detected_os() {
    log_info "Listing detected operating systems..."

    if [[ ! -f "${OS_PROBER_RESULTS}" ]]; then
        run_os_prober
    fi

    local results=$(cat "${OS_PROBER_RESULTS}" 2>/dev/null || echo "")

    if [[ -z "${results}" ]]; then
        echo "No other operating systems detected"
        return 0
    fi

    echo "Detected OSes:"
    echo "${results}" | while IFS=: read -r device label type rest; do
        echo "  ${label} (${type}) on ${device}"
    done
}

verify_detection() {
    log_info "Verifying dual-boot detection..."

    if [[ ! -f "${GRUB_CUSTOM}" ]]; then
        log_warn "custom.cfg not generated yet"
        return 1
    fi

    local windows_entries=$(grep -c "class windows" "${GRUB_CUSTOM}" || true)
    local linux_entries=$(grep -c "class gnu-linux" "${GRUB_CUSTOM}" || true)

    log_info "Windows entries: ${windows_entries}"
    log_info "Linux entries: ${linux_entries}"

    if [[ ${windows_entries} -eq 0 && ${linux_entries} -eq 0 ]]; then
        log_warn "No dual-boot entries generated"
        return 1
    fi

    log_success "Dual-boot detection verified"
    return 0
}

main() {
    local action="${1:-all}"

    case "${action}" in
        --probe)
            check_os_prober
            run_os_prober
            ;;
        --parse)
            parse_os_prober
            ;;
        --generate)
            generate_custom_cfg
            update_grub_config
            ;;
        --list)
            list_detected_os
            ;;
        --update-grub)
            update_grub_config
            ;;
        --verify)
            verify_detection
            ;;
        --manual)
            add_manual_entries
            ;;
        all)
            check_os_prober
            generate_custom_cfg
            update_grub_config
            verify_detection
            log_success "Dual-boot detection complete!"
            echo "Generated: ${GRUB_CUSTOM}"
            echo "Run 'grub-mkconfig -o /boot/grub/grub.cfg' to regenerate main config"
            ;;
        *)
            cat << EOF
Usage: $0 [ACTION]

Dual-boot detection for RUSTOS using os-prober

ACTIONS:
    all            Run full detection and generate custom.cfg (default)
    --probe        Run os-prober only
    --parse        Parse existing os-prober results
    --generate     Generate custom.cfg from results
    --list         List detected operating systems
    --update-grub  Add custom.cfg inclusion to main grub.cfg
    --verify       Verify detection results
    --manual       Show manual entry templates

ENVIRONMENT:
    OUTPUT_DIR       Output directory (default: target/bootloader/grub-uefi/boot/grub)
    GRUB_CUSTOM      Custom config path (default: OUTPUT_DIR/custom.cfg)

EXAMPLES:
    $0                                    # Full detection
    sudo $0                               # Full detection with root (better results)
    $0 --list                             # List detected OSes
    $0 --verify                           # Verify generated entries

NOTES:
    - os-prober requires root for complete detection (mounts partitions)
    - Run after installing RUSTOS and other OSes
    - Generated entries appear in GRUB "Other Operating Systems" submenu
    - Manual entries can be added to custom.cfg directly
EOF
            exit 1
            ;;
    esac
}

main "$@"