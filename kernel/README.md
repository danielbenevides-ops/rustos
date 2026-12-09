# Rust-for-Linux Kernel Development Setup

A complete, production-ready development environment for writing Linux kernel modules in Rust.

## 🚀 Features

- **Module Templates**: Driver, Filesystem, Network, Character Device
- **Bindgen Automation**: Automatic kernel header bindings generation
- **Build System**: Make + Kbuild integration with cargo
- **Module Signing**: MOK key generation and Secure Boot support
- **Cross-Compilation**: x86_64, aarch64, riscv64
- **Testing Framework**: ktest + kselftest integration
- **Debugging**: KGDB + QEMU + GDB setup
- **CI/CD Pipeline**: GitHub Actions with multi-arch builds

## 📁 Project Structure

```
rustos/kernel/
├── Cargo.toml                 # Workspace configuration
├── Makefile                   # Main build system
├── Kbuild                     # Kernel build integration
├── README.md                  # This file
├── docs/
│   └── out_of_tree_workflow.md # Detailed workflow guide
├── src/
│   ├── common/                # Shared utilities & macros
│   ├── driver/                # Driver template (PCI, platform, interrupt, DMA)
│   ├── fs/                    # Filesystem template (VFS, inode, dentry, file ops)
│   ├── net/                   # Network template (netdevice, XDP, BPF, TC)
│   └── char/                  # Character device template (cdev, ioctl, poll, mmap)
├── bindgen/
│   ├── bindgen.toml           # Bindgen configuration
│   └── build.rs               # Bindgen build script
├── build/                     # Build artifacts (gitignored)
├── scripts/                   # Helper scripts
├── tests/
│   ├── ktest/                 # KTest framework
│   └── kselftest/             # KSelftest integration
├── debug/
│   ├── qemu_debug.sh          # QEMU+GDB debug script (Linux/macOS)
│   ├── qemu_debug.ps1         # QEMU+GDB debug script (Windows)
│   └── kgdb_setup.md          # KGDB setup guide
├── signing/
│   ├── generate_mok.sh        # MOK key generation (Linux/macOS)
│   ├── generate_mok.ps1       # MOK key generation (Windows)
│   └── sign_module.sh         # Module signing helper
├── arch/
│   ├── x86_64/config.toml     # x86_64 cross-compile config
│   ├── aarch64/config.toml    # ARM64 cross-compile config
│   └── riscv64/config.toml    # RISC-V cross-compile config
└── .github/workflows/
    └── ci.yml                 # GitHub Actions CI pipeline
```

## 🛠️ Quick Start

### Prerequisites

- **Rust nightly** (2024-01-15+): `rustup toolchain install nightly-2024-01-15`
- **Kernel headers** for target kernel (6.1+ with `CONFIG_RUST=y`)
- **Build tools**: `make`, `gcc`, `clang`, `llvm`
- **Bindgen**: `cargo install bindgen-cli`
- **cargo-kbuild**: `cargo install cargo-kbuild`

### Setup

```bash
cd rustos/kernel

# Install Rust toolchain and dependencies
make setup-toolchain

# Set kernel build directory
export KDIR=/lib/modules/$(uname -r)/build

# Generate kernel bindings
make bindgen

# Build all modules
make modules
```

### Build Specific Module

```bash
make module-driver   # PCI/platform driver
make module-fs       # Filesystem
make module-net      # Network driver
make module-char     # Character device
```

### Install & Sign

```bash
# Install to kernel module directory
make install

# Generate MOK keys for Secure Boot
./signing/generate_mok.sh

# Sign modules
make sign
```

## 🏗️ Building for Different Architectures

```bash
# Native x86_64
make modules

# Cross-compile ARM64
make cross-aarch64

# Cross-compile RISC-V
make cross-riscv64

# All architectures
make cross-x86_64 cross-aarch64 cross-riscv64
```

## 🧪 Testing

```bash
# Run KTest framework tests
make ktest

# Run KSelftest integration
make kselftest

# Run all tests
make test
```

## 🐛 Debugging

### QEMU + KGDB + GDB

```bash
# Linux/macOS
./debug/qemu_debug.sh

# Windows (PowerShell)
./debug/qemu_debug.ps1

# Custom kernel
./debug/qemu_debug.sh -k /path/to/kernel/build
```

