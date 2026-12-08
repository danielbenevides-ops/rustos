# Out-of-Tree Rust Kernel Module Development Workflow

This document describes the complete workflow for developing Rust kernel modules
outside the main kernel tree using the Rust-for-Linux infrastructure.

## Table of Contents

1. [Prerequisites](#prerequisites)
2. [Project Structure](#project-structure)
3. [Development Cycle](#development-cycle)
4. [Building](#building)
5. [Testing](#testing)
6. [Debugging](#debugging)
7. [Packaging & Distribution](#packaging--distribution)
8. [CI/CD Integration](#cicd-integration)

## Prerequisites

### System Requirements

- Linux kernel 6.6+ with Rust support (`CONFIG_RUST=y`)
- Rust toolchain 1.78+ (nightly recommended for kernel development)
- Kernel headers matching your running kernel
- Build tools: `make`, `gcc`, `clang`, `bindgen`

### Install Rust Toolchain

```bash
# Install Rust via rustup
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.cargo/env

# Add required targets
rustup target add x86_64-unknown-linux-gnu
rustup target add aarch64-unknown-linux-gnu
rustup target add riscv64gc-unknown-linux-gnu

# Install nightly for kernel development
rustup toolchain install nightly
rustup component add rust-src llvm-tools-preview --toolchain nightly

# Install bindgen
cargo install bindgen-cli --locked
```

### Install Kernel Headers

```bash
# Ubuntu/Debian
sudo apt install linux-headers-$(uname -r) build-essential

# Fedora/RHEL
sudo dnf install kernel-devel-$(uname -r) kernel-headers-$(uname -r)

# Arch
sudo pacman -S linux-headers

# Or build from source
git clone https://github.com/Rust-for-Linux/linux
cd linux
make rustavailable
make -j$(nproc)
```

## Project Structure

```
rustos/kernel/
├── Cargo.toml                 # Workspace configuration
├── templates/                 # Module templates
│   ├── driver/               # Character/block driver template
│   ├── filesystem/           # Filesystem template
│   ├── net/                  # Network driver template
│   └── char/                 # Character device template
├── bindgen/                  # Bindgen automation
│   ├── generate_bindings.py  # Python bindgen script
│   └── bindgen.toml          # Bindgen configuration
├── build/                    # Build system
│   ├── Makefile              # Main build Makefile
│   └── kbuild.mk             # Kbuild integration
├── signing/                  # Module signing
│   ├── sign_module.sh        # Signing script
│   ├── generate_keys.sh      # Key generation
│   └── Makefile              # Signing Makefile
├── workflow/                 # This documentation
├── cross/                    # Cross-compilation configs
├── testing/                  # Test framework
├── debugging/                # Debugging configs
└── ci/                       # CI pipelines
```

## Development Cycle

### 1. Create New Module

```bash
# Copy template
cp -r templates/driver my_new_driver
cd my_new_driver

# Update Cargo.toml with your module name
# Edit src/lib.rs to implement your driver
```

### 2. Generate Bindings

```bash
# For current kernel
python3 ../bindgen/generate_bindings.py \
    --kernel-src /lib/modules/$(uname -r)/build \
    --arch x86_64 \
    --output src/bindings.rs

# For cross-compilation
python3 ../bindgen/generate_bindings.py \
    --kernel-src /path/to/kernel \
    --arch arm64 \
    --cross-compile aarch64-linux-gnu- \
    --output src/bindings.rs
```

### 3. Develop

```rust
// Edit src/lib.rs
// Use kernel::prelude::*;
// Implement your driver using safe Rust patterns
```

### 4. Build

```bash
# Using kbuild (recommended for in-tree style)
make -C /lib/modules/$(uname -r)/build M=$(pwd) modules

# Using Cargo (for development)
cargo build --target x86_64-unknown-linux-gnu \
    -Z build-std=core,alloc \
    -Z build-std-features=panic_immediate_abort
```

### 5. Test

```bash
# Load module
sudo insmod my_new_driver.ko

# Check logs
dmesg -T | tail -20

# Run tests
cargo test --target x86_64-unknown-linux-gnu

# Unload
sudo rmmod my_new_driver
```

## Building

### Kbuild Integration (Recommended)

The kbuild approach integrates with the kernel's build system:

```makefile
# In your module's Makefile
obj-$(CONFIG_MY_MODULE) += my_module.o
my_module-y := src/lib.o

# Include kbuild integration
include ../../build/kbuild.mk
```

Build with:
```bash
make -C $(KERNEL_SRC) M=$(PWD) modules
```

### Cargo Build (Development)

For faster iteration during development:

```bash
# Set environment
export KERNEL_SRC=/lib/modules/$(uname -r)/build
export KERNEL_OUT=$(KERNEL_SRC)
export ARCH=x86_64

# Build
cargo build --target x86_64-unknown-linux-gnu \
    -Z build-std=core,alloc \
    -Z build-std-features=panic_immediate_abort
```

### Cross-Compilation

```bash
# ARM64
make ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- \
    KERNEL_SRC=/path/to/arm64/kernel \
    modules

# RISC-V
make ARCH=riscv64 CROSS_COMPILE=riscv64-linux-gnu- \
    KERNEL_SRC=/path/to/riscv/kernel \
    modules
```

## Testing

### Unit Tests (Cargo)

```bash
cargo test --target x86_64-unknown-linux-gnu
```

### Kernel Self-Tests (kselftest)

```bash
# Build test module
make -C $(KERNEL_SRC) M=$(PWD)/testing modules

# Run tests
make -C $(KERNEL_SRC) M=$(PWD)/testing \
    ARCH=$(ARCH) CROSS_COMPILE=$(CROSS_COMPILE) \
    kselftest
```

### Integration Tests

```bash
# Load module on test machine
scp my_module.ko user@test-machine:/tmp/
ssh user@test-machine "sudo insmod /tmp/my_module.ko"

# Run test suite
ssh user@test-machine "cd /path/to/tests && ./run_tests.sh"

# Collect results
ssh user@test-machine "sudo rmmod my_module"
```

## Debugging

### KGDB Setup

1. Enable KGDB in kernel config:
   ```
   CONFIG_KGDB=y
   CONFIG_KGDB_SERIAL_CONSOLE=y
   CONFIG_KGDB_KDB=y
   ```

2. Boot with KGDB:
   ```
   kgdboc=ttyS0,115200 kgdbwait
   ```

3. Connect GDB:
   ```bash
   gdb vmlinux
   (gdb) target remote /dev/ttyUSB0
   (gdb) add-symbol-file my_module.ko 0xffffffffa0000000
   ```

### QEMU + GDB

```bash
# Start QEMU with GDB stub
qemu-system-x86_64 \
    -kernel /path/to/bzImage \
    -initrd /path/to/initrd \
    -append "console=ttyS0 kgdboc=ttyS0,115200 kgdbwait" \
    -nographic \
    -s -S

# In another terminal
gdb vmlinux
(gdb) target remote :1234
(gdb) continue
```

### Printk Debugging

```rust
use kernel::prelude::*;

pr_info!("My driver: initialized\n");
pr_debug!("Debug: value = %d\n", value);
pr_err!("Error: %s\n", "something failed");
```

## Packaging & Distribution

### Create Distribution Package

```bash
# Build and sign
make build
make sign

# Create tarball
make dist
# Output: dist/rust-kernel-modules-<version>-<arch>.tar.gz
```

### DKMS Integration

Create `dkms.conf`:
```makefile
PACKAGE_NAME="my-rust-driver"
PACKAGE_VERSION="1.0.0"
MAKE[0]="make -C ${kernel_source_dir} M=${dkms_tree}/${PACKAGE_NAME}/${PACKAGE_VERSION}/build modules"
CLEAN[0]="make -C ${kernel_source_dir} M=${dkms_tree}/${PACKAGE_NAME}/${PACKAGE_VERSION}/build clean"
AUTOINSTALL="yes"
```

Install:
```bash
sudo dkms add .
sudo dkms build my-rust-driver/1.0.0
sudo dkms install my-rust-driver/1.0.0
```

### RPM/DEB Packaging

Use `cargo-rpm` or `cargo-deb` with custom build scripts.

## CI/CD Integration

### GitHub Actions

See `.github/workflows/rust-kernel.yml` for complete pipeline.

### GitLab CI

```yaml
stages:
  - check
  - test
  - build
  - sign
  - package

check:
  stage: check
  script:
    - make check

test:
  stage: test
  script:
    - make test

build:
  stage: build
  script:
    - make cross-build

sign:
  stage: sign
  script:
    - make sign
  only:
    - tags

package:
  stage: package
  script:
    - make dist
  artifacts:
    paths:
      - dist/*.tar.gz
```

## Best Practices

1. **Use safe Rust patterns** - Leverage Rust's type system for kernel safety
2. **Minimal unsafe** - Keep unsafe blocks small and well-documented
3. **Test on multiple kernels** - Test against LTS and mainline kernels
4. **Cross-compile regularly** - Verify ARM64/RISC-V builds work
5. **Sign modules** - Always sign for Secure Boot compatibility
6. **Document unsafe code** - Explain why each unsafe block is sound
7. **Use kernel abstractions** - Prefer kernel crate APIs over raw bindings
8. **Handle errors properly** - Use `Result` types throughout

## Troubleshooting

### Common Issues

**Bindgen fails**: Ensure kernel headers match your kernel version
```bash
# Install exact headers
sudo apt install linux-headers-$(uname -r)
```

**Rust version mismatch**: Use the same Rust version as kernel
```bash
# Check kernel's Rust version
grep RUSTC_VERSION $(KERNEL_SRC)/Makefile

# Use that version
rustup override set <version>
```

**Linking errors**: Ensure kernel.ld is correct
```bash
# Copy from kernel
cp $(KERNEL_SRC)/rust/kernel.ld .
```

**Module won't load**: Check dmesg for errors
```bash
dmesg -T | grep -i rust
```

## Resources

- [Rust-for-Linux Documentation](https://github.com/Rust-for-Linux/linux/tree/master/Documentation/rust)
- [Kernel Module Development Guide](https://www.kernel.org/doc/html/latest/driver-api/index.html)
- [Rust Kernel Book](https://rust-for-linux.github.io/book/)
- [Bindgen User Guide](https://rust-lang.github.io/rust-bindgen/)