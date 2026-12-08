# Kernel Development

## Overview

RUSTOS preserves the **Linux kernel** (6.12.x) as its foundation, leveraging **Rust-for-Linux** for progressive driver and subsystem rewrites. This document covers kernel configuration, Rust module development, and integration.

---

## Kernel Version & Configuration

### Base Kernel

| Attribute | Value |
|-----------|-------|
| **Version** | 6.12.11 (LTS) |
| **Source** | kernel.org + void-linux patches |
| **Config** | `CONFIG_PREEMPT_VOLUNTARY=y` |
| **Rust Support** | `CONFIG_RUST=y` (not built by default in Void) |

### Key Configuration Options

```bash
# Processor type
CONFIG_X86_64=y
CONFIG_PREEMPT_VOLUNTARY=y
CONFIG_SCHED_CORE=y
CONFIG_NUMA=y
CONFIG_NUMA_BALANCING=y

# Memory management
CONFIG_TRANSPARENT_HUGEPAGE=y
CONFIG_TRANSPARENT_HUGEPAGE_ALWAYS=y
CONFIG_ZSWAP=y
CONFIG_ZPOOL=y
CONFIG_ZBUD=y
CONFIG_Z3FOLD=y

# Filesystems
CONFIG_EXT4_FS=y
CONFIG_BTRFS_FS=y
CONFIG_XFS_FS=y
CONFIG_F2FS_FS=y
CONFIG_OVERLAY_FS=y
CONFIG_SQUASHFS=y
CONFIG_SQUASHFS_ZSTD=y

# Block layer
CONFIG_BLK_DEV_NVME=y
CONFIG_BLK_DEV_LOOP=y
CONFIG_VIRTIO_BLK=y

# Network
CONFIG_NET=y
CONFIG_PACKET=y
CONFIG_UNIX=y
CONFIG_INET=y
CONFIG_IPV6=y
CONFIG_NETFILTER=y
CONFIG_NFTABLES=y
CONFIG_BPF=y
CONFIG_BPF_JIT=y
CONFIG_BPF_JIT_ALWAYS_ON=y
CONFIG_XDP_SOCKETS=y

# Graphics
CONFIG_DRM=y
CONFIG_DRM_AMDGPU=y
CONFIG_DRM_I915=y
CONFIG_DRM_NOUVEAU=y
CONFIG_DRM_VIRTIO_GPU=y

# USB
CONFIG_USB=y
CONFIG_USB_XHCI_HCD=y
CONFIG_USB_EHCI_HCD=y
CONFIG_USB_OHCI_HCD=y

# Security
CONFIG_SECURITY=y
CONFIG_SECURITY_APPARMOR=y
CONFIG_SECURITY_LANDLOCK=y
CONFIG_SECURITY_YAMA=y
CONFIG_MODULE_SIG=y
CONFIG_MODULE_SIG_SHA512=y
CONFIG_MODULE_SIG_ALL=y

# Rust support
CONFIG_RUST=y
CONFIG_SAMPLES_RUST=y
```

### Building Kernel with Rust

```bash
# 1. Install Rust toolchain for kernel
rustup toolchain install nightly-2024-01-01
rustup component add rust-src --toolchain nightly-2024-01-01
rustup default nightly-2024-01-01

# 2. Install bindgen
cargo install bindgen-cli --locked

# 3. Configure kernel
cd /path/to/linux
make LLVM=1 menuconfig
# Enable CONFIG_RUST=y

# 4. Build
make LLVM=1 -j$(nproc)

# 5. Build Rust samples
make LLVM=1 -j$(nproc) samples/rust

# 6. Install
make LLVM=1 modules_install install
```

---

## Rust-for-Linux Architecture

```mermaid
graph TB
    subgraph KL["Kernel Core (C)"]
        SCHED[Scheduler]
        MM[Memory Mgmt]
        VFS[VFS]
        NET[Network Stack]
        BLOCK[Block Layer]
    end
    
    subgraph RL["Rust-for-Linux Infrastructure"]
        BINDINGS[kernel crate<br/>Auto-generated bindings]
        MACROS[Macros<br/>module!, init!, etc.]
        PRELUDE[prelude<br/>Common imports]
        ALLOC[alloc<br/>Kernel allocator]
        SYNC[Sync primitives<br/>Mutex, SpinLock, Arc]
    end
    
    subgraph RD["Rust Drivers/Modules"]
        FS[Filesystem Helpers]
        NET_DRV[Network Drivers]
        BLK_DRV[Block Drivers]
        GPIO[GPIO/I2C/SPI]
        CHAR[Character Devices]
    end
    
    KL --> BINDINGS
    BINDINGS --> RL
    RL --> RD
    RD --> KL
    
    style RL fill:#f9f,stroke:#333
    style RD fill:#9f9,stroke:#333
```

