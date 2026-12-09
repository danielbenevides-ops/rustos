# Out-of-Tree Kernel Module Development Workflow

## Overview

This document describes the workflow for developing Rust kernel modules outside the kernel source tree (out-of-tree modules).

## Directory Structure

```
rustos/kernel/
├── Cargo.toml              # Workspace configuration
├── Makefile                # Build system integration
├── Kbuild                  # Kernel build system integration
├── src/
│   ├── common/             # Shared utilities
│   ├── driver/             # Driver template
│   ├── fs/                 # Filesystem template
│   ├── net/                # Network template
│   └── char/               # Character device template
├── bindgen/                # Bindgen automation
├── build/                  # Build artifacts
├── scripts/                # Helper scripts
├── tests/
│   ├── ktest/              # KTest framework
│   └── kselftest/          # KSelftest integration
├── debug/                  # Debugging setup
├── signing/                # Module signing
├── arch/                   # Architecture configs
└── .github/workflows/      # CI pipeline
```

## Prerequisites

### Host System Requirements

- Rust nightly toolchain (2024-01-15 or later)
- Kernel headers for target kernel version
- Build tools: `make`, `gcc`, `clang`, `llvm`
- Bindgen: `cargo install bindgen-cli`
- cargo-kbuild: `cargo install cargo-kbuild`

### Kernel Requirements

Kernel must be built with:
```bash
CONFIG_RUST=y
CONFIG_DEBUG_INFO=y
CONFIG_DEBUG_INFO_DWARF5=y
CONFIG_DEBUG_INFO_BTF=y
CONFIG_MODULES=y
CONFIG_MODVERSIONS=y
```

## Getting Started

### 1. Clone and Setup

```bash
cd rustos/kernel
make setup-toolchain
```

### 2. Configure Kernel Path

```bash
export KDIR=/lib/modules/$(uname -r)/build
# Or for custom kernel:
export KDIR=/path/to/kernel/build
```

### 3. Generate Bindings

```bash
make bindgen
```

This generates Rust bindings for kernel headers in each module's `src/*/bindings.rs`.

### 4. Build Modules

```bash
# Build all modules
make modules

# Or build specific module
make module-driver
make module-fs
make module-net
make module-char
```

### 5. Install Modules

```bash
make install
```

### 6. Sign Modules (for Secure Boot)

```bash
# Generate MOK keys (one time)
./signing/generate_mok.sh

# Sign modules
make sign
```

## Development Workflow

### Adding a New Module

1. Create module directory under `src/`:
```bash
mkdir -p src/my_module/src
```

2. Create `Cargo.toml`:
```toml
[package]
name = "rust_my_module"
version = "0.1.0"
edition = "2021"
license = "GPL-2.0-only"

[lib]
name = "rust_my_module"
crate-type = ["cdylib", "staticlib", "rlib"]

[dependencies]
rust_kernel_common = { path = "../common" }
kernel = { workspace = true }
kernel-module = { workspace = true }
```

3. Create `src/lib.rs` with module implementation

4. Add to workspace `Cargo.toml`:
```toml
members = [
    "src/driver",
    "src/fs",
    "src/net",
    "src/char",
    "src/common",
    "src/my_module",  # Add here
]
```

5. Add to `Makefile` MODULES list

6. Generate bindings for new module:
```bash
# Add bindgen target to Makefile
make bindgen-my_module
```

### Building for Different Kernels

```bash
# Build for specific kernel
make modules KDIR=/path/to/kernel/build

# Build for different architecture
make cross-x86_64
make cross-aarch64
make cross-riscv64
```

### Testing

```bash
# Run ktest framework
make ktest

# Run kselftest integration
make kselftest

# Run all tests
make test
```

### Debugging

```bash
# Start QEMU with KGDB
./debug/qemu_debug.sh

# Or with custom kernel
./debug/qemu_debug.sh -k /path/to/kernel/build
```

## Module Signing Workflow

### 1. Generate MOK Key Pair

```bash
./signing/generate_mok.sh
```

This creates:
- `signing/MOK.priv` - Private key (keep secure!)
- `signing/MOK.der` - Public certificate (DER format)
- `signing/MOK.pem` - Public certificate (PEM format)

### 2. Enroll Key in UEFI

```bash
mokutil --import signing/MOK.der
```

Reboot and follow UEFI prompts to enroll the key.

### 3. Sign Modules

```bash
make sign
```

Or manually:
```bash
scripts/sign-file sha256 signing/MOK.priv signing/MOK.der module.ko
```

### 4. Verify Signature

```bash
modinfo -F signer module.ko
modinfo -F sig_key module.ko
```

## Cross-Compilation

### x86_64 (Native)
```bash
make modules
```

### aarch64 (ARM64)
```bash
# Install cross-compiler
sudo apt-get install gcc-aarch64-linux-gnu

# Build
make cross-aarch64
```

