# Driver Development

## Overview

This chapter covers developing Linux kernel drivers in Rust using the **Rust-for-Linux** infrastructure. RUSTOS leverages the upstream Rust support in Linux 6.12+ to progressively replace C drivers with memory-safe Rust implementations.

### Why Rust Drivers?

| Benefit | Description |
|---------|-------------|
| **Memory Safety** | Eliminates buffer overflows, use-after-free, double-free |
| **Concurrency Safety** | Prevents data races at compile time |
| **Explicit Error Handling** | `Result<T, E>` forces handling of all error paths |
| **Type Safety** | Strong typing for device registers, DMA addresses, IRQs |
| **Modern Tooling** | `cargo`, `clippy`, `rustfmt`, `rust-analyzer` |

---

## Prerequisites

### Kernel Requirements

| Requirement | Version |
|-------------|---------|
| Linux Kernel | 6.12+ (LTS) |
| Rust Toolchain | nightly-2024-01-01+ |
| `rust-src` component | Required |
| `bindgen` | 0.69+ |
| LLVM/Clang | 17+ |

### Setup

```bash
# 1. Install Rust nightly for kernel
rustup toolchain install nightly-2024-01-01
rustup component add rust-src --toolchain nightly-2024-01-01
rustup default nightly-2024-01-01

# 2. Install bindgen
cargo install bindgen-cli --locked

# 3. Clone kernel source
git clone --depth 1 --branch v6.12.11 https://github.com/torvalds/linux
cd linux

# 4. Configure for Rust
make LLVM=1 menuconfig
# Enable: CONFIG_RUST=y
#         CONFIG_SAMPLES_RUST=y

# 5. Build kernel with Rust support
make LLVM=1 -j$(nproc)
make LLVM=1 -j$(nproc) samples/rust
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
        PCI[PCI Subsystem]
    end
    
    subgraph RL["Rust-for-Linux Infrastructure"]
        BINDINGS[kernel crate<br/>Auto-generated bindings]
        MACROS[Macros<br/>module!, init!, etc.]
        PRELUDE[prelude<br/>Common imports]
        ALLOC[alloc<br/>Kernel allocator]
        SYNC[Sync primitives<br/>Mutex, SpinLock, Arc]
        DMA[DMA API<br/>Safe DMA mapping]
        INTERRUPTS[Interrupt Handling]
    end
    
    subgraph RD["Rust Drivers"]
        CHAR[Character Devices]
        BLOCK_DRV[Block Drivers]
        NET_DRV[Network Drivers]
        GPIO[GPIO/I2C/SPI]
        FS[Filesystem Helpers]
        HID[HID/Input]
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
│   │   ├── lib.rs       # Main entry point
│   │   ├── prelude.rs   # Common imports
│   │   ├── sync/        # Sync primitives
│   │   ├── alloc/       # Allocator integration
│   │   ├── io/          # I/O traits (read/write)
│   │   ├── device/      # Device model
│   │   ├── fs/          # Filesystem traits
│   │   ├── net/         # Network traits
│   │   ├── dma/         # DMA API
│   │   ├── interrupt/   # Interrupt handling
│   │   ├── pci/         # PCI subsystem
│   │   ├── platform/    # Platform devices
│   │   └── ...
│   └── Cargo.toml
├── alloc/               # Kernel allocator wrapper
├── macros/              # Procedural macros
└── bindgen/             # Bindgen wrapper
```

---

## Writing a Character Device Driver

### Basic Structure

