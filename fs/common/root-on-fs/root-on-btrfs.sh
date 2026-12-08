#!/bin/bash
# Root on Btrfs Installation Helper
# Sets up a complete root-on-btrfs system with subvolumes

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
    create <device> [device...]  Create btrfs filesystem for root
    install <mountpoint>         Install system to btrfs
    configure <mountpoint>       Configure bootloader and initramfs
    snapshot <mountpoint>        Create initial boot snapshot
    rollback <mountpoint> <snap> Rollback to snapshot

Options:
    -f, --force           Force operation
    -p, --profile PROFILE RAID profile (single, raid1, raid1c3, raid5, raid6)
    -c, --compression ALG Compression (zstd, lzo, zlib, no)
    -l, --label LABEL     Filesystem label
    -e, --encrypt         Encrypt with LUKS (requires cryptsetup)
    -h, --help            Show help

Examples:
    $0 create /dev/nvme0n1p2
    $0 create /dev/nvme0n1p2 /dev/nvme1n1p2 -p raid1
    $0 install /mnt/btrfs-root
    $0 configure /mnt/btrfs-root
EOF
}

create_fs() {
    local devices=("$@")
    local profile="${PROFILE:-single}"
    local compression="${COMPRESSION:-zstd}"
    local label="${LABEL:-btrfs-root}"
    local encrypt="${ENCRYPT:-false}"

    if [[ ${#devices[@]} -eq 0 ]]; then
        error "At least one device required"
        return 1
    fi

    # Validate devices
    for dev in "${devices[@]}"; do
        if [[ ! -b "$dev" ]]; then
            error "Not a block device: $dev"
            return 1
        fi
    done

    # Check minimum devices for profile
    case "$profile" in
        raid1|raid1c3|raid1c4|raid10) min_devs=2 ;;
        raid5) min_devs=2 ;;
        raid6) min_devs=3 ;;
        raid0) min_devs=2 ;;
        *) min_devs=1 ;;
    esac

    if [[ ${#devices[@]} -lt $min_devs ]]; then
        error "Profile $profile requires at least $min_devs devices (got ${#devices[@]})"
        return 1
    fi

    # Handle encryption
    local target_devices=("${devices[@]}")
    if [[ "$encrypt" == "true" ]]; then
        info "Setting up LUKS encryption on devices"
        for dev in "${devices[@]}"; do
            /usr/bin/btrfs-luks.sh create "$dev" "crypt-$(basename "$dev")"
            target_devices+=("/dev/mapper/crypt-$(basename "$dev")")
        done
        # Use encrypted devices
        target_devices=("${target_devices[@]:${#devices[@]}}")
    fi

    local cmd="mkfs.btrfs -f"
    cmd+=" -L $label"
    cmd+=" -d $profile -m $profile"
    cmd+=" -c $compression"
    cmd+=" ${target_devices[*]}"

    info "Creating btrfs filesystem with profile: $profile"
    debug "Command: $cmd"

    if [[ "$DRY_RUN" == "true" ]]; then
        success "[DRY RUN] Would execute: $cmd"
        return 0
    fi

    eval "$cmd"

    # Mount and create subvolumes
    local mnt="/mnt/btrfs-root"
    mkdir -p "$mnt"
    mount "${target_devices[0]}" "$mnt"

    # Create subvolume layout
    btrfs subvolume create "$mnt/@"
    btrfs subvolume create "$mnt/@home"
    btrfs subvolume create "$mnt/@var"
    btrfs subvolume create "$mnt/@var/log"
    btrfs subvolume create "$mnt/@var/cache"
    btrfs subvolume create "$mnt/@tmp"
    btrfs subvolume create "$mnt/@snapshots"
    btrfs subvolume create "$mnt/@.snapshots"

    # Set default subvolume
    btrfs subvolume set-default "$mnt/@"

    umount "$mnt"

    success "Btrfs filesystem created with subvolume layout"
}

install_system() {
    local mountpoint="$1"

    if [[ ! -d "$mountpoint" ]]; then
        error "Mountpoint not found: $mountpoint"
        return 1
    fi

    info "Installing system to $mountpoint/@"

    # Mount subvolumes
    mount -o subvol=@ "$mountpoint" /mnt
    mkdir -p /mnt/{home,var/log,var/cache,tmp,.snapshots}
    mount -o subvol=@home "$mountpoint" /mnt/home
    mount -o subvol=@var/log "$mountpoint" /mnt/var/log
    mount -o subvol=@var/cache "$mountpoint" /mnt/var/cache
    mount -o subvol=@tmp "$mountpoint" /mnt/tmp
    mount -o subvol=@.snapshots "$mountpoint" /mnt/.snapshots

    # Bootstrap base system
    info "Run: xbps-install -S -r /mnt base-system btrfs-progs linux grub"

    success "System installation prepared at /mnt"
}

configure_boot() {
    local mountpoint="$1"

    if [[ ! -d "$mountpoint" ]]; then
        error "Mountpoint not found: $mountpoint"
        return 1
    fi

    info "Configuring bootloader and initramfs for btrfs"

    # Get UUID and subvolume
    local uuid=$(findmnt -n -o UUID "$mountpoint" 2>/dev/null)
    local subvol="@"

    # Configure GRUB
    /usr/bin/grub-setup.sh

    # Regenerate initramfs
    if command -v dracut >/dev/null 2>&1; then
        dracut --force --add btrfs --kver $(uname -r)
    elif command -v mkinitcpio >/dev/null 2>&1; then
        mkinitcpio -P
    fi

    success "Boot configuration complete"
}

create_snapshot() {
    local mountpoint="$1"
    local snap_name="install-$(date '+%Y%m%d-%H%M%S')"

    info "Creating initial boot snapshot: $snap_name"

    # Mount @ subvolume if not mounted
    local mnt="/mnt/btrfs-snap"
    mkdir -p "$mnt"
    mount -o subvol=@ "$mountpoint" "$mnt"

    btrfs subvolume snapshot -r "$mnt" "$mnt/../@snapshots/$snap_name"

    umount "$mnt"

    success "Snapshot created: @snapshots/$snap_name"
}

main() {
    local force=false
    local profile="single"
    local compression="zstd"
    local label="btrfs-root"
    local encrypt=false
    local dry_run=false

    while [[ $# -gt 0 ]]; do
        case $1 in
            -f|--force) force=true; shift ;;
            -p|--profile) profile="$2"; shift 2 ;;
            -c|--compression) compression="$2"; shift 2 ;;
            -l|--label) label="$2"; shift 2 ;;
            -e|--encrypt) encrypt=true; shift ;;
            -h|--help) usage; exit 0 ;;
            create|install|configure|snapshot|rollback)
                COMMAND="$1"; shift; break ;;
            *) error "Unknown option: $1"; usage; exit 1 ;;
        esac
    done

    FORCE="$force"
    PROFILE="$profile"
    COMPRESSION="$compression"
    LABEL="$label"
    ENCRYPT="$encrypt"
    DRY_RUN="$dry_run"

    case "$COMMAND" in
        create) create_fs "$@" ;;
        install) install_system "$1" ;;
        configure) configure_boot "$1" ;;
        snapshot) create_snapshot "$1" ;;
        rollback)
            [[ $# -eq 2 ]] || { error "Usage: $0 rollback <mountpoint> <snapshot>"; exit 1; }
            /usr/bin/btrfs-rollback.sh "$1" "$2"
            ;;
        *) error "Unknown command: $COMMAND"; usage; exit 1 ;;
    esac
}

main "$@"