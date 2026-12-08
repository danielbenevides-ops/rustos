//! Rust Character Device Template
//!
//! This is a template for writing Rust character device drivers for the Linux kernel.
//! It demonstrates a simple character device with read/write/ioctl/poll support.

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
use kernel::chrdev::{Registration, registration, CharDevice};
use kernel::file::{File, FileOperations, IoctlCommand, IoctlCmd};
use kernel::io_buffer::{IoBufferReader, IoBufferWriter, ReadIter, WriteIter};
use kernel::poll::{Poll, PollWaitQueue, PollFlags};
use kernel::sync::{Arc, Mutex, CondVar};
use kernel::str::CStr;
use kernel::error::{Result, Error, EINVAL, ENOTTY, EFAULT, EAGAIN};
use kernel::types::ARef;
use kernel::uapi::linux::ioctl::{IOC_READ, IOC_WRITE, IOC_NR, IOC_TYPE, IOC_SIZE};
use alloc::vec::Vec;
use alloc::boxed::Box;
use core::pin::Pin;

module! {
    type: RustCharDriver,
    name: b"rust_char_template",
    author: b"Rust for Linux Developers",
    description: b"Example Rust character device template",
    license: b"GPL v2",
}

/// IOCTL commands for the character device
mod ioctl {
    use kernel::uapi::linux::ioctl::{_IO, _IOR, _IOW, _IOWR};

    pub const RUST_CHAR_MAGIC: u8 = b'R';

    /// Get buffer size
    pub const RUST_CHAR_GET_SIZE: u32 = _IOR(RUST_CHAR_MAGIC, 1, u32);

    /// Set buffer size
    pub const RUST_CHAR_SET_SIZE: u32 = _IOW(RUST_CHAR_MAGIC, 2, u32);

    /// Clear buffer
    pub const RUST_CHAR_CLEAR: u32 = _IO(RUST_CHAR_MAGIC, 3);

    /// Get device info
    pub const RUST_CHAR_GET_INFO: u32 = _IOR(RUST_CHAR_MAGIC, 4, RustCharInfo);

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct RustCharInfo {
        pub version: u32,
        pub buffer_size: u32,
        pub data_len: u32,
        pub flags: u32,
    }
}

/// Private data for the character device
struct RustCharDevice {
    buffer: Mutex<Vec<u8>>,
    max_size: Mutex<usize>,
    wait_queue: CondVar,
    open_count: Mutex<usize>,
    info: Mutex<ioctl::RustCharInfo>,
}

impl RustCharDevice {
    fn new(max_size: usize) -> Self {
        let mut info = ioctl::RustCharInfo::default();
        info.version = 1;
        info.buffer_size = max_size as u32;

        Self {
            buffer: Mutex::new(Vec::with_capacity(max_size)),
            max_size: Mutex::new(max_size),
            wait_queue: CondVar::new(),
            open_count: Mutex::new(0),
            info: Mutex::new(info),
        }
    }

    fn update_info(&self, data_len: usize) {
        let mut info = self.info.lock();
        info.data_len = data_len as u32;
    }
}

/// File operations for the character device
struct RustCharFileOps;

impl FileOperations for RustCharFileOps {
    type Data = Arc<RustCharDevice>;

    fn open(file: &mut File, data: &mut Self::Data) -> Result {
        let mut count = data.open_count.lock();
        *count += 1;
        pr_info!("Rust char: device opened (count: {})\n", *count);
        Ok(())
    }

    fn release(file: &mut File, data: &mut Self::Data) -> Result {
        let mut count = data.open_count.lock();
        *count -= 1;
        pr_info!("Rust char: device closed (count: {})\n", *count);
        data.wait_queue.notify_all();
        Ok(())
    }

    fn read(
        file: &File,
        data: &mut Self::Data,
        buf: &mut IoBufferReader,
        offset: u64,
    ) -> Result<usize> {
        let mut buffer = data.buffer.lock();

        if buffer.is_empty() {
            if file.flags().contains(kernel::file::FileFlags::NONBLOCK) {
                return Err(EAGAIN);
            }
            // Wait for data
            data.wait_queue.wait(&mut buffer);
        }

        let len = core::cmp::min(buf.remaining(), buffer.len());
        let data_to_read = buffer.drain(..len).collect::<Vec<_>>();
        buf.write(&data_to_read)?;

        data.update_info(buffer.len());
        Ok(len)
    }