```rust
// kernel/rust/my_chardev/src/lib.rs
//! Example Rust Character Device Driver
//! 
//! This driver demonstrates the basic structure of a Rust kernel module
//! implementing a character device.

use kernel::prelude::*;
use kernel::module::{Module, ThisModule};
use kernel::file::{File, Operations};
use kernel::chrdev::{Registration, CharDevice};
use kernel::str::CStr;
use kernel::sync::Arc;

module! {
    type: MyCharDevModule,
    name: "my_chardev",
    author: "RUSTOS Team <team@rustos.org>",
    description: "Example Rust character device driver",
    license: "GPL v2",
}

struct MyCharDevModule {
    _registration: Registration<CharDev>,
}

struct CharDev {
    // Use kernel's Mutex for thread-safe interior mutability
    buffer: kernel::sync::Mutex<Vec<u8>>,
}

impl kernel::file::Operations for CharDev {
    type OpenData = Arc<Self>;
    
    fn open(_shared: &Arc<Self>, _file: &File) -> Result<Arc<Self>> {
        pr_info!("my_chardev: open\n");
        Ok(Arc::clone(_shared))
    }
    
    fn read(
        this: &Arc<Self>, 
        _file: &File, 
        buf: &mut kernel::io::UserSliceWriter, 
        _offset: u64
    ) -> Result<usize> {
        let data = this.buffer.lock();
        let len = core::cmp::min(data.len(), buf.remaining());
        buf.write(&data[..len])?;
        pr_info!("my_chardev: read {} bytes\n", len);
        Ok(len)
    }
    
    fn write(
        this: &Arc<Self>, 
        _file: &File, 
        buf: &kernel::io::UserSliceReader, 
        _offset: u64
    ) -> Result<usize> {
        let mut data = this.buffer.lock();
        data.clear();
        let len = buf.read_to_end(&mut data)?;
        pr_info!("my_chardev: wrote {} bytes\n", len);
        Ok(len)
    }
    
    fn release(this: &Arc<Self>, _file: &File) -> Result<()> {
        pr_info!("my_chardev: release\n");
        Ok(())
    }
}

impl Module for MyCharDevModule {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Loading my_chardev module\n");
        
        let dev = CharDev {
            buffer: kernel::sync::Mutex::new(Vec::new()),
        };
        
        // Register character device (allocates major number dynamically)
        let registration = CharDevice::new("my_chardev")?
            .register(dev)?;
        
        Ok(MyCharDevModule { _registration: registration })
    }
}

impl Drop for MyCharDevModule {
    fn drop(&mut self) {
        pr_info!("Unloading my_chardev module\n");
    }
}
```

### Cargo.toml

```toml
# kernel/rust/my_chardev/Cargo.toml
[package]
name = "my_chardev"
version = "0.1.0"
edition = "2021"
description = "Example Rust character device driver"
license = "GPL-2.0"
repository = "https://github.com/rustos/rustos"

[dependencies]
kernel = { path = "../../../rust/kernel" }

[features]
default = []

[profile.release]
strip = true
lto = true
codegen-units = 1
panic = "abort"
```

### Build and Test

```bash
# Build the module
cd linux
make LLVM=1 -j$(nproc) M=rust/my_chardev

# Load module
sudo insmod rust/my_chardev/my_chardev.ko
dmesg -T | tail

# Test device
echo "Hello Rust!" | sudo tee /dev/my_chardev
sudo cat /dev/my_chardev

# Unload
sudo rmmod my_chardev
```

---

## Writing a PCI Driver

### PCI Driver Structure

```rust
// kernel/rust/my_pci_driver/src/lib.rs
//! Example Rust PCI Driver

use kernel::prelude::*;
use kernel::module::{Module, ThisModule};
use kernel::device::pci::{self, Device, DeviceId, BarType};
use kernel::str::CStr;

module! {
    type: MyPciDriverModule,
    name: "my_pci_driver",
    author: "RUSTOS Team",
    description: "Example Rust PCI driver",
    license: "GPL v2",
}

// Device IDs this driver supports
const MY_DEVICE_IDS: &[DeviceId] = &[
    DeviceId::new(0x8086, 0x1234),  // Intel example
    DeviceId::new(0x10de, 0x5678),  // NVIDIA example
];

struct MyPciDriverModule {
    _driver: pci::Driver<MyDriver>,
}

struct MyDriver {
    dev: Device,
    bar0: Option<pci::Bar>,
}

impl pci::Driver for MyDriver {
    type DeviceData = MyDriver;
    
    fn probe(dev: Device, _id: &DeviceId) -> Result<Self::DeviceData> {
        pr_info!("Probing PCI device {:04x}:{:04x}\n", _id.vendor(), _id.device());
        
        // Enable device (memory + IO + bus master)
        dev.enable()?;
        
        // Map BAR0 (memory-mapped registers)
        let bar0 = match dev.bar(0, BarType::Memory) {
            Ok(bar) => {
                pr_info!("BAR0 mapped: {:?}\n", bar);
                Some(bar)
            }
            Err(e) => {
                pr_warn!("Failed to map BAR0: {:?}\n", e);
                None
            }
        };
        
        // Configure MSI/MSI-X interrupts
        if let Err(e) = dev.enable_msix(1) {
            pr_warn!("MSI-X not available, trying MSI: {:?}\n", e);
            dev.enable_msi()?;
        }
        
        Ok(MyDriver { dev, bar0 })
    }
    
    fn remove(dev: &mut Self::DeviceData) {
        pr_info!("Removing PCI device\n");
        dev.dev.disable();
    }
}

impl Module for MyPciDriverModule {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Loading my_pci_driver\n");
        
        let driver = pci::Driver::new("my_pci_driver", MY_DEVICE_IDS)?;
        driver.register()?;
        
        Ok(MyPciDriverModule { _driver: driver })
    }
}
```

