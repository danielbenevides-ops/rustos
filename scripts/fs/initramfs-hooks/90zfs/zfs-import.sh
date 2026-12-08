#!/bin/bash
# ZFS pool import script for initramfs

. /lib/dracut-lib.sh

# Wait for udev to settle
udevadm settle --timeout=30

# Import all pools with cachefile
if [ -f /etc/zfs/zpool.cache ]; then
    info "Importing ZFS pools from cache..."
    zpool import -c /etc/zfs/zpool.cache -aN 2>/dev/null || true
else
    info "No zpool.cache found, scanning for pools..."
    zpool import -aN 2>/dev/null || true
fi

# If root=ZFS= is specified, import that specific pool
if getargbool 1 rd.zfs.import -d rd.zfs.import= -n rd.zfs.import=; then
    pool=$(getarg rd.zfs.import=)
    info "Importing specified ZFS pool: $pool"
    zpool import -N "$pool" 2>/dev/null || true
fi

# Activate swap on ZFS
for swap in $(zfs list -H -o name -t volume | grep -E 'swap$'); do
    dev="/dev/zvol/$swap"
    if [ -b "$dev" ]; then
        info "Activating ZFS swap: $dev"
        swapon "$dev" 2>/dev/null || true
    fi
done

# Export zpool.cache for later use
zpool set cachefile=/etc/zfs/zpool.cache -a 2>/dev/null || true

exit 0