### riscv64
```bash
# Install cross-compiler
sudo apt-get install gcc-riscv64-linux-gnu

# Build
make cross-riscv64
```

### Using Docker for Cross-Compilation

```dockerfile
# Dockerfile.cross
FROM rustlang/rust:nightly

RUN apt-get update && apt-get install -y \
    gcc-aarch64-linux-gnu \
    gcc-riscv64-linux-gnu \
    qemu-user-static \
    build-essential \
    libssl-dev

RUN rustup target add aarch64-unknown-linux-gnu riscv64gc-unknown-linux-gnu
```

```bash
docker build -f Dockerfile.cross -t rust-kernel-cross .
docker run -v $(pwd):/src rust-kernel-cross make cross-aarch64
```

## CI/CD Integration

### GitHub Actions

The repository includes a complete CI pipeline at `.github/workflows/ci.yml` that:

1. Runs linting and formatting checks
2. Builds for x86_64, aarch64, and riscv64
3. Generates bindgen bindings
4. Runs ktest and kselftest
5. Tests module signing
6. Performs security audits
7. Creates release artifacts

### Local CI Testing

```bash
# Run linting
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings

# Run tests
cargo test --workspace

# Check documentation
cargo doc --workspace --no-deps
```

## Kernel Version Compatibility

### Minimum Kernel Version

- Rust support: Linux 6.1+
- Full feature set: Linux 6.6+

### Version-Specific Features

| Kernel Version | Features |
|----------------|----------|
| 6.1 | Basic Rust support |
| 6.2 | Improved allocations |
| 6.3 | Better error handling |
| 6.4 | More kernel APIs |
| 6.5 | XDP/BPF improvements |
| 6.6 | LTS - Recommended |
| 6.7 | New driver APIs |
| 6.8 | Filesystem improvements |

### Handling Kernel API Changes

1. Use feature flags in `Cargo.toml`:
```toml
[features]
default = ["v6_6"]
v6_1 = []
v6_6 = ["kernel/v6_6"]
v6_8 = ["kernel/v6_8"]
```

2. Conditional compilation:
```rust
#[cfg(feature = "v6_8")]
fn new_api() { ... }

#[cfg(not(feature = "v6_8"))]
fn old_api() { ... }
```

## Troubleshooting

### Common Build Errors

#### "kernel crate not found"
```bash
# Ensure kernel has Rust support
grep CONFIG_RUST $KDIR/.config
# Should show: CONFIG_RUST=y
```

#### "bindgen fails"
```bash
# Check clang version
clang --version
# Should be 16+

# Ensure kernel headers accessible
ls $KDIR/include/linux/module.h
```

#### "module version mismatch"
```bash
# Rebuild with correct kernel
make clean
make modules KDIR=/correct/kernel/path
```

#### "undefined symbol"
```bash
# Check if symbol exists in kernel
grep -r "symbol_name" $KDIR/include/
# May need to update bindgen allowlist
```

### Runtime Issues

#### Module fails to load
```bash
# Check dmesg for errors
dmesg -T | grep -i rust

# Check module dependencies
modinfo rust_driver.ko
```

#### Kernel panic
```bash
# Enable crash dump
echo 1 > /proc/sys/kernel/kexec_load_disabled

# Use kdump for analysis
```

## Best Practices

### 1. Minimize Unsafe Code

```rust
// Good: Safe abstraction over unsafe
pub fn safe_wrapper(ptr: *mut u8, len: usize) -> Result<&'static [u8]> {
    if ptr.is_null() || len == 0 {
        return Err(Error::EINVAL);
    }
    unsafe { Ok(core::slice::from_raw_parts(ptr, len)) }
}
```

### 2. Use Kernel Synchronization Primitives

```rust
// Good: Use kernel mutex
let lock = kernel::sync::Mutex::new(0);

// Avoid: std::sync::Mutex (not available in kernel)
```

### 3. Handle Errors Properly

```rust
// Good: Propagate errors
fn init_device() -> Result<()> {
    let dev = probe_device()?;
    register_device(dev)?;
    Ok(())
}
```

### 4. Clean Up Resources

```rust
// Good: Use RAII
struct DeviceGuard {
    dev: Arc<Device>,
}

impl Drop for DeviceGuard {
    fn drop(&mut self) {
        self.dev.cleanup();
    }
}
```

### 5. Test on Multiple Kernels

Test your modules on:
- Latest stable kernel
- LTS kernel (6.6, 6.1)
- Target distribution kernels

## Resources

- [Rust for Linux Documentation](https://docs.rust-for-linux.org/)
- [Kernel Module Programming Guide](https://www.kernel.org/doc/html/latest/driver-api/index.html)
- [Bindgen User Guide](https://rust-lang.github.io/rust-bindgen/)
- [KGDB Documentation](https://www.kernel.org/doc/html/latest/dev-tools/kgdb.html)
- [Module Signing](https://www.kernel.org/doc/html/latest/admin-guide/module-signing.html)