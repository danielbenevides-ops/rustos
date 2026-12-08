//! Build script for RustOS kernel modules
//!
//! This script configures the build for rust-for-linux kernel modules.

use std::env;
use std::path::PathBuf;

fn main() {
    // Tell cargo to re-run if the kernel source changes
    println!("cargo:rerun-if-changed=../linux/rust/kernel");
    println!("cargo:rerun-if-changed=../linux/include");
    println!("cargo:rerun-if-changed=../linux/arch/x86/include");

    // Get kernel source directory from environment or use default
    let kernel_src = env::var("KERNEL_SRC")
        .unwrap_or_else(|_| "../linux".to_string());

    let kernel_src_path = PathBuf::from(&kernel_src);

    // Set up include paths for bindgen
    println!("cargo:rustc-link-search=native={}/lib", kernel_src);
    println!("cargo:rustc-link-search=native={}/arch/x86/lib", kernel_src);

    // Kernel version
    let kernel_version = env::var("KERNEL_VERSION")
        .unwrap_or_else(|_| "6.12.11".to_string());
    println!("cargo:rustc-env=KERNEL_VERSION={}", kernel_version);

    // Target architecture
    println!("cargo:rustc-cfg=target_arch=\"x86_64\"");
    println!("cargo:rustc-cfg=target_os=\"linux\"");

    // Enable kernel features
    println!("cargo:rustc-cfg=kernel");
    println!("cargo:rustc-cfg=feature=\"alloc\"");
    println!("cargo:rustc-cfg=feature=\"macros\"");

    // Output directory for modules
    let out_dir = env::var("OUT_DIR").unwrap();
    println!("cargo:rustc-env=MODULE_OUT_DIR={}", out_dir);
}