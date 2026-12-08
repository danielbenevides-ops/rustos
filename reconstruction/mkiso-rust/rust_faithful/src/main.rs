//! mkiso - Void Linux ISO image builder
//!
//! Faithful Rust reconstruction of the mkiso.sh script from void-linux/void-mklive.
//! Preserves all behavior, interfaces, and error semantics.

use log::error;
use std::process;

fn main() {
    if let Err(e) = mkiso::run() {
        error!("{}", e);
        process::exit(1);
    }
}