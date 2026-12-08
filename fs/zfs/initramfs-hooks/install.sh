#!/bin/bash
# ZFS initramfs install script for dracut/mkinitcpio
# Installs ZFS binaries, modules, and dependencies into initramfs

set -e

install() {
    local _bindir="/usr/sbin"
    local _libdir="/usr/lib"
    local _udevdir="/usr/lib/udev"

    # Install ZFS binaries
    for bin in zfs zpool zdb zstreamdump ztest zinject; do
        if [ -x "${_bindir}/${bin}" ]; then
            inst_binary "${_bindir}/${bin}"
        fi
    done

    # Install ZFS libraries
    for lib in libzfs.so* libzpool.so* libnvpair.so* libuutil.so* libavl.so*; do
        if [ -f "${_libdir}/${lib}" ]; then
            inst_libdir_file "${_libdir}/${lib}"
        fi
    done

    # Install ZFS kernel modules
    local _kver="${kernel_version:-$(uname -r)}"
    local _moddir="/lib/modules/${_kver}/kernel/fs/zfs"

    for module in zfs spl zunicode zzstd zlua zcommon icp; do
        if [ -f "${_moddir}/${module}.ko" ]; then
            inst_mod "${_moddir}/${module}.ko"
        elif [ -f "${_moddir}/${module}.ko.xz" ]; then
            inst_mod "${_moddir}/${module}.ko.xz"
        elif [ -f "${_moddir}/${module}.ko.zst" ]; then
            inst_mod "${_moddir}/${module}.ko.zst"
        fi
    done

    # Install udev rules
    inst_rules 69-zfs.rules
    inst_rules 90-zfs.rules

    # Install ZFS import hook
    inst_script "${moddir}/zfs-import.sh" "/scripts/zfs-import.sh"

    # Install ZFS module dependencies
    instmods zfs spl zunicode zzstd zlua zcommon icp

    # Ensure /etc/zfs exists
    inst_dir /etc/zfs

    # Copy zpool.cache if it exists
    if [ -f /etc/zfs/zpool.cache ]; then
        inst_file /etc/zfs/zpool.cache /etc/zfs/zpool.cache
    fi

    # Copy hostid if it exists
    if [ -f /etc/hostid ]; then
        inst_file /etc/hostid /etc/hostid
    elif [ -f /var/lib/zfs/hostid ]; then
        inst_file /var/lib/zfs/hostid /etc/hostid
    fi
}

installkernel() {
    local _kver="${kernel_version:-$(uname -r)}"
    local _moddir="/lib/modules/${_kver}/kernel/fs/zfs"

    for module in zfs spl zunicode zzstd zlua zcommon icp; do
        if [ -f "${_moddir}/${module}.ko" ]; then
            instmod "${module}"
        fi
    done
}