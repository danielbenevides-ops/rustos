# Rust-for-Linux Kernel Development Setup

A complete development environment for writing Rust kernel modules for the Linux kernel.
Supports x86_64, ARM64 (aarch64), and RISC-V 64-bit architectures.

## Features

- 🦀 **Rust Module Templates** - Driver, Filesystem, Network, Character Device
- 🔧 **Bindgen Automation** - Automatic Rust bindings generation from kernel headers
- 🏗️ **Build System Integration** - Kbuild and Cargo support
- 🔐 **Module Signing** - MOK/Secure Boot compatible signing
- 📦 **Out-of-Tree Workflow** - Complete development workflow
- 🎯 **Cross-Compilation** - x86_64, ARM64, RISC-V64
- 🧪 **Testing Framework** - ktest and kselftest integration
- 🐛 **Debugging** - KGDB, QEMU + GDB
- 🚀 **CI/CD Pipeline** - GitHub Actions for automated testing

## Quick Start

### Prerequisites

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.cargo/env

# Add targets
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu riscv64gc-unknown-linux-gnu

# Install bindgen
cargo install bindgen-cli --locked

# Install kernel headers (Ubuntu/Debian)
sudo apt install linux-headers-$(uname -r) build-essential

# Or use Rust-for-Linux kernel
git clone https://github.com/Rust-for-Linux/linux
cd linux && make rustavailable
```

### Build Your First Module

```bash
# Clone this repository
git clone <this-repo> rustos
cd rustos/kernel

# Build all templates
make build

# Or build specific module
make MODULE=driver build

# Cross-compile for ARM64
make ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- build

# Run tests
make test

# Sign modules (for Secure Boot)
make sign
```

## Project Structure

```
rustos/kernel/
├── Cargo.toml                 # Workspace configuration
├── kernel.ld                  # Linker script (x86_64)
├── kernel_aarch64.ld          # Linker script (ARM64)
├── kernel_riscv64.ld          # Linker script (RISC-V)
├── templates/
│   ├── driver/               # Character/block driver template
│   ├── filesystem/           # Filesystem template
│   ├── net/                  # Network driver template
│   └── char/                 # Character device template
├── bindgen/
│   ├── generate_bindings.py  # Bindgen automation script
│   └── bindgen.toml          # Bindgen configuration
├── build/
│   ├── Makefile              # Main build Makefile
│   └── kbuild.mk             # Kbuild integration
├── signing/
│   ├── sign_module.sh        # Module signing script
│   ├── generate_keys.sh      # Key generation
│   └── Makefile              # Signing Makefile
├── workflow/
│   └── out_of_tree_workflow.md
├── cross/
│   ├── cross_compile.toml    # Cross-compilation config
│   ├── cross_build.sh        # Cross-build script
│   └── Dockerfile.cross      # Docker for cross-compilation
├── testing/
│   ├── Cargo.toml            # Test framework
│   ├── src/lib.rs            # ktest/kselftest integration
│   └── kselftest_runner.sh   # Kselftest runner
├── debugging/
│   ├── kgdb_setup.sh         # KGDB setup
│   ├── qemu_debug.sh         # QEMU + GDB debugging
│   └── rust_gdb.py           # GDB Python pretty printers
└── .github/
    ├── workflows/
    │   └── rust-kernel.yml   # CI/CD pipeline
    └── actions/
        └── setup-kernel/     # Reusable kernel setup action
```

## Module Templates

### Driver Template (`templates/driver/`)
A complete character/block driver example with:
- Device registration
- File operations (open, read, write, ioctl, poll)
- Module lifecycle (init/exit)
- Power management hooks

### Filesystem Template (`templates/filesystem/`)
In-memory filesystem example with:
- Superblock operations
- Inode/dentry operations
- Directory operations
- VFS integration

### Network Template (`templates/net/`)
Virtual ethernet driver example with:
- Netdevice operations
- Packet TX/RX
- Ethtool operations
- Veth pair support

### Character Device Template (`templates/char/`)
Simple character device with:
- Read/write/ioctl/poll
- Buffer management
- Wait queues
- Async notifications

## Bindgen Automation

Generate Rust bindings from kernel headers:

```bash
# For current kernel
python3 bindgen/generate_bindings.py \
    --kernel-src /lib/modules/$(uname -r)/build \
    --arch x86_64 \
    --output src/bindings.rs