### PCI Driver with Interrupt Handling

```rust
use kernel::interrupt::{InterruptHandler, InterruptLine};
use kernel::sync::Arc;

struct MyDriver {
    dev: Device,
    bar0: pci::Bar,
    irq: Arc<InterruptLine>,
    data: kernel::sync::Mutex<Vec<u8>>,
}

impl pci::Driver for MyDriver {
    type DeviceData = Arc<Self>;
    
    fn probe(dev: Device, _id: &DeviceId) -> Result<Self::DeviceData> {
        dev.enable()?;
        let bar0 = dev.bar(0, BarType::Memory)?;
        
        // Allocate interrupt line
        let irq = dev.request_irq(pci::InterruptType::MSIX, 0)?;
        
        let driver = Arc::new(MyDriver {
            dev,
            bar0,
            irq,
            data: kernel::sync::Mutex::new(Vec::new()),
        });
        
        // Register interrupt handler
        let handler = MyInterruptHandler { driver: Arc::clone(&driver) };
        irq.register_handler(handler)?;
        irq.enable();
        
        Ok(driver)
    }
    
    fn remove(dev: &mut Self::DeviceData) {
        dev.irq.disable();
        dev.dev.disable();
    }
}

struct MyInterruptHandler {
    driver: Arc<MyDriver>,
}

impl InterruptHandler for MyInterruptHandler {
    fn handle(&self) -> Result<()> {
        // Read interrupt status from device
        let status = unsafe { self.driver.bar0.read_volatile(0x00) as u32 };
        
        if status & 0x1 != 0 {
            // Data ready - read from device
            let data = unsafe { self.driver.bar0.read_volatile(0x10) as u8 };
            self.driver.data.lock().push(data);
        }
        
        // Acknowledge interrupt
        unsafe { self.driver.bar0.write_volatile(0x04, 0x1u32) };
        
        Ok(())
    }
}
```

---

## DMA and Memory Management

### Safe DMA Mapping

```rust
use kernel::dma::{DmaBuffer, Direction};

fn setup_dma(dev: &Device) -> Result<DmaBuffer> {
    // Allocate coherent DMA buffer (4KB)
    let mut buffer = DmaBuffer::new(4096, Direction::Bidirectional)?;
    
    // Get DMA address for device
    let dma_addr = buffer.dma_addr();
    pr_info!("DMA buffer at phys={:?}, virt={:p}\n", dma_addr, buffer.as_ptr());
    
    // Write to buffer (CPU side)
    buffer.as_mut_slice()[..12].copy_from_slice(b"Hello DMA!");
    
    // Sync for device (if needed)
    buffer.sync_for_device(Direction::ToDevice);
    
    // Program device with DMA address
    // device.register_write(DMA_ADDR_REG, dma_addr.as_u64());
    
    Ok(buffer)
}
```

### Scatter-Gather Lists

```rust
use kernel::dma::{DmaBuffer, Direction, ScatterGather};

fn setup_sg_dma(dev: &Device, pages: &[kernel::mm::Page]) -> Result<ScatterGather> {
    // Build scatter-gather list from pages
    let sg = ScatterGather::from_pages(pages, Direction::Bidirectional)?;
    
    pr_info!("SG list: {} entries\n", sg.len());
    
    for (i, entry) in sg.iter().enumerate() {
        pr_info!("  SG[{}]: dma_addr={:?}, len={}\n", i, entry.dma_addr(), entry.len());
    }
    
    Ok(sg)
}
```

