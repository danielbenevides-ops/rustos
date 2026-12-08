#!/bin/bash
# btrfs RAID Setup and Management
# Supports RAID0, RAID1, RAID10, RAID5, RAID6, single, dup

set -euo pipefail

MOUNT_POINT="/mnt/btrfs"
LABEL="btrfs-raid"
RAID_LEVEL="single"
DISKS=()

usage() {
    cat <<EOF
Usage: $0 [OPTIONS] COMMAND

btrfs RAID Management

Commands:
    create          Create new btrfs filesystem with RAID
    add-device      Add device to existing filesystem
    remove-device   Remove device from filesystem
    replace         Replace device
    balance         Balance filesystem (convert RAID level)
    convert         Convert RAID profile
    status          Show filesystem status
    scrub           Start scrub
    cancel-scrub    Cancel scrub
    list            List all btrfs filesystems

RAID Levels (data/metadata):
    single          Single copy (default for single device)
    dup             Duplicate on single device
    raid0           Stripe - min 2 devices
    raid1           Mirror - min 2 devices
    raid10          Striped mirror - min 4 devices
    raid5           Striped with parity - min 3 devices (experimental)
    raid6           Striped with double parity - min 4 devices (experimental)

Options:
    -m, --mount MOUNT       Mount point (default: $MOUNT_POINT)
    -l, --label LABEL       Filesystem label (default: $LABEL)
    -r, --raid LEVEL        RAID level for data and metadata (default: $RAID_LEVEL)
    -d, --data-raid LEVEL   RAID level for data only
    -M, --meta-raid LEVEL   RAID level for metadata only
    -d, --disk DISK         Disk(s) to use
    -f, --force             Force operation
    -h, --help              Show this help

Examples:
    $0 create --mount /mnt/data --raid raid1 --disk /dev/sda --disk /dev/sdb
    $0 add-device --mount /mnt/data --disk /dev/sdc
    $0 convert --mount /mnt/data --data-raid raid1 --meta-raid raid1
    $0 balance --mount /mnt/data
    $0 status --mount /mnt/data
EOF
}

log() { echo "[INFO] $*"; }
error() { echo "[ERROR] $*" >&2; }

COMMAND=""
FORCE=false
DATA_RAID=""
META_RAID=""
EXTRA_ARGS=()

while [ $# -gt 0 ]; do
    case "$1" in
        -m|--mount)
            MOUNT_POINT="$2"
            shift 2
            ;;
        -l|--label)
            LABEL="$2"
            shift 2
            ;;
        -r|--raid)
            RAID_LEVEL="$2"
            DATA_RAID="$2"
            META_RAID="$2"
            shift 2
            ;;
        --data-raid)
            DATA_RAID="$2"
            shift 2
            ;;
        --meta-raid)
            META_RAID="$2"
            shift 2
            ;;
        -d|--disk)
            DISKS+=("$2")
            shift 2
            ;;
        -f|--force)
            FORCE=true
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        create|add-device|remove-device|replace|balance|convert|status|scrub|cancel-scrub|list)
            COMMAND="$1"
            shift
            break
            ;;
        *)
            EXTRA_ARGS+=("$1")
            shift
            ;;
    esac
done

# Default data/meta raid to main raid level if not set
DATA_RAID="${DATA_RAID:-$RAID_LEVEL}"
META_RAID="${META_RAID:-$RAID_LEVEL}"

if [ -z "$COMMAND" ]; then
    error "No command specified"
    usage
    exit 1
fi

