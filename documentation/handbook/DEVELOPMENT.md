# Development Guide

## Overview

This guide covers building RUSTOS from source, contributing to the project, and working with the xbps-src build system.

---

## Build Environment Setup

### Prerequisites

| Tool | Version | Installation |
|------|---------|--------------|
| Rust | 1.80+ | `rustup install stable` |
| Cargo | 1.80+ | Included with Rust |
| Git | 2.40+ | `xbps-install -S git` |
| Python | 3.11+ | `xbps-install -S python3` |
| OpenSSL Dev | 3.0+ | `xbps-install -S openssl-devel` |
| pkg-config | 1.8+ | `xbps-install -S pkg-config` |
| clang | 17+ | `xbps-install -S clang` |
| lld | 17+ | `xbps-install -S lld` |
| mold | 2.0+ | `xbps-install -S mold` |

### Windows Host (Cross-compilation)

```bash
# Rust target
rustup target add x86_64-unknown-linux-gnu
rustup target add x86_64-unknown-linux-musl

# Cross-compilation toolchain
# Option 1: musl-cross
xbps-install -S musl-cross

# Option 2: zig cc (recommended)
xbps-install -S zig

# Set up cargo config
mkdir -p ~/.cargo
cat > ~/.cargo/config.toml << 'EOF'
[target.x86_64-unknown-linux-gnu]
linker = "x86_64-linux-gnu-gcc"
ar = "x86_64-linux-gnu-gcc-ar"

[target.x86_64-unknown-linux-musl]
linker = "x86_64-linux-musl-gcc"
ar = "x86_64-linux-musl-gcc-ar"

[build]
rustflags = ["-C", "link-arg=-fuse-ld=mold"]
EOF
```

---

## Project Structure

```
rustos/
├── documentation/           # This handbook
├── kernel/
│   ├── rust/               # Rust kernel components (Rust-for-Linux)
│   └── patches/            # Kernel patches
├── userspace/              # Userspace Rust components
│   ├── xbps-rs/           # XBPS in Rust
│   ├── runit-rs/          # runit in Rust
│   ├── udev-rs/           # eudev in Rust
│   └── initrd-rs/         # initramfs in Rust
├── drivers/                # Rust drivers
├── compatibility/
│   ├── linux/             # Linux compat layer
│   └── windows/           # Windows compat layer
├── build/                  # Build system
├   ├── xbps-src/          # Package builder (fork)
├   └── mklive/            # ISO builder (fork)
├── reconstruction/         # Component reconstructions
│   ├── xbps-rindex/
│   ├── xbps-uhelper/
│   └── ...
├── research/               # Analysis & inventory
├── tests/                  # Integration tests
└── benchmarks/             # Performance benchmarks
```

---

## Building Components

### Individual Component (Rust)

```bash
# Example: xbps-rindex
cd reconstruction/xbps-rindex/rust_faithful

# Check
cargo check

# Build release
cargo build --release

# Run tests
cargo test

# Binary location
./target/release/xbps-rindex --help
```

### Using Makefile (if available)

```bash
# In component directory
make clean
make release
make test
make install DESTDIR=/tmp/staging
```

### Cross-compilation

```bash
# For Linux target from Windows
cargo build --release --target x86_64-unknown-linux-gnu

# For musl (static)
cargo build --release --target x86_64-unknown-linux-musl
```

---

## xbps-src Package Development

### Setup xbps-src

```bash
# Clone RUSTOS xbps-src (fork of void-packages)
git clone https://github.com/rustos/xbps-src
cd xbps-src

# Bootstrap (first time only)
./xbps-src binary-bootstrap

# Or build bootstrap from source
./xbps-src -j$(nproc) bootstrap
```

### Create New Package Template

```bash
# 1. Create template directory
mkdir -p packages/mypackage

# 2. Create template file
cat > packages/mypackage/template << 'EOF'
# Template for mypackage
pkgname=mypackage
version=1.0.0
revision=1
build_style=cargo
short_desc="My Rust package"
maintainer="Your Name <you@example.com>"
license="MIT"
homepage="https://github.com/user/mypackage"
distfiles="https://github.com/user/mypackage/archive/v${version}.tar.gz"
checksum="sha256:abcdef1234567890..."

# Cargo-specific
cargo_crate_version=${version}
cargo_build_args="--release"

# Dependencies
build_depends="rust cargo"
run_depends="glibc"

# Post-install
post_install() {
    # Install man pages, completions, etc.
    install -Dm644 target/release/mypackage $DESTDIR/usr/bin/mypackage
}
EOF

# 3. Generate checksum
./xbps-src checksum mypackage

# 4. Build
./xbps-src -j$(nproc) pkg mypackage

# 5. Install locally
./xbps-src -j$(nproc) -I pkg mypackage
```

### Template Best Practices

