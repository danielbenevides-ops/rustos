#!/bin/sh
# Btrfs initramfs hook - scan and mount btrfs filesystems during early boot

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

# Load btrfs module
log_begin_msg "Loading btrfs module"
modprobe -q btrfs
log_end_msg

# Wait for udev to settle
udevadm settle --timeout=30

# Scan for btrfs filesystems
log_begin_msg "Scanning for btrfs filesystems"
btrfs device scan 2>/dev/null
log_end_msg

# Mount btrfs filesystems that are needed for boot
# This is typically handled by the root= parameter
# but we can pre-mount subvolumes if needed

exit 0