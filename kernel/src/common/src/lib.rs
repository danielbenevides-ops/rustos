//! Common utilities and types for Rust kernel modules
//!
//! This crate provides shared functionality for all Rust kernel modules
//! including logging, error handling, synchronization primitives, and
//! kernel-specific utilities.

#![no_std]
#![feature(alloc_error_handler)]
#![feature(lang_items)]
#![feature(panic_info_message)]
#![feature(asm_const)]
#![feature(naked_functions)]
#![feature(linkage)]
#![feature(type_ascription)]
#![feature(never_type)]
#![feature(inline_const)]
#![feature(const_trait_impl)]
#![feature(const_mut_refs)]
#![feature(ptr_metadata)]
#![feature(slice_ptr_get)]
#![feature(ptr_as_uninit)]
#![feature(uninit_slice)]

extern crate alloc;

use kernel::prelude::*;
use kernel::sync::{Arc, Mutex, SpinLock};
use kernel::alloc::{string::String, vec::Vec, boxed::Box};
use kernel::error::{Error, Result};
use kernel::types::{Opaque, AlwaysRefCounted};
use kernel::str::CStr;
use kernel::c_str;

// Re-export commonly used kernel types
pub use kernel::{
    prelude::*,
    sync,
    alloc,
    error,
    types,
    str,
    c_str,
    file,
    io_buffer,
    delay,
    timer,
    workqueue,
    kthread,
    completion,
    atomic,
    refcount,
    rcupdate,
    list,
    rbtree,
    hashtable,
    idr,
    xarray,
    percpu,
    cpumask,
    smp,
    preempt,
    sched,
    cred,
    capability,
    security,
    lsm,
    kobject,
    sysfs,
    kref,
    property,
    of,
    acpi,
    firmware,
    regulator,
    clk,
    reset,
    pinctrl,
    gpio,
    irq,
    irqdomain,
    msi,
    dmaengine,
    dma_buf,
    dma_heap,
    videodev2,
    media_bus_format,
    i2c,
    spi,
    mtd,
    nvmem,
    hwmon,
    thermal,
    pwm,
    leds,
    input,
    hid,
    usb,
    mmc,
    scsi,
    blkdev,
    blk_mq,
    elevator,
    genhd,
    hdreg,
    ata,
    libata,
    nvme,
    netdevice,
    etherdevice,
    skbuff,
    ip,
    tcp,
    udp,
    icmp,
    inet,
    inetdevice,
    route,
    netfilter,
    netfilter_ipv4,
    netfilter_ipv6,
    virtio,
    virtio_config,
    virtio_ring,
    virtio_blk,
    virtio_net,
    virtio_console,
    virtio_input,
    virtio_gpu,
    virtio_scsi,
    virtio_balloon,
    virtio_rng,
    virtio_crypto,
    virtio_fs,
    virtio_vsock,
    virtio_pmem,
    virtio_rpmsg,
    virtio_ccw,
    virtio_scmi,
    virtio_sound,
    virtio_vdpa,
    virtio_pci,
    virtio_mmio,
    hyperv,
    xen,
    kvm,
    kvm_host,
    kvm_para,
    kvm_types,
};

/// Kernel log levels
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum LogLevel {
    Emergency = 0,
    Alert = 1,
    Critical = 2,
    Error = 3,
    Warning = 4,
    Notice = 5,
    Info = 6,
    Debug = 7,
}

impl LogLevel {
    /// Convert to kernel printk level
    pub const fn to_pr_level(self) -> &'static str {
        match self {
            LogLevel::Emergency => "<0>",
            LogLevel::Alert => "<1>",
            LogLevel::Critical => "<2>",
            LogLevel::Error => "<3>",
            LogLevel::Warning => "<4>",
            LogLevel::Notice => "<5>",
            LogLevel::Info => "<6>",
            LogLevel::Debug => "<7>",
        }
    }
}

/// Macro for kernel logging with module prefix
#[macro_export]
macro_rules! klog {
    ($level:expr, $($arg:tt)*) => {
        kernel::pr::{$level}!(concat!("[rust] ", $($arg)*));
    };
    ($($arg:tt)*) => {
        kernel::pr_info!(concat!("[rust] ", $($arg)*));
    };
}

/// Module initialization macro
#[macro_export]
macro_rules! rust_module_init {
    ($init:expr) => {
        kernel::module_init!($init);
    };
}

/// Module exit macro
#[macro_export]
macro_rules! rust_module_exit {
    ($exit:expr) => {
        kernel::module_exit!($exit);
    };
}

/// Module license macro
#[macro_export]
macro_rules! rust_module_license {
    ($license:expr) => {
        kernel::module_license!($license);
    };
}

/// Module author macro
#[macro_export]
macro_rules! rust_module_author {
    ($author:expr) => {
        kernel::module_author!($author);
    };
}

/// Module description macro
#[macro_export]
macro_rules! rust_module_description {
    ($desc:expr) => {
        kernel::module_description!($desc);
    };
}

/// Module version macro
#[macro_export]
macro_rules! rust_module_version {
    ($version:expr) => {
        kernel::module_version!($version);
    };
}

/// Module alias macro
#[macro_export]
macro_rules! rust_module_alias {
    ($alias:expr) => {
        kernel::module_alias!($alias);
    };
}

/// Result type alias for kernel operations
pub type KernelResult<T> = Result<T>;

/// Error type alias
pub type KernelError = Error;

/// Convert standard Result to KernelResult
pub trait IntoKernelResult<T> {
    fn into_kernel_result(self) -> KernelResult<T>;
}

