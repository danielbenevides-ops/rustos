#!/bin/bash
# ZFS RAID Setup and Management
# Supports RAID-Z1, RAID-Z2, RAID-Z3, Mirror, Stripe

set -euo pipefail

POOL_NAME="tank"
RAID_LEVEL="raidz1"
DISKS=()

usage() {
    cat <<EOF
Usage: $0 [OPTIONS] COMMAND

ZFS RAID Management

Commands:
    create          Create new RAID pool
    add-vdev        Add vdev to existing pool
    remove-vdev     Remove vdev from pool (mirror only)
    replace         Replace failed device
    expand          Expand pool (after replacing all devices in vdev)
    status          Show pool status
    scrub           Start scrub
    stop-scrub      Stop scrub
    list            List all pools

RAID Levels:
    stripe          Stripe (no redundancy) - min 1 disk
    mirror          Mirror - min 2 disks
    raidz1          RAID-Z1 (single parity) - min 3 disks
    raidz2          RAID-Z2 (double parity) - min 4 disks
    raidz3          RAID-Z3 (triple parity) - min 5 disks

Options:
    -p, --pool NAME         Pool name (default: $POOL_NAME)
    -r, --raid LEVEL        RAID level (default: $RAID_LEVEL)
    -d, --disk DISK         Disk(s) to use
    -f, --force             Force operation
    -h, --help              Show this help

Examples:
    $0 create --pool tank --raid raidz1 --disk /dev/sda --disk /dev/sdb --disk /dev/sdc
    $0 add-vdev --pool tank --raid mirror --disk /dev/sdd --disk /dev/sde
    $0 replace --pool tank /dev/sda /dev/sdf
    $0 status --pool tank
EOF
}

log() { echo "[INFO] $*"; }
error() { echo "[ERROR] $*" >&2; }

COMMAND=""
FORCE=false
EXTRA_ARGS=()

while [ $# -gt 0 ]; do
    case "$1" in
        -p|--pool)
            POOL_NAME="$2"
            shift 2
            ;;
        -r|--raid)
            RAID_LEVEL="$2"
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
        create|add-vdev|remove-vdev|replace|expand|status|scrub|stop-scrub|list)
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

if [ -z "$COMMAND" ]; then
    error "No command specified"
    usage
    exit 1
fi

# Validate RAID level and disk count
validate_raid() {
    local level="$1"
    local count="${#DISKS[@]}"

    case "$level" in
        stripe) [ $count -ge 1 ] || { error "Stripe requires at least 1 disk"; return 1; } ;;
        mirror) [ $count -ge 2 ] || { error "Mirror requires at least 2 disks"; return 1; } ;;
        raidz1) [ $count -ge 3 ] || { error "RAID-Z1 requires at least 3 disks"; return 1; } ;;
        raidz2) [ $count -ge 4 ] || { error "RAID-Z2 requires at least 4 disks"; return 1; } ;;
        raidz3) [ $count -ge 5 ] || { error "RAID-Z3 requires at least 5 disks"; return 1; } ;;
        *) error "Unknown RAID level: $level"; return 1 ;;
    esac
    return 0
}

case "$COMMAND" in
    create)
        validate_raid "$RAID_LEVEL" || exit 1

        log "Creating ZFS pool: $POOL_NAME with $RAID_LEVEL using ${DISKS[*]}"

        ZPOOL_CMD="zpool create"
        [ "$FORCE" = true ] && ZPOOL_CMD+=" -f"
        ZPOOL_CMD+=" -o ashift=12"
        ZPOOL_CMD+=" -O compression=lz4"
        ZPOOL_CMD+=" -O atime=off"
        ZPOOL_CMD+=" -O xattr=sa"
        ZPOOL_CMD+=" -O acltype=posixacl"
        ZPOOL_CMD+=" -O normalization=formD"

        case "$RAID_LEVEL" in
            stripe)
                for disk in "${DISKS[@]}"; do ZPOOL_CMD+=" $disk"; done
                ;;
            mirror)
                ZPOOL_CMD+=" mirror"
                for disk in "${DISKS[@]}"; do ZPOOL_CMD+=" $disk"; done
                ;;
            raidz1|raidz2|raidz3)
                ZPOOL_CMD+=" $RAID_LEVEL"
                for disk in "${DISKS[@]}"; do ZPOOL_CMD+=" $disk"; done
                ;;
        esac

        ZPOOL_CMD+=" $POOL_NAME"
        eval "$ZPOOL_CMD"

        log "Pool created. Setting cachefile..."
        zpool set cachefile=/etc/zfs/zpool.cache "$POOL_NAME"
        ;;

    add-vdev)
        validate_raid "$RAID_LEVEL" || exit 1

        log "Adding $RAID_LEVEL vdev to pool: $POOL_NAME"

        ZPOOL_CMD="zpool add"
        [ "$FORCE" = true ] && ZPOOL_CMD+=" -f"

        case "$RAID_LEVEL" in
            stripe)
                for disk in "${DISKS[@]}"; do ZPOOL_CMD+=" $disk"; done
                ;;
            mirror)
                ZPOOL_CMD+=" mirror"
                for disk in "${DISKS[@]}"; do ZPOOL_CMD+=" $disk"; done
                ;;
            raidz1|raidz2|raidz3)
                ZPOOL_CMD+=" $RAID_LEVEL"
                for disk in "${DISKS[@]}"; do ZPOOL_CMD+=" $disk"; done
                ;;
        esac

        ZPOOL_CMD+=" $POOL_NAME"
        eval "$ZPOOL_CMD"
        ;;

    remove-vdev)
        if [ ${#EXTRA_ARGS[@]} -lt 1 ]; then
            error "VDEV required for remove-vdev"
            exit 1
        fi

        VDEV="${EXTRA_ARGS[0]}"
        log "Removing vdev $VDEV from pool $POOL_NAME (mirror only)"

        # Can only remove top-level mirror vdevs
        zpool remove "$POOL_NAME" "$VDEV"
        ;;

    replace)
        if [ ${#EXTRA_ARGS[@]} -lt 2 ]; then
            error "Old device and new device required"
            exit 1
        fi

        OLD_DEV="${EXTRA_ARGS[0]}"
        NEW_DEV="${EXTRA_ARGS[1]}"

        log "Replacing $OLD_DEV with $NEW_DEV in pool $POOL_NAME"
        zpool replace "$POOL_NAME" "$OLD_DEV" "$NEW_DEV"
        ;;

    expand)
        log "Expanding pool $POOL_NAME (autoexpand=on)"
        zpool set autoexpand=on "$POOL_NAME"
        # Trigger expansion by offlining/onlining or wait for replacement
        zpool online -e "$POOL_NAME" all
        ;;

    status)
        log "Pool status for $POOL_NAME:"
        zpool status -v "$POOL_NAME"
        echo ""
        log "Pool list:"
        zpool list
        echo ""
        log "IO statistics:"
        zpool iostat -v "$POOL_NAME"
        ;;

    scrub)
        log "Starting scrub on $POOL_NAME"
        zpool scrub "$POOL_NAME"
        ;;

    stop-scrub)
        log "Stopping scrub on $POOL_NAME"
        zpool scrub -s "$POOL_NAME"
        ;;

    list)
        log "All ZFS pools:"
        zpool list
        echo ""
        zpool status
        ;;

    *)
        error "Unknown command: $COMMAND"
        exit 1
        ;;
esac

log "Done."