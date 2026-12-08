#!/bin/bash
# Early ZFS pool import (before udev settles)

. /lib/dracut-lib.sh

# Check if we have a ZFS root pool to import
if [ -f /run/initramfs/zfs-root-pool ]; then
    pool=$(cat /run/initramfs/zfs-root-pool)
    dataset=$(cat /run/initramfs/zfs-root-dataset)

    info "Early importing ZFS root pool: $pool"

    # Import the pool (don't mount yet)
    zpool import -N "$pool" 2>/dev/null || {
        # Try with cachefile
        if [ -f /etc/zfs/zpool.cache ]; then
            zpool import -c /etc/zfs/zpool.cache -N "$pool" 2>/dev/null || true
        fi
    }

    # If we have a hostid, ensure it's set
    if [ -f /etc/hostid ]; then
        hostid=$(cat /etc/hostid)
        info "Setting hostid: $hostid"
        # hostid is used by ZFS for pool identification
    fi
fi

exit 0