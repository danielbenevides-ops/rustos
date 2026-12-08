# x86_64 Architecture Support

## Overview
This directory contains architecture-specific configuration and scripts for building Rust kernel modules on x86_64.

## Files
- `config.rust` - Kernel configuration fragment for x86_64 Rust support

## Building for x86_64

### Native Build
```bash
# Using the root Makefile
make ARCH=x86_64 build

# Using kbuild directly
make -C /lib/modules/$(uname -r)/build M=$(pwd)/../templates/driver ARCH=x86_64 modules

# Using Cargo
cd templates/driver && cargo build --target x86_64-unknown-linux-gnu \
  -Z build-std=core,alloc \
  -Z build-std-features=panic_immediate_abort
```

### Cross-compilation from other architectures
```bash
# From ARM64 host
make ARCH=x86_64 CROSS_COMPILE=x86_64-linux-gnu- build
```

## Kernel Configuration Requirements
The following kernel config options must be enabled:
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
CONFIG_X86_64=y
```

## Testing with QEMU
```bash
# Start QEMU with GDB stub
make qemu-x86_64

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

# Enroll MOK for Secure Boot
make sign-enroll-mok
```

## Architecture-Specific Notes
- Uses `x86_64-unknown-linux-gnu` Rust target
- Linker script: `kernel.ld` (ELF64 x86-64)
- Default serial console: `ttyS0`
- KGDB port: 1234
- Supports KVM acceleration in QEMU