#!/bin/bash
# Quick Recovery Script - One-shot common recovery operations
# Part of RustOS Recovery Toolkit

set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() { echo -e "${GREEN}[QUICK-RECOVERY]${NC} $*"; }
info() { echo -e "${BLUE}[INFO]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; }

usage() {
    cat <<EOF
Quick Recovery Script - Common recovery operations

Usage: quick-recovery [OPERATION] [OPTIONS]

Operations:
  fix-boot DISK [PART]        Fix bootloader (GRUB auto-detect)
  fix-fs DEVICE               Check and repair filesystem
  reset-pass DEVICE [USER]    Reset user password (default: root)
  backup-config [DEST]        Backup /etc configuration
  create-image DISK DEST      Create disk image
  restore-image IMAGE DISK    Restore disk image
  clone SRC DST               Clone disk to disk
  wipe DISK                   Secure wipe disk
  full-recovery DISK          Run full recovery (boot + fs + config)

Options:
  -f, --force                 Force operations
  -n, --dry-run               Dry run
  -h, --help                  Show help

Examples:
  quick-recovery fix-boot /dev/sda
  quick-recovery fix-fs /dev/sda2
  quick-recovery reset-pass /dev/sda2 myuser
  quick-recovery backup-config /mnt/backup
  quick-recovery create-image /dev/sda /mnt/backup/system.img
  quick-recovery full-recovery /dev/sda
EOF
}

OPERATION="${1:-}"
shift || true

FORCE=false
DRY_RUN=false

while [[ $# -gt 0 ]]; do
    case $1 in
        -f|--force) FORCE=true; shift ;;
        -n|--dry-run) DRY_RUN=true; shift ;;
        -h|--help) usage; exit 0 ;;
        *) break ;;
    esac
done

build_cmd() {
    local base="$1"
    shift
    [[ "$FORCE" == "true" ]] && base="$base -f"
    [[ "$DRY_RUN" == "true" ]] && base="$base -n"
    echo "$base $*"
}

case "$OPERATION" in
    fix-boot)
        DISK="${1:-}"
        PART="${2:-}"
        [[ -z "$DISK" ]] && { error "Disk required"; usage; exit 1; }
        CMD=$(build_cmd "boot-repair -d $DISK" ${PART:+"-p $PART"})
        log "Fixing bootloader on $DISK"
        eval $CMD
        ;;

    fix-fs)
        DEVICE="${1:-}"
        [[ -z "$DEVICE" ]] && { error "Device required"; usage; exit 1; }
        CMD=$(build_cmd "fs-repair $DEVICE")
        log "Repairing filesystem on $DEVICE"
        eval $CMD
        ;;

    reset-pass)
        DEVICE="${1:-}"
        USER="${2:-root}"
        [[ -z "$DEVICE" ]] && { error "Device required"; usage; exit 1; }
        CMD=$(build_cmd "password-reset -d $DEVICE -u $USER")
        log "Resetting password for $USER on $DEVICE"
        eval $CMD
        ;;

    backup-config)
        DEST="${1:-/var/backups/config/config-$(date +%Y%m%d-%H%M%S)}"
        CMD=$(build_cmd "config-backup backup $DEST")
        log "Backing up config to $DEST"
        eval $CMD
        ;;

    create-image)
        DISK="${1:-}"
        DEST="${2:-}"
        [[ -z "$DISK" || -z "$DEST" ]] && { error "Disk and destination required"; usage; exit 1; }
        CMD=$(build_cmd "disaster-recovery create-image $DISK $DEST")
        log "Creating image of $DISK to $DEST"
        eval $CMD
        ;;

    restore-image)
        IMAGE="${1:-}"
        DISK="${2:-}"
        [[ -z "$IMAGE" || -z "$DISK" ]] && { error "Image and disk required"; usage; exit 1; }
        CMD=$(build_cmd "disaster-recovery restore-image $IMAGE $DISK")
        log "Restoring $IMAGE to $DISK"
        eval $CMD
        ;;

    clone)
        SRC="${1:-}"
        DST="${2:-}"
        [[ -z "$SRC" || -z "$DST" ]] && { error "Source and destination required"; usage; exit 1; }
        CMD=$(build_cmd "disaster-recovery clone-disk $SRC $DST")
        log "Cloning $SRC to $DST"
        eval $CMD
        ;;

    wipe)
        DISK="${1:-}"
        [[ -z "$DISK" ]] && { error "Disk required"; usage; exit 1; }
        CMD=$(build_cmd "disaster-recovery wipe-disk $DISK")
        log "Wiping $DISK"
        eval $CMD
        ;;

    full-recovery)
        DISK="${1:-}"
        [[ -z "$DISK" ]] && { error "Disk required"; usage; exit 1; }

        log "Starting full recovery on $DISK"

        # Find partitions
        ROOT_PART=$(lsblk -ln -o NAME,MOUNTPOINT "$DISK" | grep '/$' | awk '{print "/dev/"$1}')
        EFI_PART=$(lsblk -ln -o NAME,PARTTYPE "$DISK" | grep 'c12a7328-f81f-11d2-ba4b-00a0c93ec93b' | head -1 | awk '{print "/dev/"$1}')

        [[ -z "$ROOT_PART" ]] && ROOT_PART="${DISK}2"
        [[ "$DISK" =~ nvme ]] && ROOT_PART="${DISK}p2"
        [[ -z "$EFI_PART" ]] && EFI_PART="${DISK}1"
        [[ "$DISK" =~ nvme ]] && EFI_PART="${DISK}p1"

        info "Root partition: $ROOT_PART"
        info "EFI partition: $EFI_PART"

        # Step 1: Backup config
        log "Step 1/5: Backing up configuration..."
        config-backup backup /mnt/backup/config-pre-recovery-$(date +%Y%m%d-%H%M%S) || true

        # Step 2: Repair filesystem
        log "Step 2/5: Repairing filesystem..."
        fs-repair "$ROOT_PART"

        # Step 3: Repair bootloader
        log "Step 3/5: Repairing bootloader..."
        boot-repair -d "$DISK" -p "$EFI_PART"

        # Step 4: Verify package database
        log "Step 4/5: Verifying package database..."
        pkgdb-recovery check || true

        # Step 5: Final backup
        log "Step 5/5: Creating post-recovery backup..."
        config-backup backup /mnt/backup/config-post-recovery-$(date +%Y%m%d-%H%M%S) || true

        log "Full recovery completed!"
        ;;

    *)
        usage
        exit 1
        ;;
esac