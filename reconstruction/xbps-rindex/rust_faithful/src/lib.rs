//! xbps-rindex library crate
//!
//! Faithful Rust reconstruction of the XBPS repository index management tool.

pub mod cli;
pub mod commands;
pub mod crypto;
pub mod error;
pub mod repo;
pub mod util;
pub mod xbps;

// Re-export main types
pub use error::{Result, XbpsRindexError};
pub use cli::{Cli, Mode, Compression};

// cstr macro is exported at crate root via #[macro_export] in util.rs

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_cli_parsing() {
        let cli = Cli::try_parse_from(["xbps-rindex", "--version"]).unwrap();
        assert!(cli.version);
    }

    #[test]
    fn test_compression_default() {
        let compression = Compression::default();
        assert_eq!(compression, Compression::Zstd);
    }
}