### Kernel Crate Structure

```
linux/rust/
├── kernel/              # Core kernel crate
│   ├── src/
│   │   ├── lib.rs       # Main entry
│   │   ├── prelude.rs   # Common imports
│   │   ├── sync/        # Sync primitives
│   │   ├── alloc/       # Allocator integration
│   │   ├── io/          # I/O traits
│   │   ├── device/      # Device model
│   │   ├── fs/          # Filesystem traits
│   │   ├── net/         # Network traits
│   │   └── ...
│   └── Cargo.toml
├── alloc/               # Kernel allocator
├── macros/              # Procedural macros
└── bindgen/             # Bindgen wrapper
```

---

## Writing Rust Kernel Modules

### Basic Module Template

```rust
// kernel/rust/my_module/src/lib.rs
//! My Kernel Module
//! 
//! Description of what this module does.

use kernel::prelude::*;
use kernel::module::{Module, ThisModule};
use kernel::str::CStr;

module! {
    type: MyModule,
    name: "my_module",
    author: "RUSTOS Team",
    description: "Example Rust kernel module",
    license: "GPL v2",
}

struct MyModule {
    // Module state
    data: u32,
}

impl Module for MyModule {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Loading my_module\n");
        
        // Initialization logic
        let data = 42;
        
        pr_info!("my_module initialized with data = {}\n", data);
        
        Ok(MyModule { data })
    }
}

impl Drop for MyModule {
    fn drop(&mut self) {
        pr_info!("Unloading my_module (data was {})\n", self.data);
    }
}
```

```toml
# kernel/rust/my_module/Cargo.toml
[package]
name = "my_module"
version = "0.1.0"
edition = "2021"

[dependencies]
kernel = { path = "../../../rust/kernel" }

[features]
default = []
```

### Character Device Driver

```rust
// kernel/rust/char_dev/src/lib.rs
use kernel::prelude::*;
use kernel::module::{Module, ThisModule};
use kernel::file::{File, Operations};
use kernel::chrdev::{Registration, CharDevice};
use kernel::str::CStr;
use kernel::sync::Arc;

module! {
    type: CharDevModule,
    name: "rust_chardev",
    author: "RUSTOS Team",
    description: "Rust character device example",
    license: "GPL v2",
}

struct CharDevModule {
    _registration: Registration<CharDev>,
}

struct CharDev {
    data: kernel::sync::Mutex<Vec<u8>>,
}

impl kernel::file::Operations for CharDev {
    type OpenData = Arc<Self>;
    
    fn open(_shared: &Arc<Self>, _file: &File) -> Result<Arc<Self>> {
        Ok(Arc::clone(_shared))
    }
    
    fn read(this: &Arc<Self>, _file: &File, buf: &mut kernel::io::UserSliceWriter, _offset: u64) -> Result<usize> {
        let data = this.data.lock();
        buf.write(data.as_slice())
    }
    
    fn write(this: &Arc<Self>, _file: &File, buf: &kernel::io::UserSliceReader, _offset: u64) -> Result<usize> {
        let mut data = this.data.lock();
        data.clear();
        buf.read_to_end(&mut data)
    }
}

impl Module for CharDevModule {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Loading rust_chardev\n");
        
        let dev = CharDev {
            data: kernel::sync::Mutex::new(Vec::new()),
        };
        
        let registration = CharDevice::new("rust_chardev")?
            .register(dev)?;
        
        Ok(CharDevModule { _registration: registration })
    }
}
```

### PCI Driver

```rust
// kernel/rust/pci_driver/src/lib.rs
use kernel::prelude::*;
use kernel::module::{Module, ThisModule};
use kernel::device::pci::{self, Device, DeviceId};
use kernel::str::CStr;

module! {
    type: PciDriverModule,
    name: "rust_pci_driver",
    author: "RUSTOS Team",
    description: "Rust PCI driver example",
    license: "GPL v2",
}

const MY_DEVICE_IDS: &[DeviceId] = &[
    DeviceId::new(0x1234, 0x5678), // Vendor, Device
];

struct PciDriverModule {
    _driver: pci::Driver<MyDriver>,
}

struct MyDriver {
    dev: Device,
}

impl pci::Driver for MyDriver {
    type DeviceData = MyDriver;
    
    fn probe(dev: Device, _id: &DeviceId) -> Result<Self::DeviceData> {
        pr_info!("Probing PCI device {:04x}:{:04x}\n", _id.vendor(), _id.device());
        
        // Enable device
        dev.enable()?;
        
        // Map BARs
        let bar0 = dev.bar(0, pci::BarType::Memory)?;
        pr_info!("BAR0: {:?}\n", bar0);
        
        // Configure MSI/MSI-X
        dev.enable_msix(1)?;
        
        Ok(MyDriver { dev })
    }
    
    fn remove(dev: &mut Self::DeviceData) {
        pr_info!("Removing PCI device\n");
        dev.dev.disable();
    }
}

impl Module for PciDriverModule {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Loading rust_pci_driver\n");
        
        let driver = pci::Driver::new("rust_pci_driver", MY_DEVICE_IDS)?;
        driver.register()?;
        
        Ok(PciDriverModule { _driver: driver })
    }
}
```

