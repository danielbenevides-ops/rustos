#!/bin/bash
# dracut module for ZFS support

check() {
    # Check if ZFS tools are available
    require_binaries zpool zfs || return 1

    # Check if ZFS kernel modules are available
    if ! grep -q "^zfs " /proc/filesystems 2>/dev/null; then
        # Try to load modules
        modprobe zfs 2>/dev/null || return 1
    fi

    return 0
}

depends() {
    echo "systemd udev-rules"
    return 0
}

installkernel() {
    # Install ZFS kernel modules
    instmods zfs spl zunicode zavl zcommon znvpair zlib icp
}

install() {
    # Install ZFS binaries
    inst_multiple zpool zfs zdb zstreamdump zinject

    # Install libraries
    inst_libdir_file "libzfs*.so*"
    inst_libdir_file "libnvpair*.so*"
    inst_libdir_file "libuutil*.so*"
    inst_libdir_file "libzpool*.so*"
    inst_libdir_file "libzfs_core*.so*"

    # Install udev rules
    inst_rules 60-zvol.rules
    inst_rules 69-vdev.rules
    inst_rules 90-zfs.rules

    # Install zpool.cache
    if [ -f /etc/zfs/zpool.cache ]; then
        inst_file /etc/zfs/zpool.cache /etc/zfs/zpool.cache
    fi

    # Install ZFS import script
    inst_hook pre-mount 10 "$moddir/zfs-import.sh"
    inst_hook pre-pivot 99 "$moddir/zfs-mount.sh"

    # Install systemd units
    inst_multiple \
        /usr/lib/systemd/system/zfs-import.target \
        /usr/lib/systemd/system/zfs-import-scan.service \
        /usr/lib/systemd/system/zfs-import-cache.service \
        /usr/lib/systemd/system/zfs-volume.target \
        /usr/lib/systemd/system/zfs-mount.service \
        /usr/lib/systemd/system/zfs-share.service \
        /usr/lib/systemd/system/zfs-zed.service

    # Install zfs-import-generator
    inst_multiple /usr/lib/systemd/system-generators/zfs-import-generator

    # Add hostid if available
    if [ -f /etc/hostid ]; then
        inst_file /etc/hostid
    fi
}