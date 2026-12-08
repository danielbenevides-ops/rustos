#!/bin/bash
# ZFS Native Encryption Setup
# This script demonstrates how to set up ZFS native encryption

set -euo pipefail

POOL_NAME="rpool"
KEYFORMAT="passphrase"
KEYLOCATION="prompt"
CIPHER="aes-256-gcm"

usage() {
    cat <<EOF
Usage: $0 [OPTIONS] COMMAND

ZFS Native Encryption Management

Commands:
    create-pool         Create new encrypted pool
    create-dataset      Create encrypted dataset
    change-key          Change encryption key
    load-key            Load encryption key
    unload-key          Unload encryption key
    rekey               Re-encrypt dataset with new key
    snapshot            Create encrypted snapshot
    send                Send encrypted dataset (raw)
    receive             Receive encrypted dataset (raw)

Options:
    -p, --pool NAME         Pool name (default: $POOL_NAME)
    -d, --dataset NAME      Dataset name
    -k, --keyformat FORMAT  Key format: passphrase, raw, hex (default: $KEYFORMAT)
    -l, --keylocation LOC   Key location: prompt, file://, https:// (default: $KEYLOCATION)
    -c, --cipher CIPHER     Encryption cipher (default: $CIPHER)
    -h, --help              Show this help

Examples:
    $0 create-pool --pool tank /dev/disk/by-id/ATA_DISK
    $0 create-dataset --pool tank --dataset tank/encrypted --keylocation file:///etc/zfs/keys/tank.key
    $0 load-key --pool tank
    $0 send --dataset tank/encrypted@snapshot | ssh backup zfs receive tank/backup
EOF
}

log() { echo "[INFO] $*"; }
error() { echo "[ERROR] $*" >&2; }

# Parse arguments
COMMAND=""
DATASET=""
KEYFORMAT="$KEYFORMAT"
KEYLOCATION="$KEYLOCATION"
CIPHER="$CIPHER"
EXTRA_ARGS=()

while [ $# -gt 0 ]; do
    case "$1" in
        -p|--pool)
            POOL_NAME="$2"
            shift 2
            ;;
        -d|--dataset)
            DATASET="$2"
            shift 2
            ;;
        -k|--keyformat)
            KEYFORMAT="$2"
            shift 2
            ;;
        -l|--keylocation)
            KEYLOCATION="$2"
            shift 2
            ;;
        -c|--cipher)
            CIPHER="$2"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        create-pool|create-dataset|change-key|load-key|unload-key|rekey|snapshot|send|receive)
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

case "$COMMAND" in
    create-pool)
        if [ ${#EXTRA_ARGS[@]} -lt 1 ]; then
            error "Device(s) required for create-pool"
            exit 1
        fi

        log "Creating encrypted pool: $POOL_NAME"
        zpool create -f -o ashift=12 \
            -O compression=lz4 \
            -O atime=off \
            -O xattr=sa \
            -O acltype=posixacl \
            -O normalization=formD \
            -O encryption="$CIPHER" \
            -O keyformat="$KEYFORMAT" \
            -O keylocation="$KEYLOCATION" \
            -O mountpoint=none \
            -O canmount=off \
            "$POOL_NAME" "${EXTRA_ARGS[@]}"

        log "Pool created. Exporting and reimporting..."
        zpool export "$POOL_NAME"
        zpool import -d /dev/disk/by-id "$POOL_NAME"
        ;;

    create-dataset)
        if [ -z "$DATASET" ]; then
            error "Dataset name required (--dataset)"
            exit 1
        fi

        log "Creating encrypted dataset: $DATASET"
        zfs create -o encryption="$CIPHER" \
            -o keyformat="$KEYFORMAT" \
            -o keylocation="$KEYLOCATION" \
            -o mountpoint=/mnt/"${DATASET//\//_}" \
            "$DATASET"
        ;;

    change-key)
        if [ -z "$DATASET" ]; then
            error "Dataset name required (--dataset)"
            exit 1
        fi

        log "Changing key for dataset: $DATASET"
        zfs change-key "$DATASET"
        ;;

    load-key)
        if [ -z "$DATASET" ]; then
            error "Dataset name required (--dataset)"
            exit 1
        fi

        log "Loading key for dataset: $DATASET"
        zfs load-key "$DATASET"
        ;;

    unload-key)
        if [ -z "$DATASET" ]; then
            error "Dataset name required (--dataset)"
            exit 1
        fi

        log "Unloading key for dataset: $DATASET"
        zfs unload-key "$DATASET"
        ;;

    rekey)
        if [ -z "$DATASET" ]; then
            error "Dataset name required (--dataset)"
            exit 1
        fi

        log "Re-encrypting dataset: $DATASET"
        zfs change-key -l "$KEYLOCATION" -k "$KEYFORMAT" "$DATASET"
        ;;

    snapshot)
        if [ -z "$DATASET" ]; then
            error "Dataset name required (--dataset)"
            exit 1
        fi

        SNAP_NAME="${DATASET}@encrypted-$(date '+%Y%m%d-%H%M%S')"
        log "Creating encrypted snapshot: $SNAP_NAME"
        zfs snapshot "$SNAP_NAME"
        ;;

    send)
        if [ -z "$DATASET" ]; then
            error "Dataset name required (--dataset)"
            exit 1
        fi

        log "Sending encrypted dataset (raw): $DATASET"
        zfs send -w "$DATASET"
        ;;

    receive)
        if [ -z "$DATASET" ]; then
            error "Dataset name required (--dataset)"
            exit 1
        fi

        log "Receiving encrypted dataset (raw): $DATASET"
        zfs receive -w "$DATASET"
        ;;

    *)
        error "Unknown command: $COMMAND"
        exit 1
        ;;
esac

log "Done."