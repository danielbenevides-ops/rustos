# RISC-V 64-bit (riscv64) Architecture Support

## Overview
This directory contains architecture-specific configuration and scripts for building Rust kernel modules on RISC-V 64-bit.

## Files
- `config.rust` - Kernel configuration fragment for RISC-V Rust support

## Building for RISC-V

### Cross-compilation from x86_64
```bash
# Install cross-compilation toolchain
# Ubuntu/Debian:
sudo apt install gcc-riscv64-linux-gnu libc6-dev-riscv64-cross linux-libc-dev-riscv64-cross

# Fedora:
sudo dnf install gcc-riscv64-linux-gnu glibc-devel.riscv64 kernel-headers.riscv64

# Build using root Makefile
make ARCH=riscv64 CROSS_COMPILE=riscv64-linux-gnu- build

# Using kbuild directly
make -C /path/to/riscv/kernel M=$(pwd)/../templates/driver ARCH=riscv CROSS_COMPILE=riscv64-linux-gnu- modules

# Using Cargo
cd templates/driver && cargo build --target riscv64gc-unknown-linux-gnu \
  -Z build-std=core,alloc \
  -Z build-std-features=panic_immediate_abort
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
CONFIG_RISCV=y
CONFIG_64BIT=y
CONFIG_MMU=y
CONFIG_RISCV_ISA_C=y
```

## Testing with QEMU
```bash
# Start QEMU with GDB stub
make qemu-riscv64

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
- Uses `riscv64gc-unknown-linux-gnu` Rust target
- Linker script: `kernel_riscv64.ld` (ELF64 little-endian RISC-V)
- Default serial console: `ttyS0`
- KGDB port: 1234
- QEMU machine type: `virt`
- CPU model: `rv64gcb`
- Kernel image: `arch/riscv/boot/Image`
- Requires `qemu-system-riscv64` package
- RISC-V extensions: `rv64gcb` (GCB = General, Compressed, Bit-manipulation)

## Cross-Compilation Toolchain
```bash
# Ubuntu/Debian
sudo apt-get install -y \
  gcc-riscv64-linux-gnu \
  libc6-dev-riscv64-cross \
  linux-libc-dev-riscv64-cross \
  qemu-system-riscv64 \
  qemu-user-static \
  binfmt-support

# Verify toolchain
riscv64-linux-gnu-gcc --version

# Rust target
rustup target add riscv64gc-unknown-linux-gnu
```

## Known Issues
- RISC-V Rust support in kernel is newer, may require mainline kernel
- Some kernel APIs may not be fully stabilized for RISC-V
- QEMU TCG mode may be slow; KVM acceleration requires RISC-V host hardware
- Ensure kernel has `CONFIG_RISCV_ISA_V=y` for vector extension support if needed