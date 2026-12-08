#!/bin/bash
# Boot Repair Tool - Supports GRUB, systemd-boot, UEFI
# Part of RustOS Recovery Toolkit

set -euo pipefail

VERSION="1.0.0"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log() { echo -e "${GREEN}[BOOT-REPAIR]${NC} $*"; }
info() { echo -e "${BLUE}[INFO]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; }
debug() { [[ "${DEBUG:-false}" == "true" ]] && echo -e "${CYAN}[DEBUG]${NC} $*"; }

# Global variables
TARGET_DISK=""
TARGET_PART=""
BOOT_MODE=""
BOOTLOADER_ID="rustos"
DRY_RUN=false
FORCE=false
VERBOSE=false
ROOT_MOUNT="/mnt/target"
EFI_MOUNT="/mnt/target/boot/efi"

usage() {
    cat <<EOF
Boot Repair Tool v$VERSION
Repairs GRUB, systemd-boot, and UEFI bootloaders

Usage: boot-repair [OPTIONS]

Options:
  -d, --disk DEVICE       Target disk (e.g., /dev/sda, /dev/nvme0n1)
  -p, --partition PART    EFI System Partition (e.g., /dev/sda1, /dev/nvme0n1p1)
  -m, --mode MODE         Boot mode: grub, systemd-boot, uefi, auto (default: auto)
  -i, --id ID             Bootloader ID for GRUB (default: rustos)
  -r, --root-mount DIR    Target root mount point (default: /mnt/target)
  -n, --dry-run           Show what would be done without making changes
  -f, --force             Force operations (skip confirmations)
  -v, --verbose           Verbose output
  -h, --help              Show this help
  --version               Show version

Examples:
  boot-repair -d /dev/sda                    # Auto-detect and repair
  boot-repair -d /dev/sda -p /dev/sda1 -m grub      # Explicit GRUB repair
  boot-repair -d /dev/nvme0n1 -m systemd-boot       # systemd-boot repair
  boot-repair -d /dev/sda --dry-run                # Preview changes
  boot-repair --version

Supported Boot Modes:
  auto         Auto-detect firmware (UEFI/BIOS) and existing bootloader
  grub         Install GRUB (BIOS or UEFI depending on firmware)
  systemd-boot Install systemd-boot (UEFI only)
  uefi         Create generic UEFI fallback boot entry

EOF
}

# Parse arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        -d|--disk) TARGET_DISK="$2"; shift 2 ;;
        -p|--partition) TARGET_PART="$2"; shift 2 ;;
        -m|--mode) BOOT_MODE="$2"; shift 2 ;;
        -i|--id) BOOTLOADER_ID="$2"; shift 2 ;;
        -r|--root-mount) ROOT_MOUNT="$2"; shift 2 ;;
        -n|--dry-run) DRY_RUN=true; shift ;;
        -f|--force) FORCE=true; shift ;;
        -v|--verbose) VERBOSE=true; shift ;;
        -h|--help) usage; exit 0 ;;
        --version) echo "boot-repair v$VERSION"; exit 0 ;;
        *) error "Unknown option: $1"; usage; exit 1 ;;
    esac
done

# Helper functions
run_cmd() {
    if [[ "$DRY_RUN" == "true" ]]; then
        info "DRY RUN: $*"
        return 0
    fi
    if [[ "$VERBOSE" == "true" ]]; then
        log "Running: $*"
    fi
    "$@"
}

confirm() {
    [[ "$FORCE" == "true" ]] && return 0
    local prompt="${1:-Continue?}"
    read -p "$prompt (y/N): " -n 1 -r
    echo
    [[ $REPLY =~ ^[Yy]$ ]]
}

detect_firmware() {
    if [[ -d /sys/firmware/efi ]]; then
        echo "uefi"
    else
        echo "bios"
    fi
}

