#!/bin/bash
# Mount RustOS Recovery ISO for inspection

set -euo pipefail

ISO_FILE=""
MOUNT_POINT="/mnt/iso"
READ_ONLY=true

usage() {
    cat <<EOF
Usage: mount-iso.sh [OPTIONS] ISO_FILE [MOUNT_POINT]

Options:
  -w, --read-write    Mount read-write (default: read-only)
  -u, --unmount       Unmount ISO
  -h, --help          Show this help

Examples:
  mount-iso.sh rustos-recovery.iso
  mount-iso.sh rustos-recovery.iso /mnt/custom
  mount-iso.sh -u /mnt/iso
EOF
}

while [[ $# -gt 0 ]]; do
    case $1 in
        -w|--read-write) READ_ONLY=false; shift ;;
        -u|--unmount) 
            MOUNT_POINT="${2:-/mnt/iso}"
            echo "Unmounting $MOUNT_POINT..."
            umount "$MOUNT_POINT" 2>/dev/null || true
            umount "$MOUNT_POINT/live" 2>/dev/null || true
            rmdir "$MOUNT_POINT" 2>/dev/null || true
            echo "Done"
            exit 0
            ;;
        -h|--help) usage; exit 0 ;;
        *)
            if [[ -z "$ISO_FILE" ]]; then
                ISO_FILE="$1"
            elif [[ -z "$MOUNT_POINT" ]]; then
                MOUNT_POINT="$1"
            else
                echo "Too many arguments"
                usage
                exit 1
            fi
            shift
            ;;
    esac
done

[[ -z "$ISO_FILE" ]] && { usage; exit 1; }
[[ ! -f "$ISO_FILE" ]] && { echo "ISO file not found: $ISO_FILE"; exit 1; }

mkdir -p "$MOUNT_POINT"

echo "Mounting $ISO_FILE to $MOUNT_POINT..."

if [[ "$READ_ONLY" == "true" ]]; then
    mount -o loop,ro "$ISO_FILE" "$MOUNT_POINT"
else
    mount -o loop,rw "$ISO_FILE" "$MOUNT_POINT"
fi

# Also mount squashfs if present
if [[ -f "$MOUNT_POINT/live/filesystem.squashfs" ]]; then
    mkdir -p "$MOUNT_POINT/live-root"
    mount -o loop,ro "$MOUNT_POINT/live/filesystem.squashfs" "$MOUNT_POINT/live-root"
    echo "Squashfs mounted at $MOUNT_POINT/live-root"
fi

echo "ISO mounted at $MOUNT_POINT"
echo ""
echo "Contents:"
ls -la "$MOUNT_POINT"
echo ""
if [[ -d "$MOUNT_POINT/live-root" ]]; then
    echo "Live root contents:"
    ls -la "$MOUNT_POINT/live-root"
fi