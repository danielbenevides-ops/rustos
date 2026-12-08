//! Rust Kernel Driver Template
//!
//! This is a template for writing Rust kernel drivers for the Linux kernel.
//! It demonstrates the basic structure and patterns used in Rust-for-Linux.

#![no_std]
#![feature(allocator_api)]
#![feature(generic_const_exprs)]
#![feature(type_ascription)]
#![feature(never_type)]
#![feature(try_blocks)]
#![feature(asm_const)]
#![feature(asm_experimental_arch)]
#![feature(const_trait_impl)]
#![feature(const_mut_refs)]
#![feature(const_option)]
#![feature(const_ptr_write)]
#![feature(core_intrinsics)]
#![feature(lang_items)]
#![feature(linkage)]
#![feature(naked_functions)]
#![feature(panic_info_message)]
#![feature(ptr_metadata)]
#![feature(specialization)]
#![feature(strict_provenance)]
#![feature(unsized_locals)]
#![feature(untagged_unions)]

extern crate alloc;

use kernel::prelude::*;
use kernel::module::{Module, ModuleName, ThisModule};
use kernel::init::PinInit;
use kernel::sync::{Arc, Mutex};
use kernel::device::Device;
use kernel::file::File;
use kernel::io_buffer::{IoBufferReader, IoBufferWriter, ReadIter, WriteIter};
use kernel::chrdev::{Registration, registration};
use kernel::str::CStr;
use kernel::error::Result;
use kernel::types::ARef;

module! {
    type: RustDriver,
    name: b"rust_driver_template",
    author: b"Rust for Linux Developers",
    description: b"Example Rust kernel driver template",
    license: b"GPL v2",
}

struct RustDriver {
    _dev: Pin<Box<Device>>,
    _chrdev: Registration<Device>,
    data: Arc<Mutex<Vec<u8>>>,
}

impl Module for RustDriver {
    fn init(name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Rust driver template: initializing\n");

        let data = Arc::new(Mutex::new(Vec::new()));

        let dev = Device::new(name)?;
        let chrdev = registration::<Device, _, _>(name, 0, data.clone())?;

        Ok(Self {
            _dev: dev,
            _chrdev: chrdev,
            data,
        })
    }
}

impl File for RustDriver {
    type Data = Arc<Mutex<Vec<u8>>>;

    fn open(_file: &mut File, _data: &mut Self::Data) -> Result {
        pr_info!("Rust driver: device opened\n");
        Ok(())
    }

    fn read(
        _file: &File,
        data: &mut Self::Data,
        buf: &mut IoBufferReader,
        _offset: u64,
    ) -> Result<usize> {
        let data_guard = data.lock();
        let len = core::cmp::min(buf.remaining(), data_guard.len());
        buf.write(&data_guard[..len])?;
        Ok(len)
    }

    fn write(
        _file: &File,
        data: &mut Self::Data,
        buf: &mut IoBufferWriter,
        _offset: u64,
    ) -> Result<usize> {
        let mut data_guard = data.lock();
        let len = buf.remaining();
        data_guard.extend_from_slice(buf.as_slice());
        Ok(len)
    }

    fn release(_file: &mut File, _data: &mut Self::Data) -> Result {
        pr_info!("Rust driver: device closed\n");
        Ok(())
    }
}

impl Drop for RustDriver {
    fn drop(&mut self) {
        pr_info!("Rust driver template: exiting\n");
    }
}

#[cfg(test)]
mod tests {
    use kernel::test::TestCase;

    #[kernel_test]
    fn test_driver_basic() {
        assert!(true);
    }
}