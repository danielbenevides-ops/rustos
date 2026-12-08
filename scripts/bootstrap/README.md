# ARM64/RISC-V Cross-Compilation Bootstrap

This directory contains scripts to set up a complete cross-compilation environment for ARM64 (aarch64) and RISC-V (riscv64) targets.

## Directory Structure

```
scripts/bootstrap/
├── bootstrap.sh              # Main entry point
├── 01-musl-cross-make.sh     # musl cross-compilation toolchain
├── 02-gcc-cross.sh           # GCC cross-compiler (binutils, gcc, glibc/musl)
├── 03-linux-kernel.sh        # Linux kernel cross-compile
├── 04-busybox.sh             # BusyBox cross-compile
├── 05-xbps-cross.sh          # xbps cross-compile + rustup targets
├── 06-qemu-user.sh           # QEMU user-mode static binaries
├── 07-chroot-setup.sh        # chroot with qemu-user for aarch64/riscv64
├── 08-mkiso-arm64.sh         # mkiso profile for ARM64 (u-boot + GRUB + DTB)
├── 09-mkiso-riscv64.sh       # mkiso profile for RISC-V64 (OpenSBI + u-boot)
├── 10-qemu-test.sh           # QEMU test (virt machine + UEFI)
├── 11-pkg-repo.sh            # Package repository for arm64/riscv64
├── 12-cross-build-packages.sh # Cross-build all 17 base packages
└── 13-ci-integration.sh      # CI integration for cross-build
```

## Usage

```bash
# Run full bootstrap
./bootstrap.sh

# Run specific step
./01-musl-cross-make.sh
./02-gcc-cross.sh
# etc.
```

## Target Architectures

- **aarch64** (ARM64): musl, glibc
- **riscv64**: musl, glibc

## Prerequisites

- Host: x86_64 Linux
- Required packages: git, make, gcc, flex, bison, bc, openssl-devel, libelf-devel, python3
- For QEMU: qemu-user-static, qemu-system-aarch64, qemu-system-riscv64