```bash
# Good template structure
pkgname=example
version=2.1.0
revision=1
build_style=cargo  # or meson, cmake, gnu-configure, etc.

# Use variables for version in URLs
distfiles="https://github.com/org/${pkgname}/archive/v${version}.tar.gz"
# Or for cargo crates
# distfiles="https://crates.io/api/v1/crates/${pkgname}/${version}/download"

# Always verify checksum
checksum="sha256:..."

# Minimal dependencies
build_depends="rust cargo pkg-config openssl-devel"
run_depends="glibc libgcc"

# Use build_style hooks
pre_configure() {
    # Run before configure
    # e.g., patch files, generate code
}

post_install() {
    # Install additional files
    install -Dm644 README.md $DESTDIR/usr/share/doc/${pkgname}/README.md
    install -Dm644 LICENSE $DESTDIR/usr/share/licenses/${pkgname}/LICENSE
    
    # Shell completions
    install -Dm644 target/release/completions/${pkgname}.bash \
        $DESTDIR/usr/share/bash-completion/completions/${pkgname}
    install -Dm644 target/release/completions/${pkgname}.zsh \
        $DESTDIR/usr/share/zsh/site-functions/_${pkgname}
    install -Dm644 target/release/completions/${pkgname}.fish \
        $DESTDIR/usr/share/fish/vendor_completions.d/${pkgname}.fish
}
```

### Build Options

```bash
# Parallel jobs
./xbps-src -j$(nproc) pkg mypackage

# Build in chroot (isolated)
./xbps-src -C pkg mypackage

# Build with custom flags
RUSTFLAGS="-C target-cpu=native" ./xbps-src pkg mypackage

# Cross-compile
./xbps-src -a x86_64 -c cross pkg mypackage

# Clean
./xbps-src clean mypackage
./xbps-src clean  # Clean all

# Enter chroot for debugging
./xbps-src chroot
```

---

## Kernel Development (Rust-for-Linux)

### Setup Kernel Build Environment

```bash
# Clone Linux kernel (6.12.x)
git clone --depth 1 --branch v6.12.11 https://github.com/torvalds/linux
cd linux

# Or use void-linux kernel tree
git clone https://github.com/void-linux/linux
cd linux
git checkout void-6.12.11_1

# Configure for Rust
# Requires: rustc 1.78+, bindgen, rustfmt
rustup component add rust-src rustfmt
cargo install bindgen-cli

# Configure kernel
make menuconfig
# Enable: CONFIG_RUST=y
#         CONFIG_SAMPLES_RUST=y
```

### Building Kernel with Rust Components

```bash
# Build kernel
make -j$(nproc) LLVM=1

# Build Rust samples
make -j$(nproc) LLVM=1 samples/rust

# Install modules
make modules_install INSTALL_MOD_PATH=/tmp/kernel-install

# Install kernel
cp arch/x86/boot/bzImage /boot/vmlinuz-6.12.11-rustos
```

### Writing a Rust Kernel Module

```rust
// kernel/rust/my_driver/src/lib.rs
use kernel::prelude::*;
use kernel::module;
use kernel::device::pci;

module! {
    type: MyDriver,
    name: "my_driver",
    author: "RUSTOS Team",
    description: "Example Rust driver",
    license: "GPL",
}

struct MyDriver {
    dev: pci::Device,
}

impl kernel::Module for MyDriver {
    fn init(name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Loading {}\n", name);
        
        // Probe PCI device
        let dev = pci::Device::new()?;
        dev.enable()?;
        
        Ok(MyDriver { dev })
    }
}

impl Drop for MyDriver {
    fn drop(&mut self) {
        pr_info!("Unloading my_driver\n");
    }
}
```

```toml
# kernel/rust/my_driver/Cargo.toml
[package]
name = "my_driver"
version = "0.1.0"
edition = "2021"

[dependencies]
kernel = { path = "../../../kernel/rust/kernel" }
```

---

## Testing

### Unit Tests (Rust)

```bash
# In component directory
cargo test

# Specific test
cargo test test_name

# With output
cargo test -- --nocapture

# Test with specific features
cargo test --features "feature1,feature2"
```

### Integration Tests

```bash
# Run integration test suite
cd tests
./run_integration_tests.sh

# Or with cargo
cargo test --test integration_test
```

### Comparative Testing (vs C Original)

```bash
# Test xbps-rindex parity
cd reconstruction/xbps-rindex

# Create test fixture
mkdir -p analysis/fixture/var/db/xbps
cp -r /var/db/xbps/* analysis/fixture/var/db/xbps/

# Run C original
xbps-rindex -a /tmp/test-repo/*.xbps

# Run Rust version
./rust_faithful/target/release/xbps-rindex -a /tmp/test-repo/*.xbps

# Compare outputs
diff -u <(xbps-rindex -l /tmp/test-repo) \
        <(./rust_faithful/target/release/xbps-rindex -l /tmp/test-repo)
```

### Benchmarking

```bash
# Run benchmarks
cd benchmarks
cargo bench

# Compare implementations
./run_comparison.sh xbps-rindex

# Output: benchmarks/results/xbps-rindex-comparison.json
```

---

## Contributing

### Workflow

