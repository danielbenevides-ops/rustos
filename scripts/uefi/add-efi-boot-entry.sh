#!/usr/bin/env bash
#
# Add UEFI boot entry using efibootmgr for RUSTOS
# Creates boot entries for GRUB, shim, and fallback
#

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$(dirname "$(dirname "$SCRIPT_DIR")")")"
ESP_DEVICE="${ESP_DEVICE:-}"
ESP_PARTITION="${ESP_PARTITION:-1}"  # Partition number on disk
DISK_DEVICE="${DISK_DEVICE:-}"
BOOT_LABEL="${BOOT_LABEL:-RUSTOS}"
LOADER_PATH="${LOADER_PATH:-\\EFI\\BOOT\\grubx64.efi}"  # Default to GRUB
EFI_VARS_DIR="/sys/firmware/efi/efivars"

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

check_prerequisites() {
    log_info "Checking prerequisites..."

    if [[ ! -d /sys/firmware/efi ]]; then
        die "System not booted in UEFI mode. efibootmgr requires UEFI."
    fi

    require_cmd efibootmgr
    require_cmd lsblk
    require_cmd findmnt

    log_success "Prerequisites OK"
}

detect_esp() {
    log_info "Detecting EFI System Partition (ESP)..."

    # If ESP_DEVICE not provided, try to detect
    if [[ -z "${ESP_DEVICE}" ]]; then
        # Find ESP via findmnt
        local esp_mount=$(findmnt -n -t vfat -T /boot/efi 2>/dev/null | awk '{print $2}' || true)

        if [[ -n "${esp_mount}" ]]; then
            ESP_DEVICE=$(lsblk -no PKNAME "${esp_mount}" 2>/dev/null | head -1 || true)
            ESP_PARTITION=$(lsblk -no PARTN "${esp_mount}" 2>/dev/null | head -1 || true)
            log_info "Detected ESP: ${esp_mount} on ${ESP_DEVICE}p${ESP_PARTITION}"
        else
            # Try to find any ESP partition
            local esp_parts=$(lsblk -ln -o NAME,PARTTYPE,MOUNTPOINT | grep -i "c12a7328-f81f-11d2-ba4b-00a0c93ec93b" | head -1 || true)
            if [[ -n "${esp_parts}" ]]; then
                local part_name=$(echo "${esp_parts}" | awk '{print $1}')
                ESP_DEVICE=$(lsblk -no PKNAME "/dev/${part_name}" 2>/dev/null | head -1 || true)
                ESP_PARTITION=$(echo "${part_name}" | sed 's/.*[^0-9]\([0-9]*\)$/\1/')
                log_info "Detected ESP partition: ${part_name} on ${ESP_DEVICE}p${ESP_PARTITION}"
            fi
        fi
    fi

    if [[ -z "${ESP_DEVICE}" || -z "${ESP_PARTITION}" ]]; then
        log_warn "Could not auto-detect ESP. Specify ESP_DEVICE and ESP_PARTITION."
        log_info "Example: ESP_DEVICE=/dev/nvme0n1 ESP_PARTITION=1 $0"
        return 1
    fi

    # Also detect disk device if not provided
    if [[ -z "${DISK_DEVICE}" ]]; then
        DISK_DEVICE="${ESP_DEVICE}"
    fi

    log_success "ESP: ${ESP_DEVICE} partition ${ESP_PARTITION}"
    log_success "Disk: ${DISK_DEVICE}"
}

list_boot_entries() {
    log_info "Current UEFI boot entries:"
    efibootmgr -v
}

delete_existing_rustos_entries() {
    log_info "Removing existing RUSTOS boot entries..."

    # Get boot numbers for RUSTOS entries
    local boot_nums=$(efibootmgr | grep -i "rustos\|${BOOT_LABEL}" | sed 's/Boot\([0-9A-Fa-f]*\).*/\1/' || true)

    for num in ${boot_nums}; do
        log_info "Deleting boot entry ${num}..."
        efibootmgr -b "${num}" -B 2>/dev/null || log_warn "Failed to delete entry ${num}"
    done

    log_success "Existing RUSTOS entries removed"
}

