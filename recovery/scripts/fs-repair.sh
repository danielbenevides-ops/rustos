#!/bin/bash
# Filesystem Repair Tool - Supports ext2/3/4, btrfs, zfs, xfs, f2fs, ntfs, exfat
# Part of RustOS Recovery Toolkit

set -euo pipefail

VERSION="1.0.0"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log() { echo -e "${GREEN}[FS-REPAIR]${NC} $*"; }
info() { echo -e "${BLUE}[INFO]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; }

usage() {
    cat <<EOF
Filesystem Repair Tool v$VERSION
Repairs ext2/3/4, btrfs, zfs, xfs, f2fs, ntfs, exfat filesystems

Usage: fs-repair [OPTIONS] DEVICE

Options:
  -t, --type TYPE       Filesystem type (ext4, btrfs, zfs, xfs, f2fs, ntfs, exfat, auto)
  -f, --force           Force repair (answer yes to all prompts)
  -n, --dry-run         Show what would be done (read-only check)
  -b, --backup          Backup superblock before repair
  -o, --options OPTS    Additional options for filesystem checker
  -h, --help            Show this help
  --version             Show version

Examples:
  fs-repair /dev/sda1                    # Auto-detect and repair
  fs-repair -t btrfs /dev/sda2           # Explicit btrfs repair
  fs-repair -f /dev/sda3                 # Force repair
  fs-repair -n /dev/sda4                 # Dry run (check only)
  fs-repair -b /dev/sda5                 # Backup superblock first
  fs-repair -t ext4 -o "-c" /dev/sda6    # Check for bad blocks

Supported Filesystems:
  ext2/3/4     e2fsck        - Standard Linux filesystems
  btrfs        btrfsck       - Copy-on-write filesystem
  zfs          zpool scrub   - ZFS pool scrub (operates on pool, not device)
  xfs          xfs_repair    - High-performance journaling FS
  f2fs         fsck.f2fs     - Flash-friendly filesystem
  ntfs         ntfsfix       - NTFS (Windows) filesystem
  exfat        fsck.exfat    - exFAT filesystem

Notes:
  - Always unmount filesystem before repair (except ZFS)
  - For ZFS, specify the pool name, not a device
  - Backup superblock is recommended before major repairs
  - Dry run (-n) is safe and shows what would be fixed
  - Force (-f) skips confirmations but may cause data loss

EOF
}

check_root() {
    if [[ $EUID -ne 0 ]]; then
        error "This tool must be run as root"
        exit 1
    fi
}

detect_fstype() {
    local device="$1"
    blkid -s TYPE -o value "$device" 2>/dev/null || echo "unknown"
}

is_mounted() {
    local device="$1"
    findmnt -n -S "$device" >/dev/null 2>&1
}

get_mountpoint() {
    local device="$1"
    findmnt -n -S "$device" -o TARGET 2>/dev/null || echo ""
}

backup_superblock() {
    local device="$1"
    local fstype="$2"
    local backup_dir="/tmp/fs-backup-$(date +%Y%m%d-%H%M%S)-$(basename "$device")"

    mkdir -p "$backup_dir"
    log "Backing up superblock to $backup_dir"

    case "$fstype" in
        ext*)
            # Backup primary and backup superblocks
            dd if="$device" of="$backup_dir/superblock-primary.img" bs=1k count=2 skip=1 2>/dev/null || true
            # Backup group descriptors
            dumpe2fs "$device" 2>/dev/null | head -100 > "$backup_dir/dumpe2fs.txt" || true
            ;;
        btrfs)
            btrfs inspect-internal dump-super "$device" > "$backup_dir/superblock.txt" 2>/dev/null || true
            btrfs inspect-internal dump-tree "$device" > "$backup_dir/tree.txt" 2>/dev/null || true
            ;;
        xfs)
            xfs_db -c "sb 0" -c "p" "$device" > "$backup_dir/superblock.txt" 2>/dev/null || true
            xfs_metadump "$device" "$backup_dir/metadump.img" 2>/dev/null || true
            ;;
        f2fs)
            # f2fs superblock backup
            dd if="$device" of="$backup_dir/superblock.img" bs=4k count=1 2>/dev/null || true
            ;;
        ntfs)
            ntfsfix -n "$device" > "$backup_dir/ntfsfix.log" 2>&1 || true
            ;;
        exfat)
            fsck.exfat -n "$device" > "$backup_dir/fsck.exfat.log" 2>&1 || true
            ;;
    esac

    # Save device info
    blkid "$device" > "$backup_dir/blkid.txt" 2>/dev/null || true
    fdisk -l "$device" > "$backup_dir/fdisk.txt" 2>/dev/null || true

    echo "$backup_dir"
}

