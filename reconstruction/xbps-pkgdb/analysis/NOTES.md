# xbps-pkgdb Reconstruction Notes

## Component Overview
Faithful pure-Rust reconstruction of `xbps-pkgdb` (void-linux/xbps commit b834536).

## Build Status
- ✅ `cargo build --release` — succeeds
- ✅ Binary runs: `xbps-pkgdb.exe -V` shows `XBPS: 0.60.5 API: 20250629 GIT: b834536`

## Implementation Details
- **Lines of code**: ~1929 LOC (main.rs + check*.rs + xbps.rs)
- **Modules**: main, check, check_pkg_files, check_pkg_symlinks, check_pkg_rundeps, check_pkg_alternatives, check_pkg_unneeded, xbps
- **Pure Rust**: No FFI, no OpenSSL, no libarchive. Uses `plist` crate for XML plist I/O, `sha2` for SHA256.

## Fixture & Smoke Tests
**Fixture location**: `analysis/fixture/` (created by `analysis/make_fixture.sh`)

The fixture contains:
- Two packages: `foo-1.0_1` and `bar-1.2_1` (both state=installed)
- Package `foo` has:
  - Files: `/usr/bin/foo` (correct hash), `/usr/lib/libfoo.so` (WRONG hash), `/usr/share/foo/gone.txt` (missing)
  - Conf files: `/etc/foo.conf` (missing)
  - Symlinks: `/usr/bin/foo-link` → `/usr/bin/foo` (broken)
  - Dependencies: `bar>=1.0`, `libbar>=1.0`, `missing>=2.0` (unsatisfied)
  - Alternatives: `vi` group
- Package `bar` has:
  - Files: `/usr/bin/bar` (correct hash)
  - Conf files: `/etc/bar.conf` (WRONG hash)
  - Provides: `libbar-1.0_1`

### Verified Checks
| Check | Flag | Status | Notes |
|-------|------|--------|-------|
| Files | `--checks files` | ✅ | Detects hash mismatch, missing files, missing conf files |
| Symlinks | `--checks files` | ✅ | Detects broken symlink |
| Dependencies | `--checks dependencies` | ✅ | Detects unsatisfied `missing>=2.0` |
| Alternatives | `--checks alternatives` | ✅ | Detects missing `vi` symlink |
| Pkgdb | `--checks pkgdb` | ✅ | Checks for unneeded packages |

### Mode Changes (`-m`)
| Mode | Tested | Notes |
|------|--------|-------|
| hold | ✅ | Adds `hold=true` to pkg dict |
| unhold | ✅ | Removes `hold` key |
| auto | ✅ | Sets `automatic-install=true` |
| manual | ✅ | Sets `automatic-install=false` |
| repolock | ✅ | Adds `repolock=true` |
| repounlock | ✅ | Removes `repolock` key |

## Commands Tested
```bash
# All packages, files check
xbps-pkgdb -r /path/to/fixture -a --checks files

# All packages, all checks
xbps-pkgdb -r /path/to/fixture -a --checks files,dependencies,alternatives,pkgdb

# Single package
xbps-pkgdb -r /path/to/fixture foo --checks files

# Mode changes
xbps-pkgdb -r /path/to/fixture -m hold foo
xbps-pkgdb -r /path/to/fixture -m unhold foo

# Update pkgdb format
xbps-pkgdb -r /path/to/fixture -u
```

## Known Gaps vs C Original
- Remote repository operations (rpool, fetch) are stubbed
- Transaction operations are stubbed
- Package verification via signature (RSA) not implemented
- Some debug/verbose output formatting may differ slightly

## Files Modified/Created
- `rust_faithful/src/main.rs` — CLI, option parsing, main loop
- `rust_faithful/src/check.rs` — check_all, check_pkg orchestration
- `rust_faithful/src/check_pkg_files.rs` — file hash/missing/conf checks
- `rust_faithful/src/check_pkg_symlinks.rs` — symlink verification
- `rust_faithful/src/check_pkg_rundeps.rs` — runtime dependency resolution
- `rust_faithful/src/check_pkg_alternatives.rs` — alternatives group verification
- `rust_faithful/src/check_pkg_unneeded.rs` — unneeded package detection
- `rust_faithful/src/xbps.rs` — Core libxbps subset (pkgdb, util, hash, plist, path helpers)
- `analysis/fixture/` — Test fixture with intentional errors
- `analysis/make_fixture.sh` — Fixture generator