add_grub_entry() {
    log_info "Adding GRUB UEFI boot entry..."

    local label="${BOOT_LABEL}"
    local loader="${LOADER_PATH}"

    # Add boot entry
    efibootmgr \
        --create \
        --disk "${DISK_DEVICE}" \
        --part "${ESP_PARTITION}" \
        --label "${label}" \
        --loader "${loader}" \
        --unicode \
        --verbose || die "Failed to add GRUB boot entry"

    log_success "GRUB boot entry added: ${label} (${loader})"
}

add_shim_entry() {
    log_info "Adding shim (Secure Boot) boot entry..."

    local label="${BOOT_LABEL} (Secure Boot)"
    local loader="\\EFI\\BOOT\\shimx64.efi"

    efibootmgr \
        --create \
        --disk "${DISK_DEVICE}" \
        --part "${ESP_PARTITION}" \
        --label "${label}" \
        --loader "${loader}" \
        --unicode \
        --verbose || die "Failed to add shim boot entry"

    log_success "Shim boot entry added: ${label}"
}

add_fallback_entry() {
    log_info "Adding fallback boot entry (BOOTX64.EFI)..."

    local label="${BOOT_LABEL} (Fallback)"
    local loader="\\EFI\\BOOT\\BOOTX64.EFI"

    efibootmgr \
        --create \
        --disk "${DISK_DEVICE}" \
        --part "${ESP_PARTITION}" \
        --label "${label}" \
        --loader "${loader}" \
        --unicode \
        --verbose || die "Failed to add fallback boot entry"

    log_success "Fallback boot entry added: ${label}"
}

add_systemd_boot_entry() {
    log_info "Adding systemd-boot entry..."

    local label="${BOOT_LABEL} (systemd-boot)"
    local loader="\\EFI\\BOOT\\systemd-bootx64.efi"

    efibootmgr \
        --create \
        --disk "${DISK_DEVICE}" \
        --part "${ESP_PARTITION}" \
        --label "${label}" \
        --loader "${loader}" \
        --unicode \
        --verbose || die "Failed to add systemd-boot entry"

    log_success "systemd-boot entry added: ${label}"
}

set_boot_order() {
    log_info "Setting boot order..."

    # Get all RUSTOS boot numbers in desired order
    local boot_order=""
    local entries=(
        "${BOOT_LABEL}"
        "${BOOT_LABEL} (Secure Boot)"
        "${BOOT_LABEL} (Fallback)"
        "${BOOT_LABEL} (systemd-boot)"
    )

    for entry in "${entries[@]}"; do
        local num=$(efibootmgr | grep -i "${entry}" | sed 's/Boot\([0-9A-Fa-f]*\).*/\1/' | head -1 || true)
        if [[ -n "${num}" ]]; then
            boot_order="${boot_order}${num},"
        fi
    done

    # Remove trailing comma
    boot_order="${boot_order%,}"

    if [[ -n "${boot_order}" ]]; then
        efibootmgr --bootorder "${boot_order}" || log_warn "Failed to set boot order"
        log_success "Boot order set: ${boot_order}"
    else
        log_warn "No RUSTOS entries found to order"
    fi
}

set_boot_next() {
    log_info "Setting BootNext for one-time boot..."

    local target="${1:-${BOOT_LABEL}}"
    local num=$(efibootmgr | grep -i "${target}" | sed 's/Boot\([0-9A-Fa-f]*\).*/\1/' | head -1 || true)

    if [[ -n "${num}" ]]; then
        efibootmgr --bootnext "${num}" || log_warn "Failed to set BootNext"
        log_success "BootNext set to ${num} (${target})"
    else
        log_warn "Entry not found: ${target}"
    fi
}

verify_entries() {
    log_info "Verifying boot entries..."

    efibootmgr -v | grep -i "rustos\|${BOOT_LABEL}" || log_warn "No RUSTOS entries found"

    log_info "Boot order:"
    efibootmgr | grep -E "^BootOrder|^Boot[0-9A-Fa-f]*\*"
}

create_nvram_backup() {
    log_info "Creating NVRAM backup..."

    local backup_dir="${PROJECT_ROOT}/target/bootloader/efi-backup/$(date +%Y%m%d-%H%M%S)"
    mkdir -p "${backup_dir}"

    # Backup all boot variables
    efibootmgr -v > "${backup_dir}/boot-entries.txt" 2>&1 || true

    # Backup individual boot variables
    if [[ -d "${EFI_VARS_DIR}" ]]; then
        for var in "${EFI_VARS_DIR}"/Boot*; do
            [[ -f "${var}" ]] || continue
            local name=$(basename "${var}")
            cp "${var}" "${backup_dir}/${name}" 2>/dev/null || true
        done
    fi

    log_success "NVRAM backup saved to ${backup_dir}"
}

main() {
    local action="${1:-all}"

    case "${action}" in
        --detect)
            check_prerequisites
            detect_esp
            ;;
        --list)
            check_prerequisites
            list_boot_entries
            ;;
        --clean)
            check_prerequisites
            detect_esp
            delete_existing_rustos_entries
            ;;
        --grub)
            check_prerequisites
            detect_esp
            add_grub_entry
            ;;
        --shim)
            check_prerequisites
            detect_esp
            add_shim_entry
            ;;
        --fallback)
            check_prerequisites
            detect_esp
            add_fallback_entry
            ;;
        --systemd-boot)
            check_prerequisites
            detect_esp
            add_systemd_boot_entry
            ;;
        --order)
            check_prerequisites
            set_boot_order
            ;;
        --next)
            check_prerequisites
            set_boot_next "${2:-}"
            ;;
        --verify)
            check_prerequisites
            verify_entries
            ;;
        --backup)
            check_prerequisites
            create_nvram_backup
            ;;
        all)
            check_prerequisites
            detect_esp
            delete_existing_rustos_entries
            add_grub_entry
            add_shim_entry
            add_fallback_entry
            add_systemd_boot_entry
            set_boot_order
            verify_entries
            create_nvram_backup
            log_success "All UEFI boot entries configured!"
            ;;
        *)
            cat << EOF
Usage: $0 [ACTION] [ARGS]

Manage UEFI boot entries for RUSTOS using efibootmgr

ACTIONS:
    all                    Configure all boot entries (default)
    --detect               Detect ESP and disk device
    --list                 List current boot entries
    --clean                Remove existing RUSTOS entries
    --grub                 Add GRUB boot entry
    --shim                 Add shim (Secure Boot) entry
    --fallback             Add fallback (BOOTX64.EFI) entry
    --systemd-boot         Add systemd-boot entry
    --order                Set boot order (GRUB first, then shim, fallback, systemd-boot)
    --next [LABEL]         Set BootNext for one-time boot
    --verify               Verify configured entries
    --backup               Backup NVRAM boot variables

ENVIRONMENT:
    ESP_DEVICE             ESP block device (e.g., /dev/nvme0n1)
    ESP_PARTITION          ESP partition number (default: 1)
    DISK_DEVICE            Disk device for efibootmgr (default: ESP_DEVICE)
    BOOT_LABEL             Boot label prefix (default: RUSTOS)
    LOADER_PATH            EFI loader path (default: \\EFI\\BOOT\\grubx64.efi)

EXAMPLES:
    $0                                    # Configure all entries
    $0 --clean                            # Remove old entries
    $0 --grub --shim --fallback           # Add specific entries
    ESP_DEVICE=/dev/sda ESP_PARTITION=2 $0 # Specify ESP manually
    $0 --next "RUSTOS (Secure Boot)"      # One-time boot to Secure Boot
    $0 --backup                           # Backup NVRAM

NOTES:
    - Requires root privileges
    - System must be booted in UEFI mode
    - Run after deploying EFI binaries to ESP
EOF
            exit 1
            ;;
    esac
}

main "$@"