impl<T, E: Into<Error>> IntoKernelResult<T> for core::result::Result<T, E> {
    fn into_kernel_result(self) -> KernelResult<T> {
        self.map_err(Into::into)
    }
}

/// Safe wrapper for kernel pointers
pub struct KernelPtr<T> {
    ptr: *mut T,
    _phantom: core::marker::PhantomData<T>,
}

impl<T> KernelPtr<T> {
    /// Create a new kernel pointer (unsafe)
    pub unsafe fn new(ptr: *mut T) -> Self {
        Self {
            ptr,
            _phantom: core::marker::PhantomData,
        }
    }

    /// Get the raw pointer
    pub fn as_ptr(&self) -> *mut T {
        self.ptr
    }

    /// Check if pointer is null
    pub fn is_null(&self) -> bool {
        self.ptr.is_null()
    }
}

impl<T> core::ops::Deref for KernelPtr<T> {
    type Target = T;

    fn deref(&self) -> &T {
        unsafe { &*self.ptr }
    }
}

impl<T> core::ops::DerefMut for KernelPtr<T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.ptr }
    }
}

/// RAII wrapper for kernel resources
pub struct KernelResource<T, F: FnOnce(*mut T)> {
    ptr: *mut T,
    cleanup: Option<F>,
}

impl<T, F: FnOnce(*mut T)> KernelResource<T, F> {
    pub fn new(ptr: *mut T, cleanup: F) -> Self {
        Self {
            ptr,
            cleanup: Some(cleanup),
        }
    }

    pub fn as_ptr(&self) -> *mut T {
        self.ptr
    }
}

impl<T, F: FnOnce(*mut T)> Drop for KernelResource<T, F> {
    fn drop(&mut self) {
        if let Some(cleanup) = self.cleanup.take() {
            cleanup(self.ptr);
        }
    }
}

/// Bitfield manipulation utilities
pub mod bitfield {
    use core::ops::{BitAnd, BitOr, BitXor, Not};

    pub trait Bitfield: Copy + BitAnd<Output = Self> + BitOr<Output = Self> + BitXor<Output = Self> + Not<Output = Self> + PartialEq {
        const ZERO: Self;
        fn is_set(self, bit: Self) -> bool;
        fn set_bit(self, bit: Self) -> Self;
        fn clear_bit(self, bit: Self) -> Self;
        fn toggle_bit(self, bit: Self) -> Self;
    }

    macro_rules! impl_bitfield {
        ($($t:ty),*) => {
            $(
                impl Bitfield for $t {
                    const ZERO: Self = 0;
                    fn is_set(self, bit: Self) -> bool { (self & bit) != 0 }
                    fn set_bit(self, bit: Self) -> Self { self | bit }
                    fn clear_bit(self, bit: Self) -> Self { self & !bit }
                    fn toggle_bit(self, bit: Self) -> Self { self ^ bit }
                }
            )*
        };
    }

    impl_bitfield!(u8, u16, u32, u64, usize);
}

/// Memory allocation helpers
pub mod alloc {
    use super::*;
    use kernel::alloc::{alloc::*, vec::Vec, boxed::Box};

    /// Allocate a zeroed kernel object
    pub fn kzalloc<T: Default>() -> KernelResult<Box<T>> {
        Box::try_new(T::default()).map_err(|_| Error::ENOMEM)
    }

    /// Allocate a kernel object with custom initializer
    pub fn kalloc<T, F: FnOnce() -> T>(init: F) -> KernelResult<Box<T>> {
        Box::try_new(init()).map_err(|_| Error::ENOMEM)
    }

    /// Allocate a vector with capacity
    pub fn kvec_with_capacity<T>(capacity: usize) -> KernelResult<Vec<T>> {
        Vec::with_capacity(capacity).map_err(|_| Error::ENOMEM)
    }
}

/// Synchronization helpers
pub mod sync {
    use super::*;
    use kernel::sync::{Arc, Mutex, SpinLock, CondVar, Semaphore};

    /// Create a new mutex-protected value
    pub fn new_mutex<T>(value: T) -> Mutex<T> {
        Mutex::new(value)
    }

    /// Create a new spinlock-protected value
    pub fn new_spinlock<T>(value: T) -> SpinLock<T> {
        SpinLock::new(value)
    }

    /// Create a new Arc reference
    pub fn new_arc<T>(value: T) -> Arc<T> {
        Arc::new(value)
    }
}

/// Device model helpers
pub mod device {
    use super::*;
    use kernel::device::{Device, DeviceType, Driver, PlatformDriver, PlatformDevice};

    /// Register a platform driver
    pub fn register_platform_driver<D: PlatformDriver>(driver: D) -> KernelResult<()> {
        kernel::device::platform::register_driver(driver)
    }

    /// Unregister a platform driver
    pub fn unregister_platform_driver<D: PlatformDriver>(driver: D) {
        kernel::device::platform::unregister_driver(driver)
    }
}

/// Module parameter helpers
pub mod param {
    use super::*;
    use kernel::module_param::{ModuleParam, ParamType, ParamPerm};

    /// Define a module parameter
    #[macro_export]
    macro_rules! module_param {
        ($name:ident, $type:ty, $perm:expr, $desc:expr) => {
            kernel::module_param!($name, $type, $perm, $desc);
        };
    }

    /// Define a module parameter array
    #[macro_export]
    macro_rules! module_param_array {
        ($name:ident, $type:ty, $num:expr, $perm:expr, $desc:expr) => {
            kernel::module_param_array!($name, $type, $num, $perm, $desc);
        };
    }
}

/// Export common types and macros
pub use kernel::{
    module_init, module_exit, module_license, module_author,
    module_description, module_version, module_alias,
    module_param, module_param_array,
};