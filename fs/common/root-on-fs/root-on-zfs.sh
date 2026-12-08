#!/bin/bash
# Root on ZFS Installation Helper
# Sets up a complete root-on-ZFS system

set -euo pipefail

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
Usage: $0 [OPTIONS] <command>

Commands:
    create <pool> <device>     Create ZFS pool for root
    install <pool>             Install system to ZFS pool
    configure <pool>           Configure bootloader and initramfs
    snapshot <pool>            Create initial boot snapshot
    rollback <pool> <snap>     Rollback to snapshot

Options:
    -f, --force           Force operation
    -e, --encryption      Enable native ZFS encryption
    -k, --key-file FILE   Encryption key file
    -m, --mirror          Create mirrored pool (requires 2+ devices)
    -r, --raidz           Create RAID-Z pool (requires 3+ devices)
    -h, --help            Show help

Examples:
    $0 create rpool /dev/nvme0n1p2
    $0 create rpool /dev/nvme0n1p2 /dev/nvme1n1p2 -m
    $0 install rpool
    $0 configure rpool
EOF
}

create_pool() {
    local pool="$1"
    shift
    local devices=("$@")
    local encryption="${ENCRYPTION:-false}"
    local key_file="${KEY_FILE:-}"
    local raid_type="single"

    if [[ ${#devices[@]} -eq 0 ]]; then
        error "At least one device required"
        return 1
    fi

    if [[ "$MIRROR" == "true" && ${#devices[@]} -ge 2 ]]; then
        raid_type="mirror"
    elif [[ "$RAIDZ" == "true" && ${#devices[@]} -ge 3 ]]; then
        raid_type="raidz1"
    fi

    # Validate devices
    for dev in "${devices[@]}"; do
        if [[ ! -b "$dev" ]]; then
            error "Not a block device: $dev"
            return 1
        fi
    done

    # Check if pool exists
    if zpool list -H "$pool" >/dev/null 2>&1; then
        error "Pool already exists: $pool"
        return 1
    fi

    local cmd="zpool create -f"
    cmd+=" -o ashift=12"
    cmd+=" -o autotrim=on"
    cmd+=" -o compatibility=openzfs-2.1"
    cmd+=" -O compression=zstd"
    cmd+=" -O atime=off"
    cmd+=" -O xattr=sa"
    cmd+=" -O acltype=posixacl"

    if [[ "$encryption" == "true" ]]; then
        if [[ -z "$key_file" ]]; then
            error "Encryption requires --key-file"
            return 1
        fi
        cmd+=" -O encryption=aes-256-gcm"
        cmd+=" -O keyformat=raw"
        cmd+=" -O keylocation=file://$key_file"
    fi

    cmd+=" $pool"

    case "$raid_type" in
        mirror) cmd+=" mirror ${devices[*]}" ;;
        raidz1) cmd+=" raidz1 ${devices[*]}" ;;
        *) cmd+=" ${devices[*]}" ;;
    esac

    info "Creating ZFS pool: $pool with $raid_type"
    debug "Command: $cmd"

    if [[ "$DRY_RUN" == "true" ]]; then
        success "[DRY RUN] Would execute: $cmd"
        return 0
    fi

    eval "$cmd"

    # Create boot environments dataset
    zfs create -o mountpoint=none "$pool/ROOT"
    zfs create -o mountpoint=/ -o canmount=noauto "$pool/ROOT/default"

    # Create common datasets
    zfs create -o mountpoint=/home "$pool/home"
    zfs create -o mountpoint=/var -o canmount=off "$pool/var"
    zfs create -o mountpoint=/var/log "$pool/var/log"
    zfs create -o mountpoint=/var/cache "$pool/var/cache"
    zfs create -o mountpoint=/tmp -o com.sun:auto-snapshot=false "$pool/tmp"

    # Set bootfs property
    zpool set bootfs="$pool/ROOT/default" "$pool"

    success "ZFS pool $pool created with boot environment"
}

install_system() {
    local pool="$1"

    if ! zpool list -H "$pool" >/dev/null 2>&1; then
        error "Pool not found: $pool"
        return 1
    fi

    local root_ds="${pool}/ROOT/default"

    if ! zfs list -H "$root_ds" >/dev/null 2>&1; then
        error "Root dataset not found: $root_ds"
        return 1
    fi

    info "Installing system to $root_ds"

    # Mount root dataset
    zfs mount "$root_ds"
    local mnt="/mnt/zfs-root"
    mkdir -p "$mnt"
    mount -t zfs "$root_ds" "$mnt"

    # Mount other datasets
    zfs mount -a

    # Bootstrap base system (this would use xbps-install or similar)
    info "Run: xbps-install -S -r $mnt base-system zfs linux grub"

    success "System installation prepared at $mnt"
}

configure_boot() {
    local pool="$1"

    if ! zpool list -H "$pool" >/dev/null 2>&1; then
        error "Pool not found: $pool"
        return 1
    fi

    info "Configuring bootloader and initramfs for $pool"

    # Generate hostid if not present
    if [[ ! -f /etc/hostid ]]; then
        zgenhostid -f 2>/dev/null || hostid > /etc/hostid
    fi

    # Update zpool.cache
    zpool set cachefile=/etc/zfs/zpool.cache "$pool"

    # Configure GRUB
    /usr/bin/grub-setup.sh

    # Regenerate initramfs
    if command -v dracut >/dev/null 2>&1; then
        dracut --force --add zfs --kver $(uname -r)
    elif command -v mkinitcpio >/dev/null 2>&1; then
        mkinitcpio -P
    fi

    success "Boot configuration complete"
}

create_snapshot() {
    local pool="$1"
    local snap_name="install-$(date '+%Y%m%d-%H%M%S')"

    info "Creating initial boot snapshot: $snap_name"
    zfs snapshot -r "${pool}/ROOT/default@${snap_name}"
    success "Snapshot created: ${pool}/ROOT/default@${snap_name}"
}

main() {
    local force=false
    local encryption=false
    local key_file=""
    local mirror=false
    local raidz=false
    local dry_run=false

    while [[ $# -gt 0 ]]; do
        case $1 in
            -f|--force) force=true; shift ;;
            -e|--encryption) encryption=true; shift ;;
            -k|--key-file) key_file="$2"; shift 2 ;;
            -m|--mirror) mirror=true; shift ;;
            -r|--raidz) raidz=true; shift ;;
            -h|--help) usage; exit 0 ;;
            create|install|configure|snapshot|rollback)
                COMMAND="$1"; shift; break ;;
            *) error "Unknown option: $1"; usage; exit 1 ;;
        esac
    done

    FORCE="$force"
    ENCRYPTION="$encryption"
    KEY_FILE="$key_file"
    MIRROR="$mirror"
    RAIDZ="$raidz"
    DRY_RUN="$dry_run"

    case "$COMMAND" in
        create) create_pool "$1" "${@:2}" ;;
        install) install_system "$1" ;;
        configure) configure_boot "$1" ;;
        snapshot) create_snapshot "$1" ;;
        rollback)
            [[ $# -eq 2 ]] || { error "Usage: $0 rollback <pool> <snapshot>"; exit 1; }
            zfs rollback -r "$1/ROOT/default@$2"
            success "Rollback complete"
            ;;
        *) error "Unknown command: $COMMAND"; usage; exit 1 ;;
    esac
}

main "$@"