---

## GPIO/I2C/SPI Drivers

### GPIO Driver Example

```rust
use kernel::prelude::*;
use kernel::module::{Module, ThisModule};
use kernel::gpio::{GpioChip, GpioLine, Direction as GpioDirection};
use kernel::str::CStr;

module! {
    type: MyGpioDriver,
    name: "my_gpio_driver",
    author: "RUSTOS Team",
    description: "Example GPIO driver",
    license: "GPL v2",
}

struct MyGpioDriver {
    _chip: GpioChip,
}

impl Module for MyGpioDriver {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Loading my_gpio_driver\n");
        
        // Get GPIO chip (e.g., gpiochip0)
        let chip = GpioChip::new("gpiochip0")?;
        
        // Request GPIO line 17 as output
        let line = chip.request_line(17, "my_driver_led")?;
        line.set_direction(GpioDirection::Output)?;
        line.set_value(1)?;  // Turn on LED
        
        // Request GPIO line 18 as input with interrupt
        let line_in = chip.request_line(18, "my_driver_button")?;
        line_in.set_direction(GpioDirection::Input)?;
        line_in.set_debounce(1000)?;  // 1ms debounce
        
        // Register interrupt handler
        // line_in.request_interrupt(...)
        
        Ok(MyGpioDriver { _chip: chip })
    }
}
```

### I2C Driver Example

```rust
use kernel::i2c::{I2cClient, I2cDriver, I2cDeviceId};
use kernel::prelude::*;
use kernel::module::{Module, ThisModule};

struct MyI2cDriver;

impl I2cDriver for MyI2cDriver {
    type DeviceData = MyI2cDevice;
    
    fn probe(client: I2cClient, _id: &I2cDeviceId) -> Result<Self::DeviceData> {
        pr_info!("Probing I2C device at 0x{:02x}\n", client.addr());
        
        // Verify device ID
        let whoami = client.read_byte_data(0x0F)?;  // WHO_AM_I register
        if whoami != 0x68 {
            return Err(EINVAL);
        }
        
        // Configure device
        client.write_byte_data(0x20, 0x00)?;  // CTRL_REG1
        client.write_byte_data(0x23, 0x00)?;  // CTRL_REG4
        
        Ok(MyI2cDevice { client })
    }
    
    fn remove(dev: &mut Self::DeviceData) {
        // Cleanup
    }
}

struct MyI2cDevice {
    client: I2cClient,
}

impl MyI2cDevice {
    fn read_sensor(&self) -> Result<(i16, i16, i16)> {
        let xl = self.client.read_byte_data(0x28)? as i16;
        let xh = self.client.read_byte_data(0x29)? as i16;
        let x = (xh << 8) | xl;
        
        let yl = self.client.read_byte_data(0x2A)? as i16;
        let yh = self.client.read_byte_data(0x2B)? as i16;
        let y = (yh << 8) | yl;
        
        let zl = self.client.read_byte_data(0x2C)? as i16;
        let zh = self.client.read_byte_data(0x2D)? as i16;
        let z = (zh << 8) | zl;
        
        Ok((x, y, z))
    }
}
```

---

## Network Driver (XDP/BPF Compatible)

### Basic Network Driver Structure

