//! rustos-mkiso - RUSTOS ISO image builder
//!
//! Builds bootable ISO images for RUSTOS with:
//! - Rust kernel
//! - runit init system
//! - Base packages (xbps, coreutils, busybox, etc.)
//! - Desktop environment (niri, waybar, foot, etc.)
//! - yamiwall animated wallpaper

use log::error;
use std::process;

fn main() {
    if let Err(e) = rustos_mkiso::run() {
        error!("{}", e);
        process::exit(1);
    }
}