case "$COMMAND" in
    create)
        if [ ${#DISKS[@]} -eq 0 ]; then
            error "No disk specified. Use --disk option."
            exit 1
        fi

        # Validate minimum disks for RAID level
        case "$DATA_RAID" in
            raid0|raid1) [ ${#DISKS[@]} -ge 2 ] || { error "$DATA_RAID requires at least 2 disks"; exit 1; } ;;
            raid10) [ ${#DISKS[@]} -ge 4 ] || { error "RAID10 requires at least 4 disks"; exit 1; } ;;
            raid5) [ ${#DISKS[@]} -ge 3 ] || { error "RAID5 requires at least 3 disks"; exit 1; } ;;
            raid6) [ ${#DISKS[@]} -ge 4 ] || { error "RAID6 requires at least 4 disks"; exit 1; } ;;
        esac

        log "Creating btrfs filesystem with data=$DATA_RAID metadata=$META_RAID on ${DISKS[*]}"

        MKFS_CMD="mkfs.btrfs -f -L $LABEL"
        MKFS_CMD+=" -d $DATA_RAID"
        MKFS_CMD+=" -m $META_RAID"

        for disk in "${DISKS[@]}"; do
            MKFS_CMD+=" $disk"
        done

        eval "$MKFS_CMD"

        # Mount and create subvolumes
        mkdir -p "$MOUNT_POINT"
        mount "${DISKS[0]}" "$MOUNT_POINT"
        btrfs subvolume create "$MOUNT_POINT/@"
        btrfs subvolume set-default "$MOUNT_POINT/@"
        umount "$MOUNT_POINT"
        ;;

    add-device)
        if [ ${#DISKS[@]} -eq 0 ]; then
            error "No disk specified. Use --disk option."
            exit 1
        fi

        log "Adding device(s) to $MOUNT_POINT: ${DISKS[*]}"
        for disk in "${DISKS[@]}"; do
            btrfs device add ${FORCE:+"-f"} "$disk" "$MOUNT_POINT"
        done

        # Rebalance to use new devices
        log "Starting balance to distribute data..."
        btrfs balance start -dconvert="$DATA_RAID" -mconvert="$META_RAID" "$MOUNT_POINT"
        ;;

    remove-device)
        if [ ${#EXTRA_ARGS[@]} -lt 1 ]; then
            error "Device path required"
            exit 1
        fi

        DEVICE="${EXTRA_ARGS[0]}"
        log "Removing device $DEVICE from $MOUNT_POINT"
        btrfs device delete "$DEVICE" "$MOUNT_POINT"
        ;;

    replace)
        if [ ${#EXTRA_ARGS[@]} -lt 2 ]; then
            error "Source and target devices required"
            exit 1
        fi

        SRC="${EXTRA_ARGS[0]}"
        DST="${EXTRA_ARGS[1]}"

        log "Replacing $SRC with $DST on $MOUNT_POINT"
        btrfs replace start ${FORCE:+"-f"} "$SRC" "$DST" "$MOUNT_POINT"
        ;;

    balance)
        log "Starting balance on $MOUNT_POINT"
        btrfs balance start -dconvert="$DATA_RAID" -mconvert="$META_RAID" "$MOUNT_POINT"
        ;;

    convert)
        log "Converting RAID profile on $MOUNT_POINT to data=$DATA_RAID metadata=$META_RAID"
        btrfs balance start -dconvert="$DATA_RAID" -mconvert="$META_RAID" "$MOUNT_POINT"
        ;;

    status)
        log "Filesystem usage for $MOUNT_POINT:"
        btrfs filesystem usage "$MOUNT_POINT"
        echo ""
        log "Device stats:"
        btrfs device stats "$MOUNT_POINT"
        echo ""
        log "Filesystem df:"
        btrfs filesystem df "$MOUNT_POINT"
        ;;

    scrub)
        log "Starting scrub on $MOUNT_POINT"
        btrfs scrub start ${FORCE:+"-f"} "$MOUNT_POINT"
        ;;

    cancel-scrub)
        log "Cancelling scrub on $MOUNT_POINT"
        btrfs scrub cancel "$MOUNT_POINT"
        ;;

    list)
        log "All btrfs filesystems:"
        btrfs filesystem show
        ;;

    *)
        error "Unknown command: $COMMAND"
        exit 1
        ;;
esac

log "Done."