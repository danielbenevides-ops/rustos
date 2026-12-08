#!/bin/bash
# Btrfs on LUKS Encryption Setup
# Creates encrypted btrfs filesystems with LUKS

set -euo pipefail

# Configuration
LUKS_TYPE="luks2"
CIPHER="aes-xts-plain64"
KEY_SIZE=512
HASH="sha256"
ITER_TIME=5000
PBKDF="argon2i"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() { echo -e "[$(date '+%Y-%m-%d %H:%M:%S')] [$1] $2"; }
info() { log "INFO" "$1"; }
warn() { log "WARN" "${YELLOW}$1${NC}"; }
error() { log "ERROR" "${RED}$1${NC}"; }
success() { log "SUCCESS" "${GREEN}$1${NC}"; }

usage() {
    cat <<EOF
Usage: $0 [OPTIONS] <command> [args]

Commands:
    create <device> <name>        Create LUKS container and btrfs filesystem
    open <device> <name>          Open LUKS container
    close <name>                  Close LUKS container
    add-key <device>              Add new key to LUKS container
    remove-key <device> <slot>    Remove key from LUKS container
    status <device>               Show LUKS status
    backup-header <device> <file> Backup LUKS header
    restore-header <device> <file> Restore LUKS header

Options:
    -c, --cipher CIPHER       Cipher (default: $CIPHER)
    -k, --key-size SIZE       Key size in bits (default: $KEY_SIZE)
    -i, --iter-time MS        PBKDF iteration time in ms (default: $ITER_TIME)
    -p, --pbkdf PBKDF         PBKDF algorithm (default: $PBKDF)
    -f, --force               Force operation
    -v, --verbose             Verbose output
    -h, --help                Show help

Examples:
    $0 create /dev/nvme0n1p2 cryptroot
    $0 open /dev/nvme0n1p2 cryptroot
    $0 create /dev/sda2 cryptdata -c aes-xts-plain64 -k 512
EOF
}

create_luks() {
    local device="$1"
    local name="$2"
    local mapper="/dev/mapper/$name"

    if [[ ! -b "$device" ]]; then
        error "Not a block device: $device"
        return 1
    fi

    if [[ -e "$mapper" ]]; then
        error "Mapper device already exists: $mapper"
        return 1
    fi

    # Check if device already has LUKS header
    if cryptsetup isLuks "$device" 2>/dev/null; then
        error "Device already has LUKS header: $device"
        return 1
    fi

    warn "This will ERASE all data on $device!"
    read -p "Type 'YES' to confirm: " confirm
    if [[ "$confirm" != "YES" ]]; then
        info "Cancelled"
        return 1
    fi

    info "Creating LUKS container on $device"

    # Get passphrase
    read -s -p "Enter LUKS passphrase: " passphrase
    echo
    read -s -p "Confirm passphrase: " passphrase2
    echo

    if [[ "$passphrase" != "$passphrase2" ]]; then
        error "Passphrases do not match"
        return 1
    fi

    # Create LUKS container
    echo -n "$passphrase" | cryptsetup luksFormat \
        --type "$LUKS_TYPE" \
        --cipher "$CIPHER" \
        --key-size "$KEY_SIZE" \
        --hash "$HASH" \
        --iter-time "$ITER_TIME" \
        --pbkdf "$PBKDF" \
        --use-random \
        "$device" -

    success "LUKS container created"

    # Open the container
    info "Opening LUKS container"
    echo -n "$passphrase" | cryptsetup open "$device" "$name" -

    # Create btrfs filesystem
    info "Creating btrfs filesystem on $mapper"
    mkfs.btrfs -L "$name" "$mapper"

    success "Btrfs filesystem created on $mapper"
    info "Mount with: mount $mapper /mnt"
}

open_luks() {
    local device="$1"
    local name="$2"
    local mapper="/dev/mapper/$name"

    if [[ ! -b "$device" ]]; then
        error "Not a block device: $device"
        return 1
    fi

    if [[ -e "$mapper" ]]; then
        info "Mapper already open: $mapper"
        return 0
    fi

    if ! cryptsetup isLuks "$device" 2>/dev/null; then
        error "Not a LUKS device: $device"
        return 1
    fi

    read -s -p "Enter LUKS passphrase: " passphrase
    echo

    info "Opening LUKS container $name"
    echo -n "$passphrase" | cryptsetup open "$device" "$name" -

    success "LUKS container opened at $mapper"
}

