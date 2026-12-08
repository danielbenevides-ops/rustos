# API Reference Generation from Rust Doc Comments

## Overview

This guide explains how to generate API documentation for RUSTOS core libraries from Rust source code doc comments using `cargo doc` and related tools.

## Prerequisites

```bash
# Install Rust toolchain (if not already installed)
rustup update stable

# Install documentation tools
rustup component add rust-docs
cargo install cargo-doc2html  # Optional: for single-page HTML
cargo install cargo-doc-coverage  # Optional: check doc coverage
```

## Generating Documentation

### Basic Generation

```bash
# Generate docs for a single crate
cd /path/to/crate
cargo doc --no-deps --document-private-items

# Generate docs for entire workspace
cd /path/to/workspace
cargo doc --workspace --no-deps --document-private-items

# Output location: target/doc/
```

### With All Features

```bash
# Enable all features for complete API docs
cargo doc --all-features --no-deps --document-private-items

# For specific crate with features
cargo doc -p xbps-rs --features full --no-deps --document-private-items
```

### Open in Browser

```bash
# Open generated docs
cargo doc --open

# Or manually
xdg-open target/doc/index.html
```

## Doc Comment Standards

### Module-Level Documentation

```rust
//! # xbps-rs: XBPS Package Manager Library
//!
//! This crate provides a pure Rust implementation of the XBPS package manager
//! functionality, including repository management, package database operations,
//! transaction handling, and package installation/removal.
//!
//! ## Example
//!
//! ```rust
//! use xbps_rs::{XbpsHandle, InstallFlags};
//!
//! let mut handle = XbpsHandle::new()?;
//! handle.init()?;
//! handle.install("vim", InstallFlags::default())?;
//! # Ok::<(), xbps_rs::XbpsError>(())
//! ```
//!
//! ## Architecture
//!
//! The library is organized into modules:
//! - `handle` - Main XBPS context
//! - `repo` - Repository operations
//! - `pkgdb` - Package database
//! - `transaction` - Transaction management
//! - `archive` - Package archive handling
//! - `crypto` - Cryptographic operations
//! - `compression` - Compression utilities
```

### Struct/Enum Documentation

```rust
/// Main XBPS context handle for all package operations.
///
/// This is the primary entry point for interacting with the XBPS system.
/// It manages the connection to the package database, repository configuration,
/// and transaction state.
///
/// # Thread Safety
///
/// `XbpsHandle` is not `Send` or `Sync` due to the underlying C library.
/// Use one handle per thread, or wrap in a mutex for shared access.
///
/// # Example
///
/// ```rust
/// let mut handle = XbpsHandle::with_rootdir("/mnt/target")?;
/// handle.init()?;
/// // ... perform operations ...
/// handle.shutdown()?;
/// ```
pub struct XbpsHandle {
    inner: *mut xbps_handle,
    rootdir: PathBuf,
}
```

### Function Documentation

```rust
/// Install a package from the configured repositories.
///
/// This function resolves dependencies, downloads packages, verifies signatures,
/// and installs them into the target root directory.
///
/// # Arguments
///
/// * `pkgname` - Name of the package to install (e.g., "vim", "rust")
/// * `flags` - Installation flags controlling behavior
///
/// # Returns
///
/// Returns `Ok(())` on success, or an `XbpsError` on failure.
///
/// # Errors
///
/// * `XbpsError::NotFound` - Package not found in repositories
/// * `XbpsError::DepResolution` - Dependency resolution failed
/// * `XbpsError::Transaction` - Transaction commit failed
/// * `XbpsError::Signature` - Signature verification failed
/// * `XbpsError::Lock` - Database lock contention
///
/// # Example
///
/// ```rust
/// let mut handle = XbpsHandle::new()?;
/// handle.init()?;
/// handle.install("vim", InstallFlags::default())?;
/// ```
pub fn install(&mut self, pkgname: &str, flags: InstallFlags) -> Result<(), XbpsError>
```

### Error Type Documentation

```rust
/// Errors that can occur during XBPS operations.
#[derive(Debug, thiserror::Error)]
pub enum XbpsError {
    /// I/O error from filesystem operations.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Invalid argument provided to a function.
    #[error("Invalid argument: {0}")]
    InvalidArg(String),