repair_ext() {
    local device="$1"
    local force="$2"
    local dry="$3"
    local extra_opts="${4:-}"

    local opts="-p"  # Preen mode (auto-fix safe)
    [[ "$force" == "true" ]] && opts="-y"  # Yes to all
    [[ "$dry" == "true" ]] && opts="-n"   # No-op, check only

    log "Running e2fsck on $device (options: $opts $extra_opts)"

    if [[ "$dry" == "true" ]]; then
        info "DRY RUN: e2fsck $opts $extra_opts $device"
        e2fsck $opts $extra_opts "$device" || true
    else
        e2fsck $opts $extra_opts "$device"
    fi
}

repair_btrfs() {
    local device="$1"
    local force="$2"
    local dry="$3"
    local extra_opts="${4:-}"

    log "Running btrfsck on $device"

    if [[ "$dry" == "true" ]]; then
        info "DRY RUN: btrfsck --check $extra_opts $device"
        btrfsck --check $extra_opts "$device" || true
    else
        # btrfsck --repair is dangerous, warn user
        if [[ "$force" != "true" ]]; then
            warn "btrfsck --repair can cause data loss!"
            warn "Use -f/--force to proceed, or run manually with: btrfsck --repair $device"
            return 1
        fi
        info "Running: btrfsck --repair $extra_opts $device"
        btrfsck --repair $extra_opts "$device"
    fi
}

repair_zfs() {
    local pool="$1"
    local force="$2"
    local dry="$3"

    log "Running ZFS scrub on pool: $pool"

    if [[ "$dry" == "true" ]]; then
        info "DRY RUN: zpool scrub $pool"
        zpool scrub "$pool"
        sleep 2
        zpool status "$pool"
    else
        zpool scrub -w "$pool"
        zpool status "$pool"
    fi
}

repair_xfs() {
    local device="$1"
    local force="$2"
    local dry="$3"
    local extra_opts="${4:-}"

    local opts=""
    [[ "$force" == "true" ]] && opts="-L"  # Force log zero
    [[ "$dry" == "true" ]] && opts="-n"   # No-op

    log "Running xfs_repair on $device (options: $opts $extra_opts)"

    # xfs_repair requires unmounted filesystem
    if is_mounted "$device"; then
        error "XFS filesystem must be unmounted for repair"
        error "Unmount with: umount $(get_mountpoint "$device")"
        return 1
    fi

    if [[ "$dry" == "true" ]]; then
        info "DRY RUN: xfs_repair $opts $extra_opts $device"
        xfs_repair $opts $extra_opts "$device" || true
    else
        xfs_repair $opts $extra_opts "$device"
    fi
}

repair_f2fs() {
    local device="$1"
    local force="$2"
    local dry="$3"
    local extra_opts="${4:-}"

    local opts="-a"  # Auto-fix
    [[ "$force" == "true" ]] && opts="-f"  # Force
    [[ "$dry" == "true" ]] && opts="-n"   # Dry run

    log "Running fsck.f2fs on $device (options: $opts $extra_opts)"

    if [[ "$dry" == "true" ]]; then
        info "DRY RUN: fsck.f2fs $opts $extra_opts $device"
        fsck.f2fs $opts $extra_opts "$device" || true
    else
        fsck.f2fs $opts $extra_opts "$device"
    fi
}

repair_ntfs() {
    local device="$1"
    local force="$2"
    local dry="$3"
    local extra_opts="${4:-}"

    local opts=""
    [[ "$dry" == "true" ]] && opts="-n"

    log "Running ntfsfix on $device"

    if [[ "$dry" == "true" ]]; then
        info "DRY RUN: ntfsfix $opts $extra_opts $device"
        ntfsfix $opts $extra_opts "$device" || true
    else
        ntfsfix $opts $extra_opts "$device"
    fi
}

repair_exfat() {
    local device="$1"
    local force="$2"
    local dry="$3"
    local extra_opts="${4:-}"

    local opts=""
    [[ "$dry" == "true" ]] && opts="-n"

    log "Running fsck.exfat on $device"

    if [[ "$dry" == "true" ]]; then
        info "DRY RUN: fsck.exfat $opts $extra_opts $device"
        fsck.exfat $opts $extra_opts "$device" || true
    else
        fsck.exfat $opts $extra_opts "$device"
    fi
}