---

## Kernel Configuration for RUSTOS

### RUSTOS Kernel Config Fragment

```bash
# kernel/config/rustos-x86_64.config
# RUSTOS-specific kernel configuration

# General
CONFIG_LOCALVERSION="-rustos"
CONFIG_DEFAULT_HOSTNAME="rustos"
CONFIG_SWAP=y
CONFIG_SYSVIPC=y
CONFIG_POSIX_MQUEUE=y
CONFIG_CROSS_MEMORY_ATTACH=y
CONFIG_AUDIT=y
CONFIG_HAVE_ARCH_AUDITSYSCALL=y

# Performance
CONFIG_PREEMPT_VOLUNTARY=y
CONFIG_SCHED_CORE=y
CONFIG_SCHED_SMT=y
CONFIG_SCHED_MC=y
CONFIG_NUMA_BALANCING=y
CONFIG_NUMA_BALANCING_DEFAULT_ENABLED=y

# Memory
CONFIG_TRANSPARENT_HUGEPAGE=y
CONFIG_TRANSPARENT_HUGEPAGE_ALWAYS=y
CONFIG_ZSWAP=y
CONFIG_ZSWAP_COMPRESSOR_DEFAULT_ZSTD=y
CONFIG_ZSWAP_ZPOOL_DEFAULT_Z3FOLD=y

# Block
CONFIG_BLK_DEV_NVME=y
CONFIG_NVME_MULTIPATH=y
CONFIG_NVME_HWMON=y
CONFIG_BLK_DEV_LOOP=y
CONFIG_BLK_DEV_RAM=y
CONFIG_VIRTIO_BLK=y
CONFIG_SCSI=y
CONFIG_SCSI_LOWLEVEL=y

# Filesystems
CONFIG_EXT4_FS=y
CONFIG_EXT4_FS_POSIX_ACL=y
CONFIG_EXT4_FS_SECURITY=y
CONFIG_BTRFS_FS=y
CONFIG_BTRFS_FS_POSIX_ACL=y
CONFIG_XFS_FS=y
CONFIG_XFS_QUOTA=y
CONFIG_XFS_POSIX_ACL=y
CONFIG_F2FS_FS=y
CONFIG_F2FS_STAT_FS=y
CONFIG_F2FS_FS_XATTR=y
CONFIG_F2FS_FS_POSIX_ACL=y
CONFIG_OVERLAY_FS=y
CONFIG_OVERLAY_FS_REDIRECT_DIR=y
CONFIG_OVERLAY_FS_INDEX=y
CONFIG_SQUASHFS=y
CONFIG_SQUASHFS_ZSTD=y
CONFIG_SQUASHFS_XATTR=y
CONFIG_SQUASHFS_ZLIB=y
CONFIG_SQUASHFS_LZ4=y
CONFIG_SQUASHFS_XZ=y

# Network
CONFIG_NET=y
CONFIG_PACKET=y
CONFIG_UNIX=y
CONFIG_INET=y
CONFIG_IPV6=y
CONFIG_NETFILTER=y
CONFIG_NFTABLES=y
CONFIG_NF_TABLES_INET=y
CONFIG_NFT_CHAIN_ROUTE_IPV4=y
CONFIG_NFT_CHAIN_ROUTE_IPV6=y
CONFIG_BPF=y
CONFIG_BPF_SYSCALL=y
CONFIG_BPF_JIT=y
CONFIG_BPF_JIT_ALWAYS_ON=y
CONFIG_XDP_SOCKETS=y
CONFIG_XDP_SOCKETS_DIAG=y

# Wireless
CONFIG_CFG80211=y
CONFIG_MAC80211=y
CONFIG_RFKILL=y

# Graphics
CONFIG_DRM=y
CONFIG_DRM_KMS_HELPER=y
CONFIG_DRM_FBDEV_EMULATION=y
CONFIG_DRM_FBDEV_OVERALLOC=100
CONFIG_DRM_AMDGPU=y
CONFIG_DRM_AMDGPU_SI=y
CONFIG_DRM_AMDGPU_CIK=y
CONFIG_DRM_I915=y
CONFIG_DRM_I915_CAPTURE_ERROR=y
CONFIG_DRM_I915_COMPRESS_ERROR=y
CONFIG_DRM_I915_USERPTR=y
CONFIG_DRM_NOUVEAU=y
CONFIG_DRM_VIRTIO_GPU=y

# USB
CONFIG_USB=y
CONFIG_USB_XHCI_HCD=y
CONFIG_USB_EHCI_HCD=y
CONFIG_USB_OHCI_HCD=y
CONFIG_USB_STORAGE=y
CONFIG_USB_UAS=y

# Input
CONFIG_INPUT=y
CONFIG_INPUT_EVDEV=y
CONFIG_INPUT_KEYBOARD=y
CONFIG_INPUT_MOUSE=y
CONFIG_INPUT_TOUCHSCREEN=y

# Security
CONFIG_SECURITY=y
CONFIG_SECURITY_NETWORK=y
CONFIG_SECURITY_APPARMOR=y
CONFIG_SECURITY_APPARMOR_HASH=y
CONFIG_SECURITY_APPARMOR_HASH_DEFAULT="sha256"
CONFIG_SECURITY_LANDLOCK=y
CONFIG_SECURITY_YAMA=y
CONFIG_SECURITY_YAMA_STACKED=y
CONFIG_DEFAULT_SECURITY_APPARMOR=y
CONFIG_MODULE_SIG=y
CONFIG_MODULE_SIG_SHA512=y
CONFIG_MODULE_SIG_ALL=y
CONFIG_MODULE_SIG_KEY="certs/signing_key.pem"

# Rust
CONFIG_RUST=y
CONFIG_SAMPLES_RUST=y

# Debug
CONFIG_DEBUG_INFO=y
CONFIG_DEBUG_INFO_BTF=y
CONFIG_DEBUG_KERNEL=y
CONFIG_DEBUG_MISC=y
CONFIG_MAGIC_SYSRQ=y
CONFIG_MAGIC_SYSRQ_DEFAULT_ENABLE=0x1
CONFIG_DEBUG_FS=y
```

