# ARM64 (aarch64) Architecture Support

## Overview
This directory contains architecture-specific configuration and scripts for building Rust kernel modules on ARM64.

## Files
- `config.rust` - Kernel configuration fragment for ARM64 Rust support

## Building for ARM64

### Cross-compilation from x86_64
```bash
# Install cross-compilation toolchain
# Ubuntu/Debian:
sudo apt install gcc-aarch64-linux-gnu libc6-dev-arm64-cross linux-libc-dev-arm64-cross

# Fedora:
sudo dnf install gcc-aarch64-linux-gnu glibc-devel.aarch64 kernel-headers.aarch64

# Build using root Makefile
make ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- build

# Using kbuild directly
make -C /path/to/arm64/kernel M=$(pwd)/../templates/driver ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- modules

# Using Cargo
cd templates/driver && cargo build --target aarch64-unknown-linux-gnu \
  -Z build-std=core,alloc \
  -Z build-std-features=panic_immediate_abort
```

### Native Build (on ARM64 hardware)
```bash
make ARCH=arm64 build
```

## Kernel Configuration Requirements
```
CONFIG_RUST=y
CONFIG_RUST_PROC_MACRO=y
CONFIG_RUST_MODULES=y
CONFIG_MODULES=y
CONFIG_MODULE_SIG=y
CONFIG_MODULE_SIG_ALL=y
CONFIG_MODULE_SIG_SHA512=y
CONFIG_DEBUG_INFO=y
CONFIG_KGDB=y
CONFIG_KGDB_SERIAL_CONSOLE=y
CONFIG_ARM64=y
CONFIG_ARM64_64K_PAGES=y
CONFIG_ARM64_VA_BITS=48
```

## Testing with QEMU
```bash
# Start QEMU with GDB stub
make qemu-arm64

# In another terminal
gdb vmlinux
(gdb) target remote :1234
```

## Module Signing
```bash
# Generate keys
make sign-generate-keys

# Sign modules
make sign
```

## Architecture-Specific Notes
- Uses `aarch64-unknown-linux-gnu` Rust target
- Linker script: `kernel_aarch64.ld` (ELF64 little-endian ARM64)
- Default serial console: `ttyAMA0`
- KGDB port: 1234
- QEMU machine type: `virt,gic-version=3`
- CPU model: `cortex-a57`
- Kernel image: `arch/arm64/boot/Image` (not bzImage)
- Requires `qemu-system-aarch64` package

## Cross-Compilation Toolchain
```bash
# Ubuntu/Debian
sudo apt-get install -y \
  gcc-aarch64-linux-gnu \
  libc6-dev-arm64-cross \
  linux-libc-dev-arm64-cross \
  qemu-system-arm \
  qemu-user-static \
  binfmt-support

# Verify toolchain
aarch64-linux-gnu-gcc --version
```