    fn write(
        file: &File,
        data: &mut Self::Data,
        buf: &mut IoBufferWriter,
        offset: u64,
    ) -> Result<usize> {
        let mut buffer = data.buffer.lock();
        let max_size = *data.max_size.lock();

        let available = max_size.saturating_sub(buffer.len());
        if available == 0 {
            if file.flags().contains(kernel::file::FileFlags::NONBLOCK) {
                return Err(EAGAIN);
            }
            // Wait for space
            data.wait_queue.wait(&mut buffer);
        }

        let len = core::cmp::min(buf.remaining(), available);
        let mut write_buf = vec![0u8; len];
        buf.read(&mut write_buf)?;
        buffer.extend_from_slice(&write_buf);

        data.update_info(buffer.len());
        data.wait_queue.notify_all();
        Ok(len)
    }

    fn ioctl(
        file: &File,
        data: &mut Self::Data,
        cmd: IoctlCommand,
        arg: usize,
    ) -> Result<i32> {
        let cmd_nr = IoctlCmd::nr(cmd) as u8;
        let cmd_type = IoctlCmd::type_(cmd) as u8;

        if cmd_type != ioctl::RUST_CHAR_MAGIC {
            return Err(ENOTTY);
        }

        match cmd_nr {
            1 => {
                // GET_SIZE
                let size = *data.max_size.lock() as u32;
                unsafe {
                    let ptr = arg as *mut u32;
                    ptr.write_volatile(size);
                }
                Ok(0)
            }
            2 => {
                // SET_SIZE
                let new_size = unsafe { (arg as *const u32).read_volatile() } as usize;
                if new_size > 1024 * 1024 {
                    return Err(EINVAL);
                }
                *data.max_size.lock() = new_size;
                data.info.lock().buffer_size = new_size as u32;
                Ok(0)
            }
            3 => {
                // CLEAR
                data.buffer.lock().clear();
                data.update_info(0);
                data.wait_queue.notify_all();
                Ok(0)
            }
            4 => {
                // GET_INFO
                let info = *data.info.lock();
                unsafe {
                    let ptr = arg as *mut ioctl::RustCharInfo;
                    ptr.write_volatile(info);
                }
                Ok(0)
            }
            _ => Err(ENOTTY),
        }
    }

    fn poll(file: &File, data: &mut Self::Data, wait: &mut PollWaitQueue) -> Result<PollFlags> {
        let buffer = data.buffer.lock();
        let mut flags = PollFlags::empty();

        if !buffer.is_empty() {
            flags |= PollFlags::IN | PollFlags::RDNORM;
        }

        let max_size = *data.max_size.lock();
        if buffer.len() < max_size {
            flags |= PollFlags::OUT | PollFlags::WRNORM;
        }

        // Add wait queue
        wait.add(&data.wait_queue);

        Ok(flags)
    }

    fn llseek(file: &File, data: &mut Self::Data, offset: u64, whence: u32) -> Result<u64> {
        // Character devices typically don't support seeking
        Err(EINVAL)
    }
}

/// Main driver module
struct RustCharDriver {
    _chrdev: Registration<RustCharDevice>,
    _device: Arc<RustCharDevice>,
}

impl Module for RustCharDriver {
    fn init(name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Rust character device template: initializing\n");

        let device = Arc::new(RustCharDevice::new(4096));
        let chrdev = registration::<RustCharDevice, _, _>(name, 0, device.clone())?;

        Ok(Self {
            _chrdev: chrdev,
            _device: device,
        })
    }
}

impl Drop for RustCharDriver {
    fn drop(&mut self) {
        pr_info!("Rust character device template: exiting\n");
    }
}

#[cfg(test)]
mod tests {
    use kernel::test::TestCase;

    #[kernel_test]
    fn test_char_basic() {
        assert!(true);
    }
}