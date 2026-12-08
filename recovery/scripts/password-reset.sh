#!/bin/bash
# Password Reset Tool - Chroot into target system and reset passwords
# Part of RustOS Recovery Toolkit

set -euo pipefail

VERSION="1.0.0"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log() { echo -e "${GREEN}[PASSWD-RESET]${NC} $*"; }
info() { echo -e "${BLUE}[INFO]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; }

usage() {
    cat <<EOF
Password Reset Tool v$VERSION
Resets user passwords by chrooting into target system

Usage: password-reset [OPTIONS]

Options:
  -d, --device DEVICE       Root partition device (e.g., /dev/sda2, /dev/nvme0n1p2)
  -u, --user USER           Username to reset (default: root)
  -p, --password PASS       New password (will prompt if not provided)
  -m, --mount-point DIR     Custom mount point (default: /mnt/target)
  -e, --efi-partition PART  EFI partition device (auto-detect if not given)
  -l, --list-users          List users in target system
  -h, --help                Show this help
  --version                 Show version

Examples:
  password-reset -d /dev/sda2                      # Reset root password (prompt)
  password-reset -d /dev/sda2 -u myuser            # Reset specific user
  password-reset -d /dev/sda2 -u root -p "newpass" # Set password directly
  password-reset -d /dev/sda2 -l                   # List users

Notes:
  - Requires root privileges
  - Target system must have /etc/shadow and /etc/passwd
  - Works with any Linux distribution using shadow passwords
  - Automatically handles EFI partition mounting for UEFI systems
  - Creates backup of /etc/shadow before modification

EOF
}

check_root() {
    if [[ $EUID -ne 0 ]]; then
        error "This tool must be run as root"
        exit 1
    fi
}

detect_fstype() {
    blkid -s TYPE -o value "$1" 2>/dev/null || echo "unknown"
}

find_esp_partition() {
    local disk="$1"
    lsblk -ln -o NAME,PARTTYPE "$disk" 2>/dev/null | \
        grep 'c12a7328-f81f-11d2-ba4b-00a0c93ec93b' | head -1 | \
        awk '{print "/dev/"$1}'
}

get_disk_from_partition() {
    local part="$1"
    # Remove partition number
    echo "$part" | sed -E 's/(p?[0-9]+)$//'
}

list_users() {
    local root_mount="$1"
    local shadow_file="$root_mount/etc/shadow"

    if [[ ! -f "$shadow_file" ]]; then
        error "Shadow file not found at $shadow_file"
        return 1
    fi

    info "Users in target system:"
    echo ""
    while IFS=: read -r user pass _; do
        if [[ "$pass" != "!" && "$pass" != "*" && -n "$pass" ]]; then
            printf "  %-20s %s\n" "$user" "has password"
        else
            printf "  %-20s %s\n" "$user" "locked/no password"
        fi
    done < "$shadow_file"
}

mount_target() {
    local root_dev="$1"
    local root_mount="$2"
    local efi_dev="$3"

    log "Mounting target system..."

    # Mount root partition
    if ! mountpoint -q "$root_mount"; then
        mkdir -p "$root_mount"
        local fstype=$(detect_fstype "$root_dev")
        info "Mounting $root_dev ($fstype) to $root_mount"
        mount -t "$fstype" "$root_dev" "$root_mount"
    fi

    # Mount virtual filesystems
    for fs in proc sys dev dev/pts run; do
        if ! mountpoint -q "$root_mount/$fs"; then
            mkdir -p "$root_mount/$fs"
            mount --bind /$fs "$root_mount/$fs"
        fi
    done

    # Mount EFI partition if UEFI
    if [[ -d /sys/firmware/efi ]]; then
        local esp_part="$efi_dev"
        if [[ -z "$esp_part" ]]; then
            local disk=$(get_disk_from_partition "$root_dev")
            esp_part=$(find_esp_partition "$disk")
        fi

        if [[ -n "$esp_part" && -b "$esp_part" ]]; then
            local efi_mount="$root_mount/boot/efi"
            if ! mountpoint -q "$efi_mount"; then
                mkdir -p "$efi_mount"
                info "Mounting EFI partition $esp_part to $efi_mount"
                mount -t vfat "$esp_part" "$efi_mount"
            fi
        else
            warn "No EFI partition found or specified"
        fi
    fi

    # Verify target system
    if [[ ! -f "$root_mount/etc/shadow" ]] || [[ ! -f "$root_mount/etc/passwd" ]]; then
        error "Target system does not appear to be a valid Linux installation"
        error "Missing /etc/shadow or /etc/passwd"
        unmount_target "$root_mount"
        exit 1
    fi
}

unmount_target() {
    local root_mount="$1"

    log "Unmounting target system..."

    # Unmount in reverse order
    for fs in run dev/pts dev sys proc; do
        umount "$root_mount/$fs" 2>/dev/null || true
    done

    if [[ -d /sys/firmware/efi ]]; then
        umount "$root_mount/boot/efi" 2>/dev/null || true
    fi

    umount "$root_mount" 2>/dev/null || true
}

reset_password() {
    local root_mount="$1"
    local user="$2"
    local password="$3"

    log "Resetting password for user: $user"

    # Backup shadow file
    cp "$root_mount/etc/shadow" "$root_mount/etc/shadow.backup.$(date +%s)"

    # Check if user exists
    if ! chroot "$root_mount" getent passwd "$user" >/dev/null 2>&1; then
        error "User '$user' does not exist in target system"
        return 1
    fi

    # Set password
    if chroot "$root_mount" bash -c "echo '$user:$password' | chpasswd"; then
        log "Password for '$user' has been reset successfully"
    else
        error "Failed to reset password for '$user'"
        return 1
    fi

    # Verify
    if chroot "$root_mount" getent shadow "$user" | grep -q "^$user:"; then
        info "Password change verified in /etc/shadow"
    fi
}

# Generate secure random password
generate_password() {
    local length="${1:-16}"
    tr -dc 'A-Za-z0-9!@#$%^&*()_+-=' < /dev/urandom | head -c "$length"
    echo
}

# Main
main() {
    check_root

    DEVICE=""
    USER="root"
    PASSWORD=""
    MOUNT_POINT="/mnt/target"
    EFI_PARTITION=""
    LIST_USERS=false

    while [[ $# -gt 0 ]]; do
        case $1 in
            -d|--device) DEVICE="$2"; shift 2 ;;
            -u|--user) USER="$2"; shift 2 ;;
            -p|--password) PASSWORD="$2"; shift 2 ;;
            -m|--mount-point) MOUNT_POINT="$2"; shift 2 ;;
            -e|--efi-partition) EFI_PARTITION="$2"; shift 2 ;;
            -l|--list-users) LIST_USERS=true; shift ;;
            -h|--help) usage; exit 0 ;;
            --version) echo "password-reset v$VERSION"; exit 0 ;;
            *) error "Unknown option: $1"; usage; exit 1 ;;
        esac
    done

    [[ -z "$DEVICE" ]] && { usage; exit 1; }

    if [[ ! -b "$DEVICE" ]]; then
        error "Device $DEVICE does not exist or is not a block device"
        exit 1
    fi

    # Mount target system
    mount_target "$DEVICE" "$MOUNT_POINT" "$EFI_PARTITION"

    # Trap to ensure cleanup
    trap 'unmount_target "$MOUNT_POINT"' EXIT

    # List users if requested
    if [[ "$LIST_USERS" == "true" ]]; then
        list_users "$MOUNT_POINT"
        exit 0
    fi

    # Get password if not provided
    if [[ -z "$PASSWORD" ]]; then
        echo "Enter new password for $USER (leave empty to generate):"
        read -s -p "Password: " PASSWORD
        echo
        if [[ -z "$PASSWORD" ]]; then
            PASSWORD=$(generate_password 16)
            info "Generated password: $PASSWORD"
        else
            read -s -p "Confirm: " PASS2
            echo
            if [[ "$PASSWORD" != "$PASS2" ]]; then
                error "Passwords do not match"
                exit 1
            fi
        fi
    fi

    # Reset password
    reset_password "$MOUNT_POINT" "$USER" "$PASSWORD"

    log "Password reset completed successfully"
}

main "$@"