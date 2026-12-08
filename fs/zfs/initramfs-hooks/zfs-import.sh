#!/bin/sh
# ZFS initramfs hook - import ZFS pools during early boot
# This script runs in the initramfs before the root filesystem is mounted

set -e

PREREQ="mdadm dm cryptroot"

prereqs() {
    echo "$PREREQ"
}

case "$1" in
    prereqs)
        prereqs
        exit 0
        ;;
esac

. /scripts/functions

# Load ZFS modules
log_begin_msg "Loading ZFS modules"
modprobe -q zfs
modprobe -q spl
log_end_msg

# Wait for udev to settle
udevadm settle --timeout=30

# Import ZFS pools
log_begin_msg "Importing ZFS pools"
if zpool import -a -f -N 2>/dev/null; then
    log_end_msg
else
    log_end_msg
    # Non-fatal - pools might not exist yet
fi

# Mount ZFS filesystems that are needed for boot
log_begin_msg "Mounting ZFS filesystems"
if zfs mount -a 2>/dev/null; then
    log_end_msg
else
    log_end_msg
fi

exit 0