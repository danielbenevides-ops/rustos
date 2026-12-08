#!/bin/bash
# Cross-compilation environment setup for aarch64-linux-musl
# Source this file to set up the cross-compilation environment

set -euo pipefail

# Architecture
export TARGET_ARCH=aarch64
export TARGET_LIBC=musl
export TARGET_TRIPLE=aarch64-linux-musl
export TARGET_RUST=aarch64-unknown-linux-musl

# Cross-compiler prefix
export CROSS_COMPILE=aarch64-linux-musl-

# Compiler
export CC=aarch64-linux-musl-gcc
export CXX=aarch64-linux-musl-g++
export AR=aarch64-linux-musl-ar
export NM=aarch64-linux-musl-nm
export RANLIB=aarch64-linux-musl-ranlib
export STRIP=aarch64-linux-musl-strip
export OBJCOPY=aarch64-linux-musl-objcopy
export OBJDUMP=aarch64-linux-musl-objdump
export READELF=aarch64-linux-musl-readelf

# Flags
export CFLAGS="-O2 -pipe -fno-plt -fexceptions -fstack-protector-strong -fstack-clash-protection -fcf-protection"
export CXXFLAGS="-O2 -pipe -fno-plt -fexceptions -fstack-protector-strong -fstack-clash-protection -fcf-protection"
export LDFLAGS="-Wl,-O1,--sort-common,--as-needed,-z,relro,-z,now"
export CPPFLAGS=""

# Rust
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=aarch64-linux-musl-gcc
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-C target-feature=+neon,+fp-armv8,+strict-align -C linker=clang -C link-arg=-fuse-ld=lld -C opt-level=2"
export RUSTFLAGS="-C target-feature=+neon,+fp-armv8,+strict-align -C linker=clang -C link-arg=-fuse-ld=lld -C opt-level=2"

# pkg-config
export PKG_CONFIG_PATH="/usr/aarch64-linux-musl/lib/pkgconfig:/usr/aarch64-linux-musl/share/pkgconfig"
export PKG_CONFIG_LIBDIR="/usr/aarch64-linux-musl/lib/pkgconfig:/usr/aarch64-linux-musl/share/pkgconfig"
export PKG_CONFIG=aarch64-linux-musl-pkg-config

# QEMU user-mode
export QEMU_USER=qemu-aarch64
export QEMU_USER_STATIC=qemu-aarch64-static

# Sysroot
export SYSROOT=/usr/aarch64-linux-musl
export CMAKE_SYSROOT=/usr/aarch64-linux-musl

# Go
export GOARCH=arm64
export GOOS=linux
export CGO_ENABLED=1
export CC_FOR_TARGET=aarch64-linux-musl-gcc

echo "Cross-compilation environment for aarch64-linux-musl loaded"
echo "CC: $CC"
echo "SYSROOT: $SYSROOT"