# For cross-compilation
python3 bindgen/generate_bindings.py \
    --kernel-src /path/to/kernel \
    --arch arm64 \
    --cross-compile aarch64-linux-gnu- \
    --output src/bindings.rs
```

## Building

### Kbuild (Recommended)
```bash
# Build with kernel build system
make -C /lib/modules/$(uname -r)/build M=$(pwd)/templates/driver modules

# Install
make -C /lib/modules/$(uname -r)/build M=$(pwd)/templates/driver modules_install
```

### Cargo (Development)
```bash
# Fast iterative builds
cd templates/driver
cargo build --target x86_64-unknown-linux-gnu \
    -Z build-std=core,alloc \
    -Z build-std-features=panic_immediate_abort
```

### Cross-Compilation
```bash
# ARM64
make ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- build

# RISC-V64
make ARCH=riscv64 CROSS_COMPILE=riscv64-linux-gnu- build

# Or use the cross-build script
./cross/cross_build.sh all
```

## Module Signing

### Generate Keys
```bash
./signing/generate_keys.sh --key-dir ./signing/keys
```

### Sign Module
```bash
./signing/sign_module.sh --key-dir ./signing/keys --enroll-mok my_module.ko
```

### Verify Signature
```bash
modinfo -F sig_key my_module.ko
```

## Testing

### Unit Tests (Cargo)
```bash
cargo test --target x86_64-unknown-linux-gnu
```

### Kernel Self-Tests (kselftest)
```bash
./testing/kselftest_runner.sh --install --run
```

### QEMU Integration Test
```bash
./debugging/qemu_debug.sh --arch x86_64
```

## Debugging

### KGDB Setup
```bash
# Enable KGDB in kernel config
./debugging/kgdb_setup.sh --enable-kgdb

# Generate GDB script for module
./debugging/kgdb_setup.sh --gen-gdb-script my_module.ko

# Start QEMU with KGDB
./debugging/qemu_debug.sh --arch x86_64
```

### GDB Commands
```bash
gdb vmlinux
(gdb) target remote :1234
(gdb) add-symbol-file my_module.ko <load_address>
(gdb) lsmod          # List modules (from rust_gdb.py)
(gdb) rust_bt        # Rust backtrace (from rust_gdb.py)
```

## CI/CD Pipeline

The GitHub Actions workflow (`.github/workflows/rust-kernel.yml`) provides:
- Code quality checks (fmt, clippy, check)
- Multi-architecture builds (x86_64, ARM64, RISC-V64)
- Multiple kernel versions (6.6, 6.7, 6.8, mainline)
- Kselftest integration
- Bindgen generation verification
- Module signing for releases
- QEMU smoke tests
- Automated release packaging

## Docker Cross-Compilation

```bash
# Build Docker image
docker build -f cross/Dockerfile.cross -t rust-kernel-cross .

# Run cross-build
docker run --rm -v $(pwd):/workspace rust-kernel-cross cross-build all
```

## Configuration

Key environment variables:
- `KERNEL_SRC` - Kernel source directory
- `KERNEL_OUT` - Kernel output directory (O=)
- `ARCH` - Target architecture
- `CROSS_COMPILE` - Cross-compiler prefix
- `RUST_TARGET` - Rust target triple

## Resources

- [Rust-for-Linux Documentation](https://github.com/Rust-for-Linux/linux/tree/master/Documentation/rust)
- [Kernel Module Development Guide](https://www.kernel.org/doc/html/latest/driver-api/index.html)
- [Rust Kernel Book](https://rust-for-linux.github.io/book/)
- [Bindgen User Guide](https://rust-lang.github.io/rust-bindgen/)

## License

GPL-2.0-only (compatible with Linux kernel)

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests: `make check test`
5. Submit a pull request

## Support

- Issues: GitHub Issues
- Discussions: GitHub Discussions
- IRC: #rust-for-linux on libera.chat