#!/bin/sh
# Mount virtual filesystems (sysfs, procfs, devtmpfs, tmpfs)

set -e

echo "Mounting virtual filesystems..."

# sysfs
mkdir -p /sysroot/sys
mount -t sysfs sysfs /sysroot/sys
echo "  sysfs mounted"

# procfs
mkdir -p /sysroot/proc
mount -t proc proc /sysroot/proc
echo "  procfs mounted"

# devtmpfs
mkdir -p /sysroot/dev
mount -t devtmpfs devtmpfs /sysroot/dev
echo "  devtmpfs mounted"

# devpts
mkdir -p /sysroot/dev/pts
mount -t devpts devpts /sysroot/dev/pts -o gid=5,mode=620
echo "  devpts mounted"

# tmpfs on /run
mkdir -p /sysroot/run
mount -t tmpfs tmpfs /sysroot/run -o mode=755,nosuid,nodev
echo "  tmpfs on /run mounted"

# tmpfs on /tmp
mkdir -p /sysroot/tmp
mount -t tmpfs tmpfs /sysroot/tmp -o mode=1777,nosuid,nodev
echo "  tmpfs on /tmp mounted"

# shm
mkdir -p /sysroot/dev/shm
mount -t tmpfs tmpfs /sysroot/dev/shm -o mode=1777,nosuid,nodev
echo "  tmpfs on /dev/shm mounted"

echo "Virtual filesystems mounted."