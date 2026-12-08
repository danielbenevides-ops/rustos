//! Character Device Kernel Module Example
//!
//! Demonstrates a Rust character device driver for Linux,
//! including file operations, ioctl, and device registration.

use kernel::prelude::*;
use kernel::module;
use kernel::fs::file::FileOperations;
use kernel::fs::file::File;
use kernel::cdev::{Cdev, Registration};
use kernel::device::Device;
use kernel::str::CString;
use kernel::sync::Mutex;
use kernel::uapi::linux::ioctl;

module! {
    type: CharDevModule,
    name: "rust_chardev",
    author: "RustOS Team",
    description: "Rust Character Device Kernel Module",
    license: "GPL",
}

struct CharDevData {
    buffer: Mutex<Vec<u8>>,
}

impl CharDevData {
    fn new() -> Self {
        CharDevData {
            buffer: Mutex::new(Vec::new()),
        }
    }
}

struct CharDevFile {
    data: Arc<CharDevData>,
}

impl FileOperations for CharDevFile {
    fn open(&self, _file: &File) -> Result<()> {
        pr_info!("rust_chardev: opened\n");
        Ok(())
    }

    fn read(&self, _file: &File, buf: &mut [u8], _offset: u64) -> Result<usize> {
        let data = self.data.buffer.lock();
        let len = core::cmp::min(buf.len(), data.len());
        buf[..len].copy_from_slice(&data[..len]);
        pr_info!("rust_chardev: read {} bytes\n", len);
        Ok(len)
    }

    fn write(&self, _file: &File, buf: &[u8], _offset: u64) -> Result<usize> {
        let mut data = self.data.buffer.lock();
        data.extend_from_slice(buf);
        pr_info!("rust_chardev: wrote {} bytes\n", buf.len());
        Ok(buf.len())
    }

    fn ioctl(&self, _file: &File, cmd: u32, arg: u64) -> Result<i32> {
        match cmd {
            0x8001 => { // Custom IOCTL: get buffer size
                let data = self.data.buffer.lock();
                // In real code, would copy to userspace via put_user
                pr_info!("rust_chardev: ioctl GET_SIZE, buffer size: {}\n", data.len());
                Ok(data.len() as i32)
            }
            0x8002 => { // Custom IOCTL: clear buffer
                let mut data = self.data.buffer.lock();
                data.clear();
                pr_info!("rust_chardev: ioctl CLEAR\n");
                Ok(0)
            }
            _ => {
                pr_info!("rust_chardev: unknown ioctl 0x{:x}\n", cmd);
                Err(kernel::error::Error::EINVAL)
            }
        }
    }

    fn release(&self, _file: &File) -> Result<()> {
        pr_info!("rust_chardev: released\n");
        Ok(())
    }
}

struct CharDevModule {
    _cdev: Registration,
    _device: Device,
}

impl kernel::Module for CharDevModule {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Rust character device module initializing...\n");

        // Create character device data
        let chardev_data = Arc::new(CharDevData::new());

        // Create file operations
        let fops = CharDevFile {
            data: Arc::clone(&chardev_data),
        };

        // Register character device
        let cdev = Cdev::new(fops);
        let registration = cdev.register(CString::new("rust_chardev").unwrap(), 1)?;

        // Create device (optional, for /dev/rust_chardev)
        let device = Device::new(&registration, CString::new("rust_chardev").unwrap())?;

        pr_info!("rust_chardev: registered major={}\n", registration.major());

        Ok(CharDevModule {
            _cdev: registration,
            _device: device,
        })
    }
}

impl Drop for CharDevModule {
    fn drop(&mut self) {
        pr_info!("Rust character device module cleaning up...\n");
    }
}