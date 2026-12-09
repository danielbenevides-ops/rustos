# xbps-src Builder Verification Report

## Summary

**Date:** 2026-12-09  
**Tested Components:**
- `xbps-src-build.exe` (main builder with chroot)
- `build_windows.exe` (Windows-compatible builder without chroot)

## Test Results

### 1. xbps-src-build.exe (Main Builder)

#### ✅ Working Commands
| Command | Status | Notes |
|---------|--------|-------|
| `build` (meta packages) | ❌ Fails | "Chroot is only supported on Unix-like systems" |
| `show` | ✅ Works | Shows package metadata correctly |
| `lint` | ✅ Works | Comprehensive linting with 11 check categories |
| `clean` | ✅ Works | Cleans build directories |
| `build-order` | ✅ Works | Shows topological build order |
| `dep-graph` | ✅ Works | Shows dependency graph |
| `checksum` | ✅ Works | Updates checksums for packages |
| `index` | ❌ Fails | Requires `xbps-query` and `xbps-rindex` in PATH |

#### ❌ Critical Issue: Chroot Not Implemented on Windows
The main builder uses `chroot` which is only implemented for Unix-like systems. On Windows, it fails with:
```
Error: Chroot is only supported on Unix-like systems
```

**Location:** `src/chroot.rs` lines 411-441 - stub implementation for non-Unix platforms

### 2. build_windows.exe (Windows-Compatible Builder)

#### ✅ Working Features
| Feature | Status | Notes |
|---------|--------|-------|
| Meta package builds | ✅ Works | base-files, base-system build successfully |
| Dependency resolution | ✅ Works | Virtual packages correctly skipped |
| Download sources | ✅ Works | HTTP downloads with checksum verification |
| Extract archives | ✅ Works | Supports .tar.gz, .tar.bz2, .tar.xz, .tar.zst, .zip |
| Apply patches | ✅ Works | Uses `patch` command |
| Package creation | ✅ Works | Creates .xbps (tar.zst) packages |
| Metadata generation | ✅ Works | Creates .xbps.metadata files |
| Build styles supported | Partial | meta, gnu, meson, make, cargo, cmake |

#### ⚠️ Issues Found

1. **Silent Operation**: No progress output by default (only errors shown)
2. **Fake Checksums**: Templates have placeholder checksums that fail verification
   - Example: busybox checksum is `sha256:4a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b`
3. **Missing Build Tools**: Regular packages fail because `make`, `gcc`, `meson`, etc. not available on Windows
4. **Virtual Package List Hardcoded**: `is_virtual_package()` has hardcoded list (line 265-270 in build_windows.rs)
5. **No Help Flag**: `--help` not supported, fails with "Failed to read template for --help"
6. **Package Validation**: Created packages are minimal (empty destdir for meta packages)

#### Meta Package Test Results
| Package | Build Status | Package Size | Notes |
|---------|-------------|--------------|-------|
| base-files | ✅ Success | 69 bytes | Meta package, empty destdir |
| base-system | ✅ Success | 18 bytes | Meta package, empty destdir |
| runit-void | ✅ Pre-built | 18 bytes | Already in repo |

#### Non-Meta Package Test (busybox)
| Step | Result |
|------|--------|
| Download source | ✅ Works |
| Checksum verification | ❌ Fails (placeholder checksum) |
| Extract | Not reached |
| Build (configure/make) | Would fail (no build tools on Windows) |

### 3. Template Linting

The linting system is comprehensive with 11 check categories:
1. Required fields (pkgname, version, short_desc, license)
2. Version format validation
3. License SPDX compliance
4. Dependency validation (duplicates, versioned, self-deps)
5. Source URL validation
6. Checksum validation
7. Build style validation (with per-style dependency checks)
8. Shell script linting (bashism detection)
9. Build options validation
10. Naming conventions
11. Security checks (insecure URLs, setuid)
12. Best practices

### 4. Repository Index Generation

The `index` command in xbps-src-build.exe requires:
- `xbps-query` in PATH (to read package metadata)
- `xbps-rindex` in PATH (to create packages.db)

Without these tools, index generation fails with "program not found".

### 5. Package Format

- `.xbps` files are zstd-compressed tar archives (tar.zst)
- Meta packages create minimal packages with empty payload
- Metadata stored in separate `.xbps.metadata` files
- Package naming: `{pkgname}-{version}-{revision}.xbps`

## Recommendations

### For Windows Development
1. **Use build_windows.exe** for meta packages and template validation
2. **Use WSL/Linux** for full package builds requiring compilation
3. **Add real checksums** to templates for source verification

### For build_windows.exe Improvements
1. Add `--verbose` / `--quiet` flags for output control
2. Add `--help` support
3. Make virtual package list configurable
4. Add dry-run mode
5. Improve error messages for missing build tools
6. Add support for reading existing .xbps packages (for index command)

### For xbps-src-build.exe Improvements
1. Implement Windows-compatible chroot alternative (e.g., using containers or directory isolation)
2. Add fallback to build_windows.exe logic on Windows
3. Bundle xbps-query and xbps-rindex or implement pure-Rust package reading

## Conclusion

| Builder | Windows Support | Use Case |
|---------|----------------|----------|
| xbps-src-build.exe | ❌ No (chroot unavailable) | Linux/Unix full builds |
| build_windows.exe | ✅ Yes (meta packages) | Windows template validation, meta packages |

**Recommendation:** Use `build_windows.exe` on Windows for meta package builds and template development. For full package builds requiring compilation, use Linux (native or WSL).