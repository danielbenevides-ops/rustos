#!/bin/bash
# ZFS filesystem mount script for initramfs (pre-pivot)

. /lib/dracut-lib.sh

# Get root filesystem from kernel command line
root=$(getarg root=)
rootflags=$(getarg rootflags=)

# Handle ZFS root
if [[ "$root" == ZFS=* ]]; then
    dataset="${root#ZFS=}"
    info "Mounting ZFS root dataset: $dataset"

    # Ensure pool is imported
    pool="${dataset%%/*}"
    zpool import -N "$pool" 2>/dev/null || true

    # Mount the root dataset
    zfs mount "$dataset" 2>/dev/null || {
        # Try with mountpoint property
        mountpoint=$(zfs get -H -o value mountpoint "$dataset" 2>/dev/null)
        if [ "$mountpoint" != "none" ] && [ "$mountpoint" != "-" ]; then
            mkdir -p "/sysroot$mountpoint"
            mount -t zfs "$dataset" "/sysroot$mountpoint" -o "$rootflags" 2>/dev/null || true
        fi
    }

    # Mount all other datasets
    zfs mount -a 2>/dev/null || true

    # Set root for switch_root
    echo "$dataset" > /run/initramfs/zfs-root
fi

# Handle ZFS bootfs property
bootfs=$(zpool get -H -o value bootfs 2>/dev/null | head -1)
if [ -n "$bootfs" ] && [ "$bootfs" != "-" ]; then
    info "Mounting ZFS bootfs: $bootfs"
    zfs mount "$bootfs" 2>/dev/null || true
fi

exit 0