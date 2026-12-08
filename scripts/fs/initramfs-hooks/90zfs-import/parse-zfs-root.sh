#!/bin/bash
# Parse ZFS root parameter from kernel command line

. /lib/dracut-lib.sh

# Check for ZFS root
root=$(getarg root=)
if [[ "$root" == ZFS=* ]]; then
    dataset="${root#ZFS=}"
    pool="${dataset%%/*}"

    # Store for early import
    echo "$pool" > /run/initramfs/zfs-root-pool
    echo "$dataset" > /run/initramfs/zfs-root-dataset

    info "ZFS root detected: pool=$pool, dataset=$dataset"

    # Force zfs module load
    modprobe zfs 2>/dev/null || true
fi