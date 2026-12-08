#!/usr/bin/env rust-script
//! {{name}} - {{description}}
//!
//! A rustOS library crate.

#![forbid(unsafe_code)]
#![warn(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::cargo,
    missing_docs,
    missing_debug_implementations,
    rust_2018_idioms
)]

/// Main module for {{name}}.
pub mod {{name}} {
    /// Example public function.
    ///
    /// # Examples
    ///
    /// ```
    /// let result = {{name}}::hello();
    /// assert_eq!(result, "Hello, world!");
    /// ```
    pub fn hello() -> &'static str {
        "Hello, world!"
    }
}

/// Re-export public API.
pub use {{name}}::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hello() {
        assert_eq!(hello(), "Hello, world!");
    }
}