detect_existing_bootloader() {
    local root="$1"
    if [[ -f "$root/boot/grub/grub.cfg" ]] || [[ -f "$root/boot/grub2/grub.cfg" ]]; then
        echo "grub"
    elif [[ -f "$root/boot/efi/EFI/systemd/systemd-bootx64.efi" ]] || [[ -f "$root/boot/EFI/systemd/systemd-bootx64.efi" ]]; then
        echo "systemd-boot"
    elif [[ -d "$root/boot/efi/EFI" ]] || [[ -d "$root/boot/EFI" ]]; then
        echo "uefi"
    else
        echo "unknown"
    fi
}

find_esp_partition() {
    local disk="$1"
    # Find EFI System Partition by PARTTYPE GUID
    local esp=$(lsblk -ln -o NAME,PARTTYPE "$disk" 2>/dev/null | \
        grep 'c12a7328-f81f-11d2-ba4b-00a0c93ec93b' | head -1 | awk '{print "/dev/"$1}')
    if [[ -n "$esp" ]]; then
        echo "$esp"
        return 0
    fi
    # Fallback: first partition
    lsblk -ln -o NAME "$disk" | tail -n +2 | head -1 | sed 's|^/dev/||' | sed 's|^|/dev/|'
}

get_partuuid() {
    local part="$1"
    blkid -s PARTUUID -o value "$part" 2>/dev/null || true
}

get_uuid() {
    local part="$1"
    blkid -s UUID -o value "$part" 2>/dev/null || true
}

# Mount target system
mount_target() {
    local disk="$1"
    local part="$2"
    local root_mount="$3"

    log "Mounting target system..."

    # Mount root partition
    if ! mountpoint -q "$root_mount"; then
        mkdir -p "$root_mount"
        run_cmd mount "$part" "$root_mount"
    fi

    # Mount virtual filesystems
    for fs in proc sys dev dev/pts run; do
        if ! mountpoint -q "$root_mount/$fs"; then
            mkdir -p "$root_mount/$fs"
            run_cmd mount --bind /$fs "$root_mount/$fs"
        fi
    done

    # Mount EFI partition if UEFI
    if [[ "$(detect_firmware)" == "uefi" ]]; then
        local esp_part="$part"
        if [[ -n "$TARGET_PART" && "$TARGET_PART" != "$part" ]]; then
            esp_part="$TARGET_PART"
        fi

        if ! mountpoint -q "$EFI_MOUNT"; then
            mkdir -p "$EFI_MOUNT"
            run_cmd mount "$esp_part" "$EFI_MOUNT"
        fi
    fi
}

# Unmount target system
unmount_target() {
    local root_mount="$1"

    log "Unmounting target system..."

    # Unmount in reverse order
    for fs in run dev/pts dev sys proc; do
        run_cmd umount "$root_mount/$fs" 2>/dev/null || true
    done

    if [[ "$(detect_firmware)" == "uefi" ]]; then
        run_cmd umount "$EFI_MOUNT" 2>/dev/null || true
    fi

    run_cmd umount "$root_mount" 2>/dev/null || true
}

# GRUB Repair
repair_grub() {
    local disk="$1"
    local part="$2"
    local root_mount="$3"
    local firmware="$4"

    log "Repairing GRUB on $disk (firmware: $firmware)"

    if [[ "$firmware" == "uefi" ]]; then
        # UEFI GRUB
        local efi_dir="$EFI_MOUNT"
        if [[ ! -d "$efi_dir" ]]; then
            mkdir -p "$efi_dir"
            # Try to find and mount ESP
            local esp=$(find_esp_partition "$disk")
            if [[ -n "$esp" ]]; then
                run_cmd mount "$esp" "$efi_dir"
            fi
        fi

        run_cmd chroot "$root_mount" grub-install \
            --target=x86_64-efi \
            --efi-directory=/boot/efi \
            --bootloader-id="$BOOTLOADER_ID" \
            --recheck \
            "$disk"

        run_cmd chroot "$root_mount" grub-mkconfig -o /boot/grub/grub.cfg

        # Also create fallback
        run_cmd mkdir -p "$efi_dir/EFI/BOOT"
        run_cmd cp "$efi_dir/EFI/$BOOTLOADER_ID/grubx64.efi" "$efi_dir/EFI/BOOT/BOOTX64.EFI" 2>/dev/null || true

    else
        # BIOS GRUB
        run_cmd chroot "$root_mount" grub-install \
            --target=i386-pc \
            --recheck \
            "$disk"

        run_cmd chroot "$root_mount" grub-mkconfig -o /boot/grub/grub.cfg
    fi

    log "GRUB repair completed"
}