close_luks() {
    local name="$1"
    local mapper="/dev/mapper/$name"

    if [[ ! -e "$mapper" ]]; then
        warn "Mapper not open: $mapper"
        return 0
    fi

    info "Closing LUKS container: $name"
    cryptsetup close "$name"
    success "LUKS container closed"
}

add_key() {
    local device="$1"

    if ! cryptsetup isLuks "$device" 2>/dev/null; then
        error "Not a LUKS device: $device"
        return 1
    fi

    read -s -p "Enter existing passphrase: " old_pass
    echo
    read -s -p "Enter new passphrase: " new_pass
    echo
    read -s -p "Confirm new passphrase: " new_pass2
    echo

    if [[ "$new_pass" != "$new_pass2" ]]; then
        error "Passphrases do not match"
        return 1
    fi

    info "Adding new key to $device"
    echo -n "$new_pass" | cryptsetup luksAddKey "$device" - <<< "$old_pass"
    success "New key added"
}

remove_key() {
    local device="$1"
    local slot="$2"

    if ! cryptsetup isLuks "$device" 2>/dev/null; then
        error "Not a LUKS device: $device"
        return 1
    fi

    read -s -p "Enter passphrase to authorize removal: " passphrase
    echo

    info "Removing key from slot $slot on $device"
    echo -n "$passphrase" | cryptsetup luksKillSlot "$device" "$slot" -
    success "Key removed from slot $slot"
}

show_status() {
    local device="$1"

    if ! cryptsetup isLuks "$device" 2>/dev/null; then
        error "Not a LUKS device: $device"
        return 1
    fi

    cryptsetup luksDump "$device"
}

backup_header() {
    local device="$1"
    local file="$2"

    if ! cryptsetup isLuks "$device" 2>/dev/null; then
        error "Not a LUKS device: $device"
        return 1
    fi

    info "Backing up LUKS header to $file"
    cryptsetup luksHeaderBackup "$device" --header-backup-file "$file"
    success "Header backed up to $file"
}

restore_header() {
    local device="$1"
    local file="$2"

    if [[ ! -f "$file" ]]; then
        error "Backup file not found: $file"
        return 1
    fi

    warn "This will OVERWRITE the LUKS header on $device!"
    read -p "Type 'YES' to confirm: " confirm
    if [[ "$confirm" != "YES" ]]; then
        info "Cancelled"
        return 1
    fi

    info "Restoring LUKS header from $file"
    cryptsetup luksHeaderRestore "$device" --header-backup-file "$file"
    success "Header restored"
}

main() {
    local cipher="$CIPHER"
    local key_size="$KEY_SIZE"
    local iter_time="$ITER_TIME"
    local pbkdf="$PBKDF"
    local force=false
    local verbose=false

    while [[ $# -gt 0 ]]; do
        case $1 in
            -c|--cipher) cipher="$2"; shift 2 ;;
            -k|--key-size) key_size="$2"; shift 2 ;;
            -i|--iter-time) iter_time="$2"; shift 2 ;;
            -p|--pbkdf) pbkdf="$2"; shift 2 ;;
            -f|--force) force=true; shift ;;
            -v|--verbose) verbose=true; shift ;;
            -h|--help) usage; exit 0 ;;
            create|open|close|add-key|remove-key|status|backup-header|restore-header)
                COMMAND="$1"; shift; break ;;
            *) error "Unknown option: $1"; usage; exit 1 ;;
        esac
    done

    CIPHER="$cipher"
    KEY_SIZE="$key_size"
    ITER_TIME="$iter_time"
    PBKDF="$pbkdf"
    FORCE="$force"

    case "$COMMAND" in
        create) create_luks "$1" "$2" ;;
        open) open_luks "$1" "$2" ;;
        close) close_luks "$1" ;;
        add-key) add_key "$1" ;;
        remove-key) remove_key "$1" "$2" ;;
        status) show_status "$1" ;;
        backup-header) backup_header "$1" "$2" ;;
        restore-header) restore_header "$1" "$2" ;;
        *) error "Unknown command: $COMMAND"; usage; exit 1 ;;
    esac
}

main "$@"