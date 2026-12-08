//! Core functionality for initramfs generation

pub mod arch;
pub mod cpio;
pub mod compress;
pub mod config;
pub mod error;
pub mod init;
pub mod install;
pub mod kernel;
pub mod module;
pub mod utils;

use std::path::PathBuf;

pub use error::{Error, Result};
pub use config::{Config, CompressionAlgorithm, HostOnlyMode};
pub use kernel::{KernelInfo, KernelVersion};
pub use module::{Module, ModuleDatabase, ModuleDependency};
pub use install::{InstallPlan, InstallItem, InstallSource, Installer};
pub use cpio::{CpioArchive, CpioEntry};
pub use compress::{Compressor, Decompressor};
pub use init::{InitScript, generate_init};