```mermaid
graph LR
    A[Fork Repository] --> B[Create Branch]
    B --> C[Implement Changes]
    C --> D[Run Tests]
    D --> E[Update Documentation]
    E --> F[Submit PR]
    F --> G[Code Review]
    G --> H[Merge]
```

### Branch Naming

| Type | Pattern | Example |
|------|---------|---------|
| Feature | `feat/<component>-<description>` | `feat/xbps-install-dep-resolution` |
| Bugfix | `fix/<component>-<issue>` | `fix/xbps-uhelper-symlink-windows` |
| Docs | `docs/<area>-<topic>` | `docs/handbook-package-management` |
| Refactor | `refactor/<component>-<area>` | `refactor/runit-supervision-tree` |

### Commit Messages

```
<type>(<scope>): <subject>

<body>

<footer>
```

**Types:**
- `feat`: New feature
- `fix`: Bug fix
- `docs`: Documentation
- `refactor`: Code restructuring
- `test`: Adding tests
- `chore`: Maintenance

**Example:**
```
feat(xbps-install): implement dependency resolution

Add full dependency resolution using petgraph for DAG solving.
Supports virtual packages, conflicts, and version constraints.

Closes #123
```

### Code Style

```bash
# Format
cargo fmt --all

# Lint
cargo clippy --all-targets --all-features -- -D warnings

# Check
cargo check --all-targets
```

### PR Requirements

- [ ] All tests pass (`cargo test`)
- [ ] No clippy warnings (`cargo clippy`)
- [ ] Formatted (`cargo fmt --check`)
- [ ] Documentation updated
- [ ] CHANGELOG.md updated
- [ ] Reconstruction manifest updated (for component work)

---

## Debugging

### Rust Debugging

```bash
# Debug build
cargo build

# Run with debugger
gdb ./target/debug/xbps-rindex
# or
lldb ./target/debug/xbps-rindex

# Environment variables for debugging
RUST_BACKTRACE=1 RUST_LOG=debug ./target/debug/xbps-rindex
```

### Logging

```rust
// In Rust code
use log::{debug, info, warn, error};

debug!("Processing package: {}", pkgname);
info!("Installing {} packages", count);
warn!("Package {} has missing dependencies", pkgname);
error!("Failed to verify signature: {}", err);
```

```bash
# Run with logging
RUST_LOG=debug ./target/release/xbps-install pkg
RUST_LOG=xbps=trace,info ./target/release/xbps-install pkg
```

### Tracing (Advanced)

```bash
# Add tracing crate to Cargo.toml
# tracing = "0.1"
# tracing-subscriber = "0.3"

# Run with tracing
RUST_LOG=trace ./target/release/xbps-install pkg 2>&1 | head -100
```

---

## CI/CD Pipeline

### GitHub Actions (Example)

```yaml
# .github/workflows/ci.yml
name: CI

on: [push, pull_request]

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      
      - name: Install Rust
        uses: dtolnay/rust-toolchain@stable
      
      - name: Cache cargo
        uses: Swatinem/rust-cache@v2
      
      - name: Check formatting
        run: cargo fmt --all -- --check
      
      - name: Lint
        run: cargo clippy --all-targets --all-features -- -D warnings
      
      - name: Build all components
        run: |
          for comp in reconstruction/*/rust_faithful; do
            cargo build --release --manifest-path "$comp/Cargo.toml"
          done
      
      - name: Run tests
        run: cargo test --all
      
      - name: Comparative tests
        run: ./tests/comparative_test.sh
```

---

## Release Process

### Versioning

RUSTOS uses **CalVer** (Calendar Versioning): `YYYY.MM.MICRO`

| Component | Version |
|-----------|---------|
| RUSTOS ISO | 2026.12.1 |
| xbps-rs | 0.60.5-rustos.1 |
| runit-rs | 2.1.2-rustos.1 |

### Release Checklist

- [ ] All components at `APPROVED` state
- [ ] ISO builds successfully (BIOS + UEFI)
- [ ] Installation works in VM
- [ ] All 27 base services start
- [ ] Package installation/removal works
- [ ] Benchmarks published
- [ ] Documentation updated
- [ ] Changelog generated
- [ ] Signatures created
- [ ] Announcement prepared

---

## Resources

### Documentation
- [RUSTOS 1.0 Spec](../RUSTOS_1.0_SPEC.md)
- [Methodology](../METHODOLOGY.md)
- [Architecture](../ARCHITECTURE.md)
- [Reconstruction Status](../RECONSTRUCTION_STATUS.md)

### External References
- [Rust-for-Linux](https://github.com/Rust-for-Linux/linux)
- [XBPS Manual](https://github.com/void-linux/xbps/blob/master/doc/xbps.1)
- [runit Documentation](http://smarden.org/runit/)
- [niri Documentation](https://github.com/YaLTeR/niri)
- [waybar Wiki](https://github.com/Alexays/Waybar/wiki)

### Community
- GitHub Issues: Bug reports, feature requests
- GitHub Discussions: Design discussions, questions
- Matrix/IRC: Real-time chat (TBD)

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*