#!/bin/bash
# Btrfs initramfs install script for dracut/mkinitcpio

set -e

install() {
    local _bindir="/usr/sbin"
    local _libdir="/usr/lib"

    # Install btrfs binaries
    for bin in btrfs btrfsck btrfs-debug-tree btrfs-find-root btrfs-image btrfs-map-logical btrfs-show-super btrfs-zero-log; do
        if [ -x "${_bindir}/${bin}" ]; then
            inst_binary "${_bindir}/${bin}"
        fi
    done

    # Install btrfs libraries
    for lib in libbtrfs.so* libbtrfsutil.so*; do
        if [ -f "${_libdir}/${lib}" ]; then
            inst_libdir_file "${_libdir}/${lib}"
        fi
    done

    # Install btrfs kernel module
    local _kver="${kernel_version:-$(uname -r)}"
    local _moddir="/lib/modules/${_kver}/kernel/fs/btrfs"

    if [ -f "${_moddir}/btrfs.ko" ]; then
        inst_mod "${_moddir}/btrfs.ko"
    elif [ -f "${_moddir}/btrfs.ko.xz" ]; then
        inst_mod "${_moddir}/btrfs.ko.xz"
    elif [ -f "${_moddir}/btrfs.ko.zst" ]; then
        inst_mod "${_moddir}/btrfs.ko.zst"
    fi

    # Install udev rules
    inst_rules 64-btrfs.rules

    # Install btrfs scan hook
    inst_script "${moddir}/btrfs-scan.sh" "/scripts/btrfs-scan.sh"

    # Install module dependencies
    instmods btrfs xor raid6_pq libcrc32c crc32c_generic

    # Ensure /etc/btrfs exists
    inst_dir /etc/btrfs
}

installkernel() {
    instmods btrfs
}