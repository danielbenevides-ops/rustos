#!/bin/bash
# btrfs filesystem mount script for initramfs (pre-pivot)

. /lib/dracut-lib.sh

# Get root device and flags
root=$(getarg root=)
rootflags=$(getarg rootflags=)
subvol=$(getarg subvol=)
subvolid=$(getarg subvolid=)

# Read from scan script if available
[ -f /run/initramfs/btrfs-root ] && root=$(cat /run/initramfs/btrfs-root)
[ -f /run/initramfs/btrfs-rootflags ] && rootflags=$(cat /run/initramfs/btrfs-rootflags)
[ -f /run/initramfs/btrfs-subvol ] && subvol=$(cat /run/initramfs/btrfs-subvol)
[ -f /run/initramfs/btrfs-subvolid ] && subvolid=$(cat /run/initramfs/btrfs-subvolid)

# Handle btrfs root
if [ -n "$root" ] && blkid -o value -s TYPE "$root" 2>/dev/null | grep -q btrfs; then
    info "Mounting btrfs root: $root"

    # Build mount options
    opts="defaults"
    [ -n "$rootflags" ] && opts="$opts,$rootflags"
    [ -n "$subvol" ] && opts="$opts,subvol=$subvol"
    [ -n "$subvolid" ] && opts="$opts,subvolid=$subvolid"

    # Mount root
    mkdir -p /sysroot
    mount -t btrfs -o "$opts" "$root" /sysroot 2>/dev/null || {
        # Try without subvol if failed
        mount -t btrfs -o "$opts" "$root" /sysroot 2>/dev/null || true
    }

    # Verify mount
    if mountpoint -q /sysroot; then
        info "btrfs root mounted successfully"
    else
        warn "Failed to mount btrfs root"
    fi
fi

exit 0