### VS Code Integration

Create `.vscode/launch.json`:
```json
{
    "version": "0.2.0",
    "configurations": [{
        "name": "Kernel Debug",
        "type": "cppdbg",
        "request": "launch",
        "program": "/path/to/kernel/vmlinux",
        "miDebuggerServerAddress": "localhost:1234",
        "miDebuggerPath": "/usr/bin/gdb",
        "setupCommands": [
            {"text": "source /path/to/kernel/scripts/gdb/vmlinux-gdb.py"},
            {"text": "source /path/to/rust/src/etc/gdb_rust_pretty_printers.py"}
        ]
    }]
}
```

## 🔐 Module Signing (Secure Boot)

```bash
# 1. Generate MOK key pair
./signing/generate_mok.sh

# 2. Enroll in UEFI (reboot required)
mokutil --import signing/MOK.der

# 3. Sign modules
make sign

# 4. Verify
modinfo -F signer module.ko
```

## 📦 CI/CD Pipeline

The GitHub Actions workflow (`.github/workflows/ci.yml`) provides:

- ✅ Linting (fmt, clippy)
- ✅ Multi-arch builds (x86_64, aarch64, riscv64)
- ✅ Multiple kernel versions (6.1, 6.6, 6.8)
- ✅ Bindgen generation verification
- ✅ KTest + KSelftest execution
- ✅ Module signing verification
- ✅ Security audit (cargo-audit)
- ✅ Cross-compilation testing
- ✅ Release artifact creation

## 📚 Module Templates

### Driver Template (`src/driver/`)
- PCI device probing
- Platform device support
- Interrupt handling (threaded)
- DMA buffer management
- I/O memory/port access
- Power management (suspend/resume)

### Filesystem Template (`src/fs/`)
- VFS integration
- Inode/dentry operations
- File read/write/mmap
- Directory operations
- Extended attributes
- Mount/unmount handling

### Network Template (`src/net/`)
- Netdevice registration
- Packet TX/RX (NAPI)
- Ethtool operations
- XDP program support
- BPF program attachment
- TC qdisc integration

### Character Device Template (`src/char/`)
- Cdev registration
- Ioctl command handling
- Poll/wait support
- Mmap buffer mapping
- Async I/O support
- Sysfs attributes

## 🔧 Configuration

### Kernel Config Requirements

```bash
CONFIG_RUST=y
CONFIG_DEBUG_INFO=y
CONFIG_DEBUG_INFO_DWARF5=y
CONFIG_DEBUG_INFO_BTF=y
CONFIG_MODULES=y
CONFIG_MODVERSIONS=y
CONFIG_KGDB=y
CONFIG_KGDB_SERIAL_CONSOLE=y
CONFIG_MAGIC_SYSRQ=y
```

### Cargo Features

Each module crate supports feature flags:

```toml
# Driver
default = ["pci", "platform"]
pci = []
platform = []
interrupt = []
dma = []

# Filesystem
default = ["vfs", "inode", "dentry", "file", "super"]
xattr = []
acl = []
encrypt = []

# Network
default = ["netdevice", "ethernet", "ethtool"]
xdp = []
bpf = []
tc = []

# Char
default = ["cdev", "ioctl", "poll", "mmap", "sysfs"]
async = []
```

## 📖 Documentation

- [Out-of-Tree Workflow Guide](docs/out_of_tree_workflow.md)
- [KGDB Setup Guide](debug/kgdb_setup.md)
- [Bindgen Configuration](bindgen/bindgen.toml)

## 🤝 Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests: `make test`
5. Run linting: `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings`
6. Submit a pull request

## 📄 License

GPL-2.0-only (Linux kernel compatible)

## 🙏 Acknowledgments

- [Rust for Linux](https://github.com/Rust-for-Linux/linux) project
- [kernel crate](https://github.com/rust-for-linux/kernel) maintainers
- Linux kernel community

## 📞 Support

- Issues: [GitHub Issues](https://github.com/your-org/rustos/issues)
- Discussions: [GitHub Discussions](https://github.com/your-org/rustos/discussions)
- Matrix: `#rust-for-linux:matrix.org`

---

**Happy kernel hacking in Rust!** 🦀🐧