# Main
main() {
    check_root

    DEVICE=""
    FSTYPE="auto"
    FORCE=false
    DRY_RUN=false
    BACKUP=false
    EXTRA_OPTS=""

    while [[ $# -gt 0 ]]; do
        case $1 in
            -t|--type) FSTYPE="$2"; shift 2 ;;
            -f|--force) FORCE=true; shift ;;
            -n|--dry-run) DRY_RUN=true; shift ;;
            -b|--backup) BACKUP=true; shift ;;
            -o|--options) EXTRA_OPTS="$2"; shift 2 ;;
            -h|--help) usage; exit 0 ;;
            --version) echo "fs-repair v$VERSION"; exit 0 ;;
            *) DEVICE="$1"; shift ;;
        esac
    done

    [[ -z "$DEVICE" ]] && { usage; exit 1; }

    # Handle ZFS (pool name vs device)
    if [[ "$FSTYPE" == "zfs" ]] || [[ "$(detect_fstype "$DEVICE")" == "zfs_member" ]]; then
        FSTYPE="zfs"
        # For ZFS, DEVICE should be pool name
        if ! zpool list "$DEVICE" >/dev/null 2>&1; then
            # Try to find pool from device
            local pool=$(zpool list -H -o name | head -1)
            if [[ -n "$pool" ]]; then
                DEVICE="$pool"
                info "Using ZFS pool: $pool"
            else
                error "No ZFS pool found. Specify pool name as device."
                exit 1
            fi
        fi
    else
        if [[ ! -b "$DEVICE" ]]; then
            error "Device $DEVICE does not exist or is not a block device"
            exit 1
        fi
    fi

    # Auto-detect filesystem type
    if [[ "$FSTYPE" == "auto" ]]; then
        FSTYPE=$(detect_fstype "$DEVICE")
        info "Detected filesystem: $FSTYPE"
    fi

    # Check if mounted (skip for ZFS)
    if [[ "$FSTYPE" != "zfs" ]] && is_mounted "$DEVICE"; then
        local mp=$(get_mountpoint "$DEVICE")
        warn "Filesystem is mounted at $mp"
        warn "Repairing mounted filesystem can cause corruption!"
        if [[ "$FORCE" != "true" ]]; then
            read -p "Unmount and continue? (y/N): " -n 1 -r
            echo
            [[ ! $REPLY =~ ^[Yy]$ ]] && { log "Aborted"; exit 1; }
        fi
        umount "$DEVICE" || { error "Failed to unmount"; exit 1; }
    fi

    # Backup superblock if requested
    if [[ "$BACKUP" == "true" && "$FSTYPE" != "zfs" ]]; then
        local backup_dir=$(backup_superblock "$DEVICE" "$FSTYPE")
        log "Superblock backed up to $backup_dir"
    fi

    # Show summary
    info "Device: $DEVICE"
    info "Filesystem: $FSTYPE"
    info "Force: $FORCE"
    info "Dry run: $DRY_RUN"

    if [[ "$DRY_RUN" != "true" && "$FORCE" != "true" ]]; then
        read -p "Proceed with repair? (y/N): " -n 1 -r
        echo
        [[ ! $REPLY =~ ^[Yy]$ ]] && { log "Aborted"; exit 1; }
    fi

    # Perform repair
    case "$FSTYPE" in
        ext2|ext3|ext4)
            repair_ext "$DEVICE" "$FORCE" "$DRY_RUN" "$EXTRA_OPTS"
            ;;
        btrfs)
            repair_btrfs "$DEVICE" "$FORCE" "$DRY_RUN" "$EXTRA_OPTS"
            ;;
        zfs)
            repair_zfs "$DEVICE" "$FORCE" "$DRY_RUN"
            ;;
        xfs)
            repair_xfs "$DEVICE" "$FORCE" "$DRY_RUN" "$EXTRA_OPTS"
            ;;
        f2fs)
            repair_f2fs "$DEVICE" "$FORCE" "$DRY_RUN" "$EXTRA_OPTS"
            ;;
        ntfs)
            repair_ntfs "$DEVICE" "$FORCE" "$DRY_RUN" "$EXTRA_OPTS"
            ;;
        exfat)
            repair_exfat "$DEVICE" "$FORCE" "$DRY_RUN" "$EXTRA_OPTS"
            ;;
        *)
            error "Unsupported filesystem: $FSTYPE"
            error "Supported: ext2, ext3, ext4, btrfs, zfs, xfs, f2fs, ntfs, exfat"
            exit 1
            ;;
    esac

    log "Filesystem repair completed"
}

main "$@"