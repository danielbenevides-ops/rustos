#!/bin/sh
# Mount root filesystem

set -e

echo "Mounting root filesystem..."

# Root device can be specified in multiple ways
ROOT_DEV="${ROOT:-/dev/sda1}"
ROOT_FSTYPE="${ROOTFSTYPE:-auto}"
ROOT_FLAGS="${ROOTFLAGS:-defaults}"

# If root=UUID=xxx or root=LABEL=xxx, resolve it
case "$ROOT_DEV" in
    UUID=*|LABEL=*|PARTUUID=*|PARTLABEL=*)
        ROOT_DEV=$(blkid -t "$ROOT_DEV" -o device 2>/dev/null | head -1)
        if [ -z "$ROOT_DEV" ]; then
            echo "Error: Could not resolve root device: $ROOT_DEV"
            exit 1
        fi
        ;;
esac

echo "  Mounting $ROOT_DEV on /sysroot ($ROOT_FSTYPE)"

# Create mount point
mkdir -p /sysroot

# Mount root filesystem
if [ "$ROOT_FSTYPE" = "auto" ]; then
    mount -o "$ROOT_FLAGS" "$ROOT_DEV" /sysroot
else
    mount -t "$ROOT_FSTYPE" -o "$ROOT_FLAGS" "$ROOT_DEV" /sysroot
fi

echo "Root filesystem mounted."

# Verify mount
if ! mountpoint -q /sysroot; then
    echo "Error: /sysroot is not a mountpoint"
    exit 1
fi

# Check for /sbin/init or /bin/init
if [ ! -x /sysroot/sbin/init ] && [ ! -x /sysroot/bin/init ] && [ ! -x /sysroot/init ]; then
    echo "Warning: No init found in root filesystem"
fi