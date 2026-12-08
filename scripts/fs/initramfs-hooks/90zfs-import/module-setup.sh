#!/bin/bash
# dracut module for early ZFS pool import (before root mount)

check() {
    require_binaries zpool zfs || return 1
    return 0
}

depends() {
    echo "90zfs"
    return 0
}

installkernel() {
    instmods zfs spl zunicode zavl zcommon znvpair zlib icp
}

install() {
    # Early import hook - runs before pre-mount
    inst_hook cmdline 10 "$moddir/parse-zfs-root.sh"
    inst_hook pre-udev 20 "$moddir/early-zfs-import.sh"
}

# This module ensures ZFS pools are imported as early as possible
# for systems with root on ZFS