---

## Building RUSTOS Kernel

### Automated Build Script

```bash
#!/bin/bash
# build/scripts/build-kernel.sh

set -euo pipefail

KERNEL_VERSION="6.12.11"
RUSTOS_VERSION="1"
ARCH="x86_64"
JOBS=$(nproc)

# Directories
KERNEL_SRC="/usr/src/linux-${KERNEL_VERSION}"
BUILD_DIR="/tmp/kernel-build-${KERNEL_VERSION}"
OUTPUT_DIR="/tmp/kernel-output"

# Clean
rm -rf "${BUILD_DIR}" "${OUTPUT_DIR}"
mkdir -p "${BUILD_DIR}" "${OUTPUT_DIR}"

# Copy source
cp -r "${KERNEL_SRC}"/* "${BUILD_DIR}/"
cd "${BUILD_DIR}"

# Apply RUSTOS config
cat kernel/config/rustos-x86_64.config > .config

# Configure
make LLVM=1 olddefconfig

# Build
make LLVM=1 -j"${JOBS}" \
    KCFLAGS="-march=x86-64 -mtune=generic -O2 -pipe" \
    KCPPFLAGS="" \
    KLDFLAGS="" \
    2>&1 | tee "${OUTPUT_DIR}/build.log"

# Build Rust samples
make LLVM=1 -j"${JOBS}" samples/rust 2>&1 | tee -a "${OUTPUT_DIR}/build.log"

# Install modules
make LLVM=1 INSTALL_MOD_PATH="${OUTPUT_DIR}/rootfs" modules_install

# Install kernel
cp arch/x86/boot/bzImage "${OUTPUT_DIR}/vmlinuz-${KERNEL_VERSION}-rustos"
cp System.map "${OUTPUT_DIR}/System.map-${KERNEL_VERSION}-rustos"
cp .config "${OUTPUT_DIR}/config-${KERNEL_VERSION}-rustos"

# Generate initramfs
dracut --force --hostonly \
    --kver "${KERNEL_VERSION}-rustos" \
    --add "rustos" \
    "${OUTPUT_DIR}/initramfs-${KERNEL_VERSION}-rustos.img"

echo "Kernel build complete!"
echo "Output: ${OUTPUT_DIR}"
echo "  vmlinuz-${KERNEL_VERSION}-rustos"
echo "  initramfs-${KERNEL_VERSION}-rustos.img"
echo "  config-${KERNEL_VERSION}-rustos"
```

