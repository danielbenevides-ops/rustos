//! Advanced Rust Kernel Module Example
//!
//! Demonstrates various kernel APIs available in Rust for Linux.

use kernel::prelude::*;
use kernel::module;
use kernel::sync::Arc;
use kernel::init::PinInit;
use kernel::str::CString;
use kernel::file::File;
use kernel::mm::vmalloc::vmalloc;
use kernel::mm::vmalloc::vfree;
use kernel::delay;
use kernel::timer::Timer;
use kernel::workqueue::{WorkQueue, WorkQueueType};
use kernel::kthread;
use kernel::net::socket::{Socket, Domain, Type, Protocol};

module! {
    type: AdvancedModule,
    name: "advanced_rust",
    author: "RustOS Team",
    description: "Advanced Rust Kernel Module demonstrating kernel APIs",
    license: "GPL",
}

struct ModuleData {
    counter: kernel::sync::Mutex<u32>,
    work_queue: Option<Arc<WorkQueue>>,
    timer: Option<Timer>,
    thread: Option<kthread::Thread>,
}

impl kernel::Module for AdvancedModule {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Advanced Rust module initializing...\n");

        // Create a work queue
        let wq = WorkQueue::new(CString::new("rust_wq").unwrap(), WorkQueueType::Unbound)?;

        // Create a timer
        let timer = Timer::new();
        timer.setup(|| {
            pr_info!("Timer fired!\n");
        });
        timer.modify(delay::Duration::from_millis(1000), delay::Duration::from_millis(5000));

        // Create a kernel thread
        let thread = kthread::spawn(CString::new("rust_kthread").unwrap(), || {
            pr_info!("Kernel thread running!\n");
            delay::msleep(1000);
            pr_info!("Kernel thread exiting!\n");
            Ok(())
        })?;

        Ok(AdvancedModule {
            _data: ModuleData {
                counter: kernel::sync::Mutex::new(0),
                work_queue: Some(Arc::new(wq)),
                timer: Some(timer),
                thread: Some(thread),
            },
        })
    }
}

struct AdvancedModule {
    _data: ModuleData,
}

impl Drop for AdvancedModule {
    fn drop(&mut self) {
        pr_info!("Advanced Rust module cleaning up...\n");
        // Timer and thread will be cleaned up automatically
    }
}

// Example of a module parameter
#[kernel::module_param]
static DEBUG_LEVEL: u8 = 0;

// Example of a sysfs attribute
#[kernel::module_param_sysfs]
static MODULE_VERSION: &str = "1.0.0";