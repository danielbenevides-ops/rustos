#!/bin/bash
# dracut module for btrfs support

check() {
    # Check if btrfs tools are available
    require_binaries btrfs btrfsck mkfs.btrfs || return 1

    # Check if btrfs kernel module is available
    if ! grep -q "^btrfs " /proc/filesystems 2>/dev/null; then
        modprobe btrfs 2>/dev/null || return 1
    fi

    return 0
}

depends() {
    echo "systemd udev-rules"
    return 0
}

installkernel() {
    # Install btrfs kernel module
    instmods btrfs xor raid6_pq libcrc32c crc32c_generic
}

install() {
    # Install btrfs binaries
    inst_multiple btrfs btrfsck mkfs.btrfs btrfstune btrfs-image btrfs-select-super

    # Install libraries
    inst_libdir_file "libbtrfs*.so*"
    inst_libdir_file "libbtrfsutil*.so*"

    # Install udev rules
    inst_rules 64-btrfs.rules

    # Install btrfs scan script
    inst_hook pre-mount 10 "$moddir/btrfs-scan.sh"
    inst_hook pre-pivot 99 "$moddir/btrfs-mount.sh"

    # Install systemd units
    inst_multiple \
        /usr/lib/systemd/system/btrfs-scan.service \
        /usr/lib/systemd/system/btrfs-scrub@.service \
        /usr/lib/systemd/system/btrfs-balance@.service
}