---

## Kernel Module Signing

```bash
# 1. Generate signing key
openssl req -new -x509 -newkey rsa:4096 -keyout signing_key.pem -out signing_cert.pem -nodes -days 3650 -subj "/CN=RUSTOS Kernel Signing/"

# 2. Convert to DER for kernel
openssl x509 -in signing_cert.pem -outform der -out signing_cert.der

# 3. Configure kernel
# CONFIG_MODULE_SIG_KEY="certs/signing_key.pem"

# 4. Sign modules
/scripts/sign-file sha512 signing_key.pem signing_cert.der module.ko

# 5. For Rust modules (built into kernel or as modules)
# Rust modules follow same signing process
```

---

## Debugging Kernel

### Kernel Log

```bash
# View kernel log
dmesg -T
dmesg -T -l err,warn

# Follow live
dmesg -w

# Filter by module
dmesg -T | grep -i rust
```

### Kernel Parameters

```bash
# Boot parameters for debugging
# GRUB_CMDLINE_LINUX_DEFAULT="loglevel=7 debug ignore_loglevel"

# Runtime
echo 7 > /proc/sys/kernel/printk
echo "module rust_* +p" > /sys/kernel/debug/dynamic_debug/control
```

### Kprobes/Tracepoints

```bash
# Trace kernel functions
echo 'p:myprobe kernel_function' > /sys/kernel/debug/tracing/kprobe_events
echo 1 > /sys/kernel/debug/tracing/events/kprobes/myprobe/enable
cat /sys/kernel/debug/tracing/trace

# Trace Rust module functions
echo 'p:myprobe rust_module_function' > /sys/kernel/debug/tracing/kprobe_events
```

### GDB/KGDB

```bash
# Enable KGDB
# GRUB_CMDLINE_LINUX_DEFAULT+=" kgdboc=ttyS0,115200 kgdbwait"

# Connect from host
gdb vmlinux
(gdb) target remote /dev/ttyS0
```

---

## Testing Kernel Changes

### Kselftest

```bash
# Build and run kernel self-tests
cd linux
make -C tools/testing/selftests TARGETS="rust" install
cd /tmp/kselftest
./run_kselftest.sh rust
```

### Rust-for-Linux Tests

```bash
# Run Rust samples
make LLVM=1 -j$(nproc) samples/rust

# Test specific sample
insmod samples/rust/rust_minimal.ko
dmesg -T | tail
rmmod rust_minimal
```

### Integration Testing

```bash
# Boot test in QEMU
qemu-system-x86_64 \
    -kernel /tmp/kernel-output/vmlinuz-6.12.11-rustos \
    -initrd /tmp/kernel-output/initramfs-6.12.11-rustos.img \
    -append "root=/dev/vda console=ttyS0 loglevel=7" \
    -drive file=/tmp/rustos-test.img,format=raw \
    -m 2G -nographic \
    -enable-kvm
```

---

## Upstreaming Rust Code

### Process

1. **Develop** in `kernel/rust/`
2. **Test** thoroughly on multiple hardware
3. **Format** with `rustfmt`
4. **Lint** with `clippy`
5. **Submit** to Rust-for-Linux mailing list
6. **Review** process
7. **Merge** into linux-next
8. **Backport** to 6.12 LTS if needed

### Coding Standards

```rust
// Follow kernel Rust style
// https://github.com/Rust-for-Linux/linux/blob/master/Documentation/rust/coding-style.md

// Use kernel::prelude::*
use kernel::prelude::*;

// Module declaration
module! {
    type: MyModule,
    name: "my_module",
    author: "Name <email>",
    description: "Description",
    license: "GPL v2",
}

// Error handling with Result
fn my_function() -> Result<u32> {
    // Use ? operator
    let value = some_fallible_call()?;
    Ok(value)
}

// Logging
use kernel::pr_info;
use kernel::pr_err;

pr_info!("Information message\n");
pr_err!("Error: {}\n", err);

// No panic in production code
// Use Result and handle errors
```

---

## Resources

- [Rust-for-Linux Repository](https://github.com/Rust-for-Linux/linux)
- [Rust-for-Linux Documentation](https://docs.rust-for-linux.org/)
- [Kernel Rust Coding Style](https://github.com/Rust-for-Linux/linux/blob/master/Documentation/rust/coding-style.md)
- [Rust Kernel Samples](https://github.com/Rust-for-Linux/linux/tree/master/samples/rust)
- [Void Linux Kernel Packages](https://github.com/void-linux/void-packages/tree/master/srcpkgs/linux)

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*