    /// Package not found in repositories.
    #[error("Package not found: {0}")]
    NotFound(String),

    /// Dependency resolution failed.
    #[error("Dependency resolution failed: {0}")]
    DepResolution(String),
    // ... more variants
}
```

## Configuration

### rustdoc.toml (Project Root)

```toml
# rustdoc.toml - Configuration for cargo doc

[doc]
# Enable all features for documentation
all-features = true

# Document private items
document-private-items = true

# HTML output options
html-in-header = "docs/header.html"
html-before-content = "docs/before.html"
html-after-content = "docs/after.html"

# Playground for code examples
playground-url = "https://play.rust-lang.org/"

# Additional args passed to rustdoc
rustdoc-args = [
    "--generate-link-to-definition",
    "--enable-index-page",
    "--no-defaults",
    "--crate-version", "0.60.5",
]
```

### Cargo.toml Doc Configuration

```toml
[package]
name = "xbps-rs"
version = "0.60.5"
description = "Pure Rust XBPS library"
repository = "https://github.com/rustos/xbps-rs"
documentation = "https://docs.rustos.org/xbps-rs/"
readme = "README.md"
license = "BSD-2-Clause"
categories = ["system-tools", "package-management"]
keywords = ["xbps", "package-manager", "void-linux"]

[lib]
doc = true
doctest = true

[features]
default = ["crypto", "compression"]
full = ["crypto", "compression", "sqlite", "native-tls"]
crypto = ["ring", "rsa"]
compression = ["zstd", "lzma", "bzip2", "flate2"]
sqlite = ["rusqlite"]
native-tls = ["native-tls"]
```

## CI/CD Integration

### GitHub Actions Workflow

```yaml
# .github/workflows/docs.yml
name: Generate API Documentation

on:
  push:
    branches: [main]
    tags: ['v*']
  pull_request:
    branches: [main]

permissions:
  contents: read
  pages: write
  id-token: write

jobs:
  build-docs:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install Rust
        uses: dtolnay/rust-toolchain@stable
        with:
          components: rust-docs

      - name: Cache cargo
        uses: Swatinem/rust-cache@v2

      - name: Build docs
        run: |
          cargo doc --workspace --all-features --no-deps --document-private-items

      - name: Upload docs artifact
        uses: actions/upload-artifact@v4
        with:
          name: api-docs
          path: target/doc/
          retention-days: 30

  deploy-docs:
    needs: build-docs
    if: github.event_name == 'push' && github.ref == 'refs/heads/main'
    runs-on: ubuntu-latest
    environment:
      name: github-pages
      url: ${{ steps.deployment.outputs.page_url }}
    steps:
      - name: Download docs artifact
        uses: actions/download-artifact@v4
        with:
          name: api-docs
          path: target/doc/

      - name: Setup Pages
        uses: actions/configure-pages@v4

      - name: Upload to Pages
        uses: actions/upload-pages-artifact@v3
        with:
          path: target/doc/

      - name: Deploy to Pages
        id: deployment
        uses: actions/deploy-pages@v4
```

### Versioned Documentation

```bash
# Generate versioned docs for releases
#!/bin/bash
# scripts/generate-versioned-docs.sh

set -e

VERSION=$(cargo metadata --format-version=1 | jq -r '.packages[] | select(.name=="xbps-rs") | .version')
TAG="v${VERSION}"

# Build docs
cargo doc --workspace --all-features --no-deps --document-private-items

