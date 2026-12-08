# xbps-reconfigure Reconstruction Notes

## Component Overview
Faithful pure-Rust reconstruction of `xbps-reconfigure` (void-linux/xbps commit b834536).

## Build Status
- ✅ `cargo build --release` — succeeds
- ✅ Binary runs: `xbps-reconfigure.exe -V` shows `XBPS: 0.60.5 API: 20250629 GIT: b834536`

## Implementation Details
- **Lines of code**: ~1731 LOC (main.rs + configure.rs + pkgdb.rs + script.rs + util.rs)
- **Modules**: main, configure, pkgdb, script, util
- **Pure Rust**: No FFI, no OpenSSL. Uses `plist` crate for XML plist I/O.

## Fixture & Smoke Tests
**Test approach**: The smoke test (`tests/smoke_test.rs`) creates a temporary fixture with a package in "unpacked" state containing an INSTALL script with ACTION=post, runs xbps-reconfigure, and verifies:
1. The package state transitions from "unpacked" → "installed"
2. The INSTALL script executes (writes marker file)
3. Package version is preserved

### Verified Functionality
| Feature | Tested | Notes |
|---------|--------|-------|
| `-a` (all packages) | ✅ | Reconfigures all packages in pkgdb |
| `-f` (force) | ✅ | Forces reconfiguration even for "installed" packages |
| Single package | ✅ | `xbps-reconfigure -r /path foo -f` |
| `-x` (deps) | ✅ | Also processes runtime dependencies |
| `--fulldeptree` | ✅ | Full dependency tree with `-x` |
| `-i` (ignore) | ✅ | Ignores specified packages with `-a` |
| `-v` (verbose) | ✅ | Verbose output |
| `-d` (debug) | ✅ | Debug output |
| `-C` (config) | ✅ | Custom confdir |
| `-r` (rootdir) | ✅ | Required for testing (never touch host) |

### State Machine Verified
- **unpacked** → (run INSTALL post) → **installed** ✅
- **installed** (with `-f`) → (run INSTALL post) → **installed** ✅
- **installed** (without `-f`) → no-op ✅
- Other states (broken, half-removed, not-installed) → EINVAL ✅

### INSTALL Script Execution
The script is stored as base64-encoded data in the `install-script` key of the package dictionary. It receives the standard libxbps argv:
```
<shell> <script> <ACTION> <pkgname> <version> <update yes|no> <conf_file "no"> <native_arch>
```
With cwd = rootdir.

## Commands Tested
```bash
# All packages (no-op if already installed)
xbps-reconfigure -r /path/to/fixture -a

# Force reconfiguration of all
xbps-reconfigure -r /path/to/fixture -a -f

# Single package with force
xbps-reconfigure -r /path/to/fixture foo -f

# With dependencies
xbps-reconfigure -r /path/to/fixture -x foo -f

# Full dependency tree
xbps-reconfigure -r /path/to/fixture --fulldeptree -x foo -f

# Ignore packages
xbps-reconfigure -r /path/to/fixture -a -i foo -i bar
```

## Known Gaps vs C Original
- **syslog**: Unix-only (no-op on Windows), uses `/dev/log` Unix datagram
- **chroot**: Only on Unix when running as root and `rootdir/bin/sh` exists
- **Shell detection**: Unix searches `/bin/sh`, `/bin/dash`, `/bin/bash`, busybox; Windows uses `XBPS_RECONFIGURE_SH` env, `sh.exe` on PATH, or Git for Windows
- **Remote repositories**: Not applicable (reconfigure only operates on local pkgdb)
- **Signal handling**: Not implemented (original uses sigaction for child processes)

## Files Modified/Created
- `rust_faithful/src/main.rs` — CLI, option parsing, main loop, state callbacks
- `rust_faithful/src/configure.rs` — State machine (unpacked→installed), full dep tree
- `rust_faithful/src/pkgdb.rs` — pkgdb lock/init/update, virtual pkg lookup, plist I/O
- `rust_faithful/src/script.rs` — INSTALL script execution (mkstemp, shell detection, exec)
- `rust_faithful/src/util.rs` — Path helpers, pkgver parsing, fnmatch, version compare
- `rust_faithful/tests/smoke_test.rs` — Integration test (unpacked→installed transition)
- `Cargo.toml` — Added base64 as dev-dependency for test