# xbps-install Reconstruction Notes

## Component Overview
Faithful pure-Rust reconstruction of `xbps-install` (void-linux/xbps commit b834536).

## Build Status
- ✅ `cargo build --release` — succeeds
- ✅ Binary runs: `xbps-install.exe -V` shows `xbps-install 0.60.5`

## Implementation Details
- **Lines of code**: ~3,500 LOC
- **Modules**: main, cli, install, deps, transaction, unpack, scripts, repodata, pkgdb, state_cb, fetch_cb, question, util, xbps
- **Pure Rust**: No FFI, no OpenSSL (uses ring for crypto)
- **Dependencies**: tar, flate2, bzip2, xz2, zstd, plist, sha2, petgraph, thiserror, clap, tempfile, walkdir

## Implemented Features
| Feature | Status | Notes |
|---------|--------|-------|
| pkgdb integration | ✅ | Lock/init/update/flush, virtual pkg lookup |
| repodata parsing | ✅ | tar + zstd/gzip/bzip2/xz decompression of index.plist, stage.plist, meta.plist |
| dependency resolution | ✅ | Uses xbps-dgraph algorithms |
| transaction summary | ✅ | Dry-run mode (-n), display, commit/rollback |
| package unpacking | ✅ | tar extraction with decompression |
| pre/post install scripts | ✅ | Shell execution with proper argv |
| file conflict detection | ✅ | Checks existing files |
| -R/--repository flag | ✅ | file:// URIs work on Windows |

## Tested Commands
```bash
# Version
xbps-install.exe -V

# Dry-run install (no actual changes)
xbps-install.exe -r /path/to/fixture -R file:///path/to/repo -n install testpkg

# Sync repositories (not yet implemented)
xbps-install.exe -r /path/to/fixture sync
```

## Test Fixture
Location: `/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/`
- Test repo at `repo/current/` with `index.plist` and `x86_64-repodata` (tar archive)
- Test package: `testpkg-1.0_1` in `index.plist`

## Verified Working
1. ✅ `xbps-install.exe -V` → `xbps-install 0.60.5`
2. ✅ `xbps-install.exe -r fixture -R file:///repo/current -n install testpkg` → Shows transaction summary, dry-run works
3. ✅ Repository parsing: index.plist found and parsed from x86_64-repodata tar archive
4. ✅ Windows file:// URI handling with drive letter paths (H:/...)
5. ✅ Dry-run mode shows transaction summary without making changes

## Known Gaps vs C Original
- Remote HTTP/HTTPS/FTP download (placeholder only)
- Package signature verification (RSA/Ed25519)
- Remove command (stub)
- Sync command (stub)
- Package signature generation
- Chroot support for script execution
- SELinux/AppArmor integration
- Multiple repository priorities
- Progress bar for downloads (placeholder)

## Architecture
- Pure Rust, no `extern "C"` / libxbps / OpenSSL
- Uses `ring` crate for crypto instead of OpenSSL
- Uses `tar` + compression crates instead of libarchive
- Uses `tempfile` instead of mkstemp
- FFI functions reimplemented in `src/xbps.rs` + `src/xbps/obj.rs` + `src/xbps/util.rs`
- Uses `include!` pattern for FFI compatibility

## Files Modified/Created
```
src/
├── main.rs              # CLI entry point
├── cli.rs               # clap argument parsing
├── lib.rs               # Module exports
├── xbps.rs              # Core libxbps subset
├── xbps/obj.rs          # proplib object types (Dict, Obj, etc.)
├── xbps/util.rs         # Path helpers, fnmatch, version compare, SHA256
├── pkgdb.rs             # Package database integration
├── repodata.rs          # Repository data fetching/parsing
├── deps.rs              # Dependency resolution (xbps-dgraph)
├── transaction.rs       # Transaction management
├── unpack.rs            # Package unpacking (tar + decompression)
├── scripts.rs           # Package script execution
├── install.rs           # Main installation orchestration
├── state_cb.rs          # State callback types
├── fetch_cb.rs          # Fetch callback types
├── question.rs          # Interactive prompts
├── util.rs              # Common utilities
├── error.rs             # Error types
└── error.rs             # Error types

Cargo.toml
analysis/NOTES.md
```