```rust
use kernel::prelude::*;
use kernel::module::{Module, ThisModule};
use kernel::net::{NetDevice, NetDeviceOps, Packet, RxHandler};
use kernel::device::pci::{self, Device, DeviceId};
use kernel::str::CStr;

module! {
    type: MyNetDriverModule,
    name: "my_net_driver",
    author: "RUSTOS Team",
    description: "Example Rust network driver",
    license: "GPL v2",
}

const MY_NET_DEVICE_IDS: &[DeviceId] = &[
    DeviceId::new(0x8086, 0x1533),  // Intel I210
];

struct MyNetDriverModule {
    _driver: pci::Driver<MyNetDriver>,
}

struct MyNetDriver {
    dev: Device,
    netdev: NetDevice,
    rx_ring: RxRing,
    tx_ring: TxRing,
}

struct RxRing {
    // RX descriptor ring
    descriptors: Vec<RxDesc>,
    buffers: Vec<DmaBuffer>,
}

struct TxRing {
    // TX descriptor ring
    descriptors: Vec<TxDesc>,
}

impl pci::Driver for MyNetDriver {
    type DeviceData = MyNetDriver;
    
    fn probe(dev: Device, _id: &DeviceId) -> Result<Self::DeviceData> {
        dev.enable()?;
        
        // Map registers
        let bar0 = dev.bar(0, pci::BarType::Memory)?;
        
        // Allocate net device
        let netdev = NetDevice::new("eth%d")?;
        
        // Initialize rings
        let rx_ring = RxRing::new(256)?;
        let tx_ring = TxRing::new(256)?;
        
        let driver = MyNetDriver {
            dev,
            netdev,
            rx_ring,
            tx_ring,
        };
        
        // Register netdev
        driver.netdev.register()?;
        
        // Enable MSI-X
        driver.dev.enable_msix(2)?;
        
        Ok(driver)
    }
    
    fn remove(dev: &mut Self::DeviceData) {
        dev.netdev.unregister();
        dev.dev.disable();
    }
}

impl NetDeviceOps for MyNetDriver {
    fn start_xmit(&self, packet: Packet) -> Result<()> {
        // Transmit packet
        self.tx_ring.enqueue(packet)
    }
    
    fn rx_handler(&self) -> RxHandler {
        RxHandler::new(|packet| {
            // Process received packet
            self.rx_ring.process(packet)
        })
    }
    
    fn set_mac_address(&self, addr: &[u8; 6]) -> Result<()> {
        // Program MAC address into hardware
        Ok(())
    }
}

impl Module for MyNetDriverModule {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        let driver = pci::Driver::new("my_net_driver", MY_NET_DEVICE_IDS)?;
        driver.register()?;
        Ok(MyNetDriverModule { _driver: driver })
    }
}
```

### XDP Support

```rust
use kernel::bpf::{XdpProgram, XdpAction};

impl MyNetDriver {
    fn run_xdp(&self, packet: &mut Packet) -> XdpAction {
        // Get attached XDP program
        if let Some(prog) = self.netdev.xdp_program() {
            // Run XDP program
            match prog.run(packet) {
                XdpAction::Pass => XdpAction::Pass,
                XdpAction::Drop => XdpAction::Drop,
                XdpAction::Tx => {
                    // Redirect to another interface
                    self.tx_ring.enqueue_xdp(packet);
                    XdpAction::Tx
                }
                XdpAction::Redirect => {
                    // Redirect via XDP_REDIRECT
                    XdpAction::Redirect
                }
            }
        } else {
            XdpAction::Pass
        }
    }
}
```

---

## Filesystem Helper

### Ext4/Btrfs Helper Module

```rust
use kernel::prelude::*;
use kernel::module::{Module, ThisModule};
use kernel::fs::{Inode, File, SuperBlock, FileSystemType};
use kernel::str::CStr;

module! {
    type: MyFsHelper,
    name: "my_fs_helper",
    author: "RUSTOS Team",
    description: "Rust filesystem helper for ext4/btrfs",
    license: "GPL v2",
}

struct MyFsHelper;

impl Module for MyFsHelper {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Loading filesystem helper\n");
        
        // Register filesystem operations
        // This is a helper, not a full filesystem implementation
        // Full FS implementation requires more infrastructure
        
        Ok(MyFsHelper)
    }
}

// Helper functions for existing filesystems
pub fn ext4_verify_checksum(sb: &SuperBlock) -> Result<bool> {
    // Verify ext4 checksums using Rust
    Ok(true)
}

pub fn btrfs_verify_csum(inode: &Inode, data: &[u8]) -> Result<bool> {
    // Verify Btrfs checksums
    Ok(true)
}
```

---

## Testing and Validation

### Kernel Self-Tests

```bash
# Build and run kernel self-tests for Rust
cd linux
make -C tools/testing/selftests TARGETS="rust" install
cd /tmp/kselftest
./run_kselftest.sh rust
```

