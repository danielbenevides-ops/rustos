//! RustOS Hello World Kernel Module
//!
//! A minimal example of a Rust kernel module for Linux.

use kernel::prelude::*;
use kernel::module;

module! {
    type: HelloModule,
    name: "hello_rust",
    author: "RustOS Team",
    description: "Hello World Rust Kernel Module",
    license: "GPL",
}

struct HelloModule {
    _data: u32,
}

impl kernel::Module for HelloModule {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Hello from Rust kernel module!\n");
        Ok(HelloModule { _data: 42 })
    }
}

impl Drop for HelloModule {
    fn drop(&mut self) {
        pr_info!("Goodbye from Rust kernel module! Data was: {}\n", self._data);
    }
}