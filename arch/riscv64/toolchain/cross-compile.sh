#!/bin/bash
# Cross-compilation environment setup for riscv64-linux-musl
# Source this file to set up the cross-compilation environment

set -euo pipefail

# Architecture
export TARGET_ARCH=riscv64
export TARGET_LIBC=musl
export TARGET_TRIPLE=riscv64-linux-musl
export TARGET_RUST=riscv64gc-unknown-linux-musl

# Cross-compiler prefix
export CROSS_COMPILE=riscv64-linux-musl-

# Compiler
export CC=riscv64-linux-musl-gcc
export CXX=riscv64-linux-musl-g++
export AR=riscv64-linux-musl-ar
export NM=riscv64-linux-musl-nm
export RANLIB=riscv64-linux-musl-ranlib
export STRIP=riscv64-linux-musl-strip
export OBJCOPY=riscv64-linux-musl-objcopy
export OBJDUMP=riscv64-linux-musl-objdump
export READELF=riscv64-linux-musl-readelf

# Flags
export CFLAGS="-O2 -pipe -fno-plt -fexceptions -fstack-protector-strong -fstack-clash-protection -march=rv64gc -mabi=lp64d"
export CXXFLAGS="-O2 -pipe -fno-plt -fexceptions -fstack-protector-strong -fstack-clash-protection -march=rv64gc -mabi=lp64d"
export LDFLAGS="-Wl,-O1,--sort-common,--as-needed,-z,relro,-z,now"
export CPPFLAGS=""

# Rust
export CARGO_TARGET_RISCV64GC_UNKNOWN_LINUX_MUSL_LINKER=riscv64-linux-musl-gcc
export CARGO_TARGET_RISCV64GC_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-C target-cpu=generic-rv64 -C target-feature=+m,+a,+f,+d,+c -C linker=clang -C link-arg=-fuse-ld=lld -C opt-level=2"
export RUSTFLAGS="-C target-cpu=generic-rv64 -C target-feature=+m,+a,+f,+d,+c -C linker=clang -C link-arg=-fuse-ld=lld -C opt-level=2"

# pkg-config
export PKG_CONFIG_PATH="/usr/riscv64-linux-musl/lib/pkgconfig:/usr/riscv64-linux-musl/share/pkgconfig"
export PKG_CONFIG_LIBDIR="/usr/riscv64-linux-musl/lib/pkgconfig:/usr/riscv64-linux-musl/share/pkgconfig"
export PKG_CONFIG=riscv64-linux-musl-pkg-config

# QEMU user-mode
export QEMU_USER=qemu-riscv64
export QEMU_USER_STATIC=qemu-riscv64-static

# Sysroot
export SYSROOT=/usr/riscv64-linux-musl
export CMAKE_SYSROOT=/usr/riscv64-linux-musl

# Go
export GOARCH=riscv64
export GOOS=linux
export CGO_ENABLED=1
export CC_FOR_TARGET=riscv64-linux-musl-gcc

echo "Cross-compilation environment for riscv64-linux-musl loaded"
echo "CC: $CC"
echo "SYSROOT: $SYSROOT"