### Module Testing

```bash
# Load and test module
sudo insmod my_driver.ko
dmesg -T | grep my_driver

# Test functionality
# ... device-specific tests ...

# Check for memory leaks
sudo cat /sys/module/my_driver/refcnt

# Unload
sudo rmmod my_driver
dmesg -T | tail
```

### Static Analysis

```bash
# Clippy linting
cd linux/rust/my_driver
cargo clippy --target=x86_64-unknown-linux-gnu -- -D warnings

# Format check
cargo fmt --check

# Run tests
cargo test --target=x86_64-unknown-linux-gnu
```

---

## Integration with RUSTOS Build System

### Kernel Module Package Template

```bash
# packages/kernel/my-driver/template
pkgname=rustos-kernel-my-driver
version=1.0.0
revision=1
build_style=makefile
short_desc="RUSTOS Rust kernel driver: my_driver"
maintainer="RUSTOS Team <team@rustos.org>"
license="GPL-2.0"
homepage="https://github.com/rustos/rustos"
distfiles="https://github.com/rustos/rustos/archive/refs/tags/kernel-my-driver-${version}.tar.gz"
checksum="sha256:..."

build_depends="linux-headers rust bindgen clang llvm"
run_depends="linux6.12"

make_build_args="LLVM=1 M=kernel/rust/my_driver"
make_install_args="LLVM=1 M=kernel/rust/my_driver INSTALL_MOD_PATH=$DESTDIR"

post_install() {
    # Sign module
    /scripts/sign-file sha512 \
        /path/to/signing_key.pem \
        /path/to/signing_cert.der \
        $DESTDIR/lib/modules/$(uname -r)/kernel/drivers/my_driver.ko
}
```

---

## Best Practices

### Do's

| Practice | Reason |
|----------|--------|
| Use `kernel::prelude::*` | Standard imports |
| Use `Result<T, E>` everywhere | Explicit error handling |
| Use kernel sync primitives (`Mutex`, `SpinLock`, `Arc`) | Correct locking in kernel context |
| Use `pr_info!`, `pr_err!`, `pr_debug!` macros | Kernel logging |
| Implement `Drop` for cleanup | RAII pattern |
| Use `#[repr(C)]` for hardware structures | ABI compatibility |
| Document unsafe blocks with `// SAFETY:` comments | Audit trail |

### Don'ts

| Anti-pattern | Reason |
|--------------|--------|
| `unwrap()` or `expect()` in production | Panic = kernel oops |
| `std::sync::Mutex` | Not available in kernel |
| `Box::leak()` | Memory leak |
| Blocking in interrupt context | Deadlocks |
| Allocating with `kmalloc` directly | Use kernel's `alloc` crate |
| Direct pointer arithmetic | Use safe wrappers |

---

## Debugging Kernel Modules

### Logging

```bash
# View kernel log
dmesg -T
dmesg -T | grep -i my_driver

# Dynamic debug
echo "module my_driver +p" > /sys/kernel/debug/dynamic_debug/control
echo 7 > /proc/sys/kernel/printk
```

### Kprobes

```bash
# Trace function entry/exit
echo 'p:my_probe my_driver_function' > /sys/kernel/debug/tracing/kprobe_events
echo 1 > /sys/kernel/debug/tracing/events/kprobes/my_probe/enable
cat /sys/kernel/debug/tracing/trace
```

### KGDB

```bash
# Boot with KGDB
# GRUB_CMDLINE_LINUX_DEFAULT+=" kgdboc=ttyS0,115200 kgdbwait"

# Connect
gdb vmlinux
(gdb) target remote /dev/ttyS0
```

---

## Resources

- [Rust-for-Linux Repository](https://github.com/Rust-for-Linux/linux)
- [Rust-for-Linux Documentation](https://docs.rust-for-linux.org/)
- [Kernel Rust Coding Style](https://github.com/Rust-for-Linux/linux/blob/master/Documentation/rust/coding-style.md)
- [Rust Kernel Samples](https://github.com/Rust-for-Linux/linux/tree/master/samples/rust)
- [RUSTOS Kernel Development](KERNEL_DEVELOPMENT.md)

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*