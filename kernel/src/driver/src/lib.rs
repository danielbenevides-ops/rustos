//! Rust kernel driver template
//!
//! This module provides a template for writing kernel drivers in Rust.
//! It demonstrates PCI, platform device, interrupt handling, DMA, and I/O operations.

#![no_std]
#![feature(alloc_error_handler)]
#![feature(lang_items)]
#![feature(panic_info_message)]

extern crate alloc;

use rust_kernel_common::*;
use kernel::prelude::*;
use kernel::module::{Module, ModuleInit, ModuleExit};
use kernel::device::{Device, DeviceType, Driver, PlatformDriver, PlatformDevice};
use kernel::pci::{PciDevice, PciDriver, PciDeviceId};
use kernel::interrupt::{InterruptHandler, InterruptLine, InterruptFlags};
use kernel::dma::{DmaDirection, DmaBuffer, DmaMapping};
use kernel::io::{IoMem, IoPort};
use kernel::sync::{Arc, Mutex, SpinLock};
use kernel::alloc::{string::String, vec::Vec, boxed::Box};
use kernel::error::{Error, Result};
use kernel::delay;
use kernel::workqueue::{WorkQueue, Work};
use kernel::timer::{Timer, TimerFlags};
use kernel::kthread::{KernelThread, ThreadFlags};
use kernel::completion::Completion;
use kernel::atomic::{AtomicU32, AtomicBool, Ordering};
use kernel::refcount::RefCount;
use kernel::rcupdate::Rcu;
use kernel::list::ListHead;
use kernel::str::CStr;

// Include generated bindings
include!(concat!(env!("OUT_DIR"), "/bindings.rs"));

/// Driver name
const DRIVER_NAME: &CStr = c_str!("rust_driver");

/// Driver version
const DRIVER_VERSION: &CStr = c_str!("0.1.0");

/// Module metadata
rust_module_license!("GPL");
rust_module_author!("Rust-for-Linux Team");
rust_module_description!("Rust kernel driver template");
rust_module_version!("0.1.0");
rust_module_alias!("pci:v* d* sv* sd* bc* sc* i*");
rust_module_alias!("platform:rust_driver");

/// Device private data structure
#[derive(Debug)]
struct RustDevice {
    /// PCI device (if PCI)
    pci_dev: Option<Arc<PciDevice>>,
    /// Platform device (if platform)
    platform_dev: Option<Arc<PlatformDevice>>,
    /// Device memory regions
    mem_regions: Vec<IoMem>,
    /// I/O port regions
    port_regions: Vec<IoPort>,
    /// Interrupt line
    irq: Option<InterruptLine>,
    /// DMA buffers
    dma_buffers: Vec<DmaBuffer>,
    /// Device state
    state: Mutex<DeviceState>,
    /// Reference count
    refcount: RefCount,
    /// Statistics
    stats: DeviceStats,
}

/// Device state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeviceState {
    Uninitialized,
    Initializing,
    Ready,
    Suspended,
    Error,
}

/// Device statistics
#[derive(Debug, Default)]
struct DeviceStats {
    interrupts: AtomicU32,
    dma_tx_bytes: AtomicU32,
    dma_rx_bytes: AtomicU32,
    io_reads: AtomicU32,
    io_writes: AtomicU32,
    errors: AtomicU32,
}

impl RustDevice {
    /// Create a new device instance
    fn new() -> Self {
        Self {
            pci_dev: None,
            platform_dev: None,
            mem_regions: Vec::new(),
            port_regions: Vec::new(),
            irq: None,
            dma_buffers: Vec::new(),
            state: Mutex::new(DeviceState::Uninitialized),
            refcount: RefCount::new(),
            stats: DeviceStats::default(),
        }
    }

    /// Initialize PCI device
    fn init_pci(&mut self, pci_dev: Arc<PciDevice>) -> Result<()> {
        klog!(Info, "Initializing PCI device: {:?}", pci_dev);

        // Enable device
        pci_dev.enable_device()?;

        // Request regions
        let regions = pci_dev.request_regions(DRIVER_NAME)?;
        for region in regions {
            self.mem_regions.push(region);
        }

        // Set DMA mask
        pci_dev.set_dma_mask(0xFFFFFFFFFFFFFFFF)?;

        // Enable MSI/MSI-X if available
        if pci_dev.enable_msi().is_ok() {
            klog!(Info, "MSI enabled");
        } else if pci_dev.enable_msix(1).is_ok() {
            klog!(Info, "MSI-X enabled");
        }

        // Map memory regions
        for region in &mut self.mem_regions {
            region.map()?;
        }

        self.pci_dev = Some(pci_dev);
        *self.state.lock() = DeviceState::Ready;
        Ok(())
    }

