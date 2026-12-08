#!/bin/bash
# Common initramfs hooks for ZFS and btrfs
# This script generates a unified initramfs with both filesystem support

set -e

# Configuration
KERNEL_VERSION="${1:-$(uname -r)}"
OUTPUT_DIR="/boot"
INITRAMFS_NAME="initramfs-${KERNEL_VERSION}.img"

# Detect which filesystems are needed
NEED_ZFS=false
NEED_BTRFS=false

# Check for ZFS pools
if command -v zpool >/dev/null 2>&1 && zpool list -H 2>/dev/null | grep -q .; then
    NEED_ZFS=true
fi

# Check for btrfs mounts
if findmnt -t btrfs -n >/dev/null 2>&1; then
    NEED_BTRFS=true
fi

# Check kernel command line for root filesystem type
if grep -q "root=ZFS" /proc/cmdline 2>/dev/null; then
    NEED_ZFS=true
fi

if grep -q "rootflags=subvol=" /proc/cmdline 2>/dev/null; then
    NEED_BTRFS=true
fi

echo "Building initramfs for kernel $KERNEL_VERSION"
echo "ZFS support: $NEED_ZFS"
echo "btrfs support: $NEED_BTRFS"

# Build dracut command
DRACUT_CMD="dracut --force --kver $KERNEL_VERSION"

if [[ "$NEED_ZFS" == "true" ]]; then
    DRACUT_CMD+=" --add zfs"
    # Include zpool.cache
    if [[ -f /etc/zfs/zpool.cache ]]; then
        DRACUT_CMD+=" --install /etc/zfs/zpool.cache"
    fi
    # Include hostid
    if [[ -f /etc/hostid ]]; then
        DRACUT_CMD+=" --install /etc/hostid"
    elif [[ -f /var/lib/zfs/hostid ]]; then
        DRACUT_CMD+=" --install /var/lib/zfs/hostid"
    fi
fi

if [[ "$NEED_BTRFS" == "true" ]]; then
    DRACUT_CMD+=" --add btrfs"
fi

# Always include basic modules
DRACUT_CMD+=" --add kernel-network-modules"
DRACUT_CMD+=" --add lvm"
DRACUT_CMD+=" --add mdraid"
DRACUT_CMD+=" --add crypt"
DRACUT_CMD+=" --add dm"

# Output file
DRACUT_CMD+=" $OUTPUT_DIR/$INITRAMFS_NAME"

echo "Executing: $DRACUT_CMD"
eval "$DRACUT_CMD"

# Create symlink
ln -sf "$INITRAMFS_NAME" "$OUTPUT_DIR/initramfs.img"

echo "Initramfs built successfully: $OUTPUT_DIR/$INITRAMFS_NAME"