# xbps-digest - Analysis Notes

## Build Status
- ✅ `cargo build --release` - SUCCESS
- ✅ `cargo test` - SUCCESS (0 tests, no test suite exists)
- ✅ Binary smoke test - WORKS

## Binary Verification
```bash
> xbps-digest.exe --version
0.1.0

> xbps-digest.exe Cargo.toml
68ea3eaf297dcf2f90b4b360cf40432e99045ec62b4b172530d86d11d43f5655

> echo "test" | xbps-digest.exe
837ccb607e312b170fac7383d7ccfd61fa5072793f19a25e75fbacb56539b86b
```

## Architecture Review

### Follows xbps-uhelper Patterns ✅
- **Pure Rust**: No `extern "C"` or FFI to C libraries (sha2, hex crates used)
- **libxbps API shim**: Provides `xbps.rs` + `xbps_impl.rs` with `include!` pattern
- **No OpenSSL**: Uses RustCrypto `sha2` crate for SHA256
- **Error handling**: Uses `thiserror` for error types
- **CLI**: Uses `clap` v4 with derive

### Structure
```
src/
├── main.rs       - Entry point, CLI handling, file/stdin processing
├── cli.rs        - Command-line argument definitions
├── error.rs      - Error types (XbpsDigestError)
├── xbps.rs       - FFI module declarations, constants, init()
├── xbps_impl.rs  - Pure Rust impl of libxbps C API (xbps_file_sha256*)
```

### xbps_impl.rs Functions (Pure Rust)
- `xbps_file_sha256` - SHA256 hash file to hex string buffer
- `xbps_file_sha256_raw` - SHA256 hash file to raw 32-byte buffer
- `xbps_file_sha256_check` - Verify file hash against expected

### Unused Code (Dead Code Warnings)
- `xbps_file_sha256`, `xbps_file_sha256_raw`, `xbps_file_sha256_check` - not called from main
- `c_to_str` helper - not used
- Constants `XBPS_SHA256_DIGEST_SIZE`, `XBPS_SHA256_SIZE` - not used
- `init()` function - not used
- Error variants `InvalidArgument`, `UnsupportedMode` - not constructed
- Dependencies `libc`, `anyhow`, `predicates`, `tempfile` - unused

### Recommendations
- Remove unused FFI functions from xbps_impl.rs (or mark `#[allow(dead_code)]`)
- Remove unused dependencies from Cargo.toml
- Add unit tests for hash functions
- Consider using the FFI functions from main.rs for consistency

## Compliance with Reconstruction Rules
- ✅ Pure Rust implementation
- ✅ No `extern "C"` / OpenSSL
- ✅ libxbps API via `include!` pattern
- ✅ Uses nix crate for syscalls (N/A - no syscalls needed)
- ✅ Builds in release mode
- ✅ Binary executes and produces correct SHA256 output