    /// Initialize platform device
    fn init_platform(&mut self, platform_dev: Arc<PlatformDevice>) -> Result<()> {
        klog!(Info, "Initializing platform device: {:?}", platform_dev);

        // Get memory resources
        let resources = platform_dev.get_resources();
        for resource in resources {
            if resource.is_mem() {
                let mem = IoMem::new(resource.start, resource.size)?;
                mem.map()?;
                self.mem_regions.push(mem);
            } else if resource.is_io() {
                let port = IoPort::new(resource.start, resource.size)?;
                self.port_regions.push(port);
            }
        }

        // Get interrupt
        if let Some(irq) = platform_dev.get_irq(0) {
            self.irq = Some(irq);
        }

        self.platform_dev = Some(platform_dev);
        *self.state.lock() = DeviceState::Ready;
        Ok(())
    }

    /// Setup interrupt handler
    fn setup_interrupt(&mut self, handler: Box<dyn InterruptHandler>) -> Result<()> {
        if let Some(irq) = &self.irq {
            irq.request_handler(
                handler,
                InterruptFlags::SHARED | InterruptFlags::THREADED,
                DRIVER_NAME,
                self,
            )?;
            klog!(Info, "Interrupt handler registered");
        }
        Ok(())
    }

    /// Allocate DMA buffer
    fn alloc_dma_buffer(&mut self, size: usize, direction: DmaDirection) -> Result<DmaBuffer> {
        let dev = self.get_device()?;
        let buffer = dev.alloc_dma_buffer(size, direction)?;
        self.dma_buffers.push(buffer.clone());
        Ok(buffer)
    }

    /// Read from device memory
    fn read_reg(&self, offset: usize) -> u32 {
        if let Some(region) = self.mem_regions.first() {
            self.stats.io_reads.fetch_add(1, Ordering::Relaxed);
            region.read::<u32>(offset)
        } else {
            0
        }
    }

    /// Write to device memory
    fn write_reg(&self, offset: usize, value: u32) {
        if let Some(region) = self.mem_regions.first() {
            self.stats.io_writes.fetch_add(1, Ordering::Relaxed);
            region.write(offset, value);
        }
    }

    /// Get underlying device for DMA operations
    fn get_device(&self) -> Result<&dyn DmaMapping> {
        if let Some(pci) = &self.pci_dev {
            Ok(pci.as_ref())
        } else if let Some(platform) = &self.platform_dev {
            Ok(platform.as_ref())
        } else {
            Err(Error::ENODEV)
        }
    }

    /// Get statistics
    fn get_stats(&self) -> DeviceStatsSnapshot {
        DeviceStatsSnapshot {
            interrupts: self.stats.interrupts.load(Ordering::Relaxed),
            dma_tx_bytes: self.stats.dma_tx_bytes.load(Ordering::Relaxed),
            dma_rx_bytes: self.stats.dma_rx_bytes.load(Ordering::Relaxed),
            io_reads: self.stats.io_reads.load(Ordering::Relaxed),
            io_writes: self.stats.io_writes.load(Ordering::Relaxed),
            errors: self.stats.errors.load(Ordering::Relaxed),
        }
    }
}

/// Statistics snapshot for userspace
#[derive(Debug)]
struct DeviceStatsSnapshot {
    interrupts: u32,
    dma_tx_bytes: u32,
    dma_rx_bytes: u32,
    io_reads: u32,
    io_writes: u32,
    errors: u32,
}

/// Interrupt handler for the device
struct DeviceInterruptHandler {
    device: Arc<RustDevice>,
}

impl InterruptHandler for DeviceInterruptHandler {
    fn handle(&self, _irq: u32, _dev_id: *mut core::ffi::c_void) -> kernel::interrupt::IrqReturn {
        let device = &self.device;
        device.stats.interrupts.fetch_add(1, Ordering::Relaxed);

        // Read interrupt status
        let status = device.read_reg(0x00); // Interrupt status register

        // Handle interrupt
        if status != 0 {
            // Clear interrupt
            device.write_reg(0x04, status); // Interrupt clear register

            // Schedule work for bottom half
            // (In real driver, you'd queue work here)
        }

        kernel::interrupt::IrqReturn::Handled
    }