# systemd-boot Repair
repair_systemd_boot() {
    local part="$1"
    local root_mount="$2"

    log "Repairing systemd-boot on $part"

    local esp_mount="$EFI_MOUNT"
    if [[ ! -d "$esp_mount" ]] || ! mountpoint -q "$esp_mount"; then
        mkdir -p "$esp_mount"
        run_cmd mount "$part" "$esp_mount"
    fi

    run_cmd chroot "$root_mount" bootctl --path=/boot/efi install

    # Create loader.conf
    cat > "$esp_mount/loader/loader.conf" <<EOF
default $BOOTLOADER_ID
timeout 3
console-mode keep
editor no
EOF

    # Find kernel and initrd
    local kernel=$(ls -1 "$root_mount/boot/vmlinuz-"* 2>/dev/null | head -1 | xargs -r basename)
    local initrd=$(ls -1 "$root_mount/boot/initramfs-"* "$root_mount/boot/initrd-"* 2>/dev/null | head -1 | xargs -r basename)

    if [[ -z "$kernel" ]]; then
        warn "No kernel found in /boot"
        return 1
    fi

    local partuuid=$(get_partuuid "$part")

    # Create boot entry
    cat > "$esp_mount/loader/entries/${BOOTLOADER_ID}.conf" <<EOF
title RustOS
linux /$kernel
initrd /$initrd
options root=PARTUUID=$partuuid rw quiet
EOF

    log "systemd-boot repair completed"
}

# Generic UEFI Repair
repair_uefi() {
    local disk="$1"
    local part="$2"
    local root_mount="$3"

    log "Creating generic UEFI boot entry on $disk"

    local esp_mount="$EFI_MOUNT"
    if [[ ! -d "$esp_mount" ]] || ! mountpoint -q "$esp_mount"; then
        mkdir -p "$esp_mount"
        run_cmd mount "$part" "$esp_mount"
    fi

    # Copy a UEFI bootloader as fallback
    run_cmd mkdir -p "$esp_mount/EFI/BOOT"

    # Try to find a bootloader binary
    local bootloader=""
    for candidate in \
        "/usr/lib/grub/x86_64-efi/grubx64.efi" \
        "/usr/lib/systemd/boot/efi/systemd-bootx64.efi" \
        "/boot/efi/EFI/$BOOTLOADER_ID/grubx64.efi" \
        "$root_mount/boot/efi/EFI/$BOOTLOADER_ID/grubx64.efi"; do
        if [[ -f "$candidate" ]]; then
            bootloader="$candidate"
            break
        fi
    done

    if [[ -n "$bootloader" ]]; then
        run_cmd cp "$bootloader" "$esp_mount/EFI/BOOT/BOOTX64.EFI"
        log "Copied UEFI bootloader: $bootloader"
    else
        warn "No UEFI bootloader binary found"
    fi

    # Add boot entry with efibootmgr
    local part_num=$(echo "$part" | sed 's/.*[^0-9]\([0-9]*\)$/\1/')
    run_cmd efibootmgr -c -d "$disk" -p "$part_num" -L "RustOS Recovery" -l "\\EFI\\BOOT\\BOOTX64.EFI" 2>/dev/null || \
        warn "efibootmgr failed, boot entry may need manual creation"

    log "Generic UEFI repair completed"
}

