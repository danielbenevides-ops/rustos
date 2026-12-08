#!/bin/bash
# btrfs device scan script for initramfs

. /lib/dracut-lib.sh

# Wait for udev to settle
udevadm settle --timeout=30

# Scan for btrfs filesystems
info "Scanning for btrfs filesystems..."
btrfs device scan 2>/dev/null || true

# If root=btrfs is specified, find the device
root=$(getarg root=)
rootflags=$(getarg rootflags=)

if [[ "$root" == btrfs:* ]] || [[ "$root" == UUID=* ]] || [[ "$root" == LABEL=* ]]; then
    # Let the mount script handle it
    :
elif [[ "$root" == /dev/* ]]; then
    # Check if it's a btrfs device
    if blkid -o value -s TYPE "$root" 2>/dev/null | grep -q btrfs; then
        info "Found btrfs root device: $root"
        echo "$root" > /run/initramfs/btrfs-root
        echo "$rootflags" > /run/initramfs/btrfs-rootflags
    fi
fi

# Handle subvol= parameter
subvol=$(getarg subvol=)
if [ -n "$subvol" ]; then
    echo "$subvol" > /run/initramfs/btrfs-subvol
fi

# Handle subvolid= parameter
subvolid=$(getarg subvolid=)
if [ -n "$subvolid" ]; then
    echo "$subvolid" > /run/initramfs/btrfs-subvolid
fi

exit 0