    fn thread_fn(&self, _irq: u32, _dev_id: *mut core::ffi::c_void) {
        // Threaded interrupt handler (bottom half)
        // Process deferred work here
    }
}

/// PCI driver implementation
struct RustPciDriver;

impl PciDriver for RustPciDriver {
    type Device = RustDevice;

    const NAME: &'static CStr = DRIVER_NAME;
    const ID_TABLE: &'static [PciDeviceId] = &[
        PciDeviceId::new(0x1234, 0x5678), // Example vendor/device ID
        PciDeviceId::new(0x8086, 0x1234), // Intel example
    ];

    fn probe(pci_dev: Arc<PciDevice>, _id: &PciDeviceId) -> Result<Self::Device> {
        klog!(Info, "PCI probe: {:?}", pci_dev);

        let mut device = RustDevice::new();
        device.init_pci(pci_dev)?;

        // Setup interrupt
        let handler = Box::new(DeviceInterruptHandler {
            device: Arc::new(device),
        });
        // Note: In real code, you'd store the handler and register it properly

        Ok(device)
    }

    fn remove(device: &mut Self::Device) {
        klog!(Info, "PCI remove");
        *device.state.lock() = DeviceState::Uninitialized;

        // Cleanup DMA buffers
        for buffer in &device.dma_buffers {
            buffer.free();
        }

        // Unmap memory regions
        for region in &mut device.mem_regions {
            region.unmap();
        }

        // Release regions
        if let Some(pci) = &device.pci_dev {
            pci.release_regions();
            pci.disable_device();
        }
    }

    fn suspend(device: &mut Self::Device, _state: kernel::pm::PmState) -> Result<()> {
        klog!(Info, "PCI suspend");
        *device.state.lock() = DeviceState::Suspended;
        Ok(())
    }

    fn resume(device: &mut Self::Device) -> Result<()> {
        klog!(Info, "PCI resume");
        *device.state.lock() = DeviceState::Ready;
        Ok(())
    }
}

/// Platform driver implementation
struct RustPlatformDriver;

impl PlatformDriver for RustPlatformDriver {
    type Device = RustDevice;

    const NAME: &'static CStr = DRIVER_NAME;
    const DEVICE_TYPE: DeviceType = DeviceType::Platform;

    fn probe(platform_dev: Arc<PlatformDevice>) -> Result<Self::Device> {
        klog!(Info, "Platform probe: {:?}", platform_dev);

        let mut device = RustDevice::new();
        device.init_platform(platform_dev)?;

        Ok(device)
    }

    fn remove(device: &mut Self::Device) {
        klog!(Info, "Platform remove");
        *device.state.lock() = DeviceState::Uninitialized;

        for buffer in &device.dma_buffers {
            buffer.free();
        }

        for region in &mut device.mem_regions {
            region.unmap();
        }
    }

    fn suspend(device: &mut Self::Device, _state: kernel::pm::PmState) -> Result<()> {
        *device.state.lock() = DeviceState::Suspended;
        Ok(())
    }

    fn resume(device: &mut Self::Device) -> Result<()> {
        *device.state.lock() = DeviceState::Ready;
        Ok(())
    }
}

/// Module initialization
struct RustDriverModule;

impl ModuleInit for RustDriverModule {
    fn init() -> Result<()> {
        klog!(Info, "Loading Rust driver module v{}", DRIVER_VERSION.to_str().unwrap());

        // Register PCI driver
        #[cfg(feature = "pci")]
        {
            kernel::pci::register_driver(RustPciDriver)?;
            klog!(Info, "PCI driver registered");
        }

        // Register platform driver
        #[cfg(feature = "platform")]
        {
            kernel::device::platform::register_driver(RustPlatformDriver)?;
            klog!(Info, "Platform driver registered");
        }

        klog!(Info, "Rust driver module loaded successfully");
        Ok(())
    }
}

impl ModuleExit for RustDriverModule {
    fn exit() {
        klog!(Info, "Unloading Rust driver module");

        #[cfg(feature = "pci")]
        {
            kernel::pci::unregister_driver::<RustPciDriver>();
        }

        #[cfg(feature = "platform")]
        {
            kernel::device::platform::unregister_driver::<RustPlatformDriver>();
        }

        klog!(Info, "Rust driver module unloaded");
    }
}

module! {
    type: RustDriverModule,
    name: DRIVER_NAME,
    author: "Rust-for-Linux Team",
    description: "Rust kernel driver template",
    license: "GPL",
}