# Auto-detect and repair
repair_auto() {
    local disk="$1"
    local part="$2"
    local root_mount="$3"

    local firmware=$(detect_firmware)
    local existing=$(detect_existing_bootloader "$root_mount")

    info "Firmware: $firmware"
    info "Existing bootloader: $existing"

    case "$firmware" in
        uefi)
            case "$existing" in
                grub) repair_grub "$disk" "$part" "$root_mount" "uefi" ;;
                systemd-boot) repair_systemd_boot "$part" "$root_mount" ;;
                uefi) repair_uefi "$disk" "$part" "$root_mount" ;;
                *) repair_grub "$disk" "$part" "$root_mount" "uefi" ;;
            esac
            ;;
        bios)
            repair_grub "$disk" "$part" "$root_mount" "bios"
            ;;
    esac
}

# Main function
main() {
    log "Boot Repair Tool v$VERSION"

    # Validate input
    if [[ -z "$TARGET_DISK" ]]; then
        error "Target disk required. Use -d /dev/sdX"
        usage
        exit 1
    fi

    if [[ ! -b "$TARGET_DISK" ]]; then
        error "Disk $TARGET_DISK does not exist or is not a block device"
        exit 1
    fi

    # Auto-detect partition if not provided
    if [[ -z "$TARGET_PART" ]]; then
        TARGET_PART=$(find_esp_partition "$TARGET_DISK")
        if [[ -z "$TARGET_PART" ]]; then
            # Default to first partition
            TARGET_PART="${TARGET_DISK}1"
            [[ "$TARGET_DISK" =~ nvme ]] && TARGET_PART="${TARGET_DISK}p1"
        fi
        info "Auto-detected partition: $TARGET_PART"
    fi

    if [[ ! -b "$TARGET_PART" ]]; then
        error "Partition $TARGET_PART does not exist"
        exit 1
    fi

    # Auto-detect boot mode if not provided
    if [[ -z "$BOOT_MODE" ]]; then
        BOOT_MODE="auto"
    fi

    # Show summary
    info "Target disk: $TARGET_DISK"
    info "Target partition: $TARGET_PART"
    info "Boot mode: $BOOT_MODE"
    info "Bootloader ID: $BOOTLOADER_ID"
    [[ "$DRY_RUN" == "true" ]] && warn "DRY RUN MODE - No changes will be made"

    if ! confirm "Proceed with boot repair?"; then
        log "Aborted by user"
        exit 0
    fi

    # Mount target system
    mount_target "$TARGET_DISK" "$TARGET_PART" "$ROOT_MOUNT"

    # Trap to ensure cleanup
    trap 'unmount_target "$ROOT_MOUNT"' EXIT

    # Perform repair based on mode
    case "$BOOT_MODE" in
        grub)
            local firmware=$(detect_firmware)
            repair_grub "$TARGET_DISK" "$TARGET_PART" "$ROOT_MOUNT" "$firmware"
            ;;
        systemd-boot)
            if [[ "$(detect_firmware)" != "uefi" ]]; then
                error "systemd-boot requires UEFI firmware"
                exit 1
            fi
            repair_systemd_boot "$TARGET_PART" "$ROOT_MOUNT"
            ;;
        uefi)
            if [[ "$(detect_firmware)" != "uefi" ]]; then
                error "UEFI repair requires UEFI firmware"
                exit 1
            fi
            repair_uefi "$TARGET_DISK" "$TARGET_PART" "$ROOT_MOUNT"
            ;;
        auto)
            repair_auto "$TARGET_DISK" "$TARGET_PART" "$ROOT_MOUNT"
            ;;
        *)
            error "Unknown boot mode: $BOOT_MODE"
            exit 1
            ;;
    esac

    log "Boot repair completed successfully!"
}

main "$@"