# Create versioned directory
mkdir -p "docs/${TAG}"
cp -r target/doc/* "docs/${TAG}/"

# Update latest symlink
rm -f docs/latest
ln -s "${TAG}" docs/latest

# Generate index.html with version selector
cat > docs/index.html << EOF
<!DOCTYPE html>
<html>
<head>
    <meta charset="utf-8">
    <title>RUSTOS API Documentation</title>
    <meta http-equiv="refresh" content="0; url=latest/">
</head>
<body>
    <p>Redirecting to <a href="latest/">latest documentation</a>...</p>
</body>
</html>
EOF
```

## Doc Coverage Checking

```bash
# Install cargo-doc-coverage
cargo install cargo-doc-coverage

# Check coverage
cargo doc-coverage -p xbps-rs

# Output example:
# xbps-rs 0.60.5
#  87.5% ( 140 / 160 ) items documented
#  72.3% (  89 / 123 ) items with examples
```

### Enforce Coverage in CI

```yaml
# .github/workflows/doc-coverage.yml
- name: Check doc coverage
  run: |
    cargo install cargo-doc-coverage
    cargo doc-coverage --workspace --min 80
```

## Hosting Options

### GitHub Pages (Free)

```bash
# Enable in repo settings: Pages -> Deploy from branch -> gh-pages
# Or use the deploy-pages action as shown above
```

### docs.rs (Automatic)

```toml
# In Cargo.toml - docs.rs builds automatically on publish
[package]
documentation = "https://docs.rs/xbps-rs"
```

### Self-Hosted (Netlify/Vercel/Cloudflare Pages)

```yaml
# netlify.toml
[build]
  command = "cargo doc --workspace --all-features --no-deps --document-private-items"
  publish = "target/doc/"

[build.environment]
  RUSTUP_TOOLCHAIN = "stable"
```

## Best Practices

### 1. Document Public API Only (Default)

```rust
// This is documented (public)
pub fn public_function() {}

// This is NOT documented by default (private)
fn private_function() {}

// Use document-private-items flag to include private items
```

### 2. Include Examples That Compile

```rust
/// Add two numbers.
///
/// # Example
///
/// ```
/// let result = my_crate::add(2, 3);
/// assert_eq!(result, 5);
/// ```
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}
```

### 3. Use `#[doc = include_str!]` for Long Docs

```rust
// In lib.rs
#[doc = include_str!("../docs/architecture.md")]
pub mod architecture;
```

### 4. Link Between Items

```rust
/// See also [`XbpsHandle::install`] for installing packages.
/// See [`InstallFlags`] for available options.
pub fn update(&mut self) -> Result<(), XbpsError> { ... }
```

### 5. Document Safety Requirements

```rust
/// # Safety
///
/// The caller must ensure that `ptr` is a valid pointer to an
/// initialized `xbps_handle` and that the handle is not used
/// after this function returns.
pub unsafe fn from_raw(ptr: *mut xbps_handle) -> Self { ... }
```

## Troubleshooting

### Doc Build Fails

```bash
# Clean and rebuild
cargo clean
cargo doc --workspace --all-features

# Check for missing dependencies
cargo doc --workspace 2>&1 | grep -i "error\|warning"
```

### Examples Don't Compile

```bash
# Run doctests to verify
cargo test --doc --workspace

# Or for specific crate
cargo test --doc -p xbps-rs
```

### Large Output Size

```bash
# Minify HTML (optional)
cargo install minify-html
minify-html target/doc --output target/doc-minified

# Enable compression on server (gzip/brotli)
```

## Integration with Handbook

The generated API docs can be linked from the handbook:

```markdown
# In handbook/API_REFERENCE.md

See the [generated API documentation](https://docs.rustos.org/xbps-rs/) for complete reference.

Or run locally:
```bash
cargo doc --open -p xbps-rs
```
```

## Maintenance

- Update doc comments when changing public API
- Run `cargo doc-coverage` before releases
- Verify examples compile with `cargo test --doc`
- Deploy docs on every release tag

---

*Last Updated: 2026-12-08*
*Version: 1.0*