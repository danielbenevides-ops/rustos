# xbps-uunshare - Analysis Notes

## Build Status
- ✅ `cargo build --release` - SUCCESS
- ✅ `cargo test` - SUCCESS (0 tests, no test suite exists)
- ✅ Binary smoke test - WORKS (CLI parsing, --version)

## Binary Verification
```bash
> xbps-uunshare.exe --version
0.1.0
```
Note: Actual functionality requires Linux with user namespaces (unshare, mount, etc.)

## Architecture Review

### Follows xbps-uhelper Patterns ✅
- **Pure Rust**: No `extern "C"` or FFI to C libraries
- **nix crate for syscalls**: Uses `nix` crate with features ["process", "mount", "sched", "fs", "user"]
- **No OpenSSL**: No cryptographic operations needed
- **Error handling**: Uses `thiserror` for error types
- **CLI**: Uses `clap` v4 with derive

### Structure
```
src/
├── main.rs       - Entry point, argument validation, platform dispatch
├── cli.rs        - Command-line argument definitions, BindMount struct
├── error.rs      - Error types (XbpsUunshareError)
├── linux_impl.rs - Linux-specific implementation using nix crate
```

### linux_impl.rs - Key Functions (uses nix crate)
- `run_unshare` - Main entry point
- Unshares namespaces: `CLONE_NEWUSER | CLONE_NEWNS | CLONE_NEWIPC | CLONE_NEWUTS`
  - Note: Does NOT use `CLONE_NEWPID` (unlike uchroot)
- `setup_uid_gid_maps` - Writes to `/proc/self/uid_map`, `/proc/self/gid_map`, `/proc/self/setgroups`
- `bind_mount` - Bind mounts with MS_BIND | MS_REC | MS_PRIVATE
  - Mounts: /proc, /sys, /dev, user-specified
- `chdir` to chroot dir
- Bind mount chroot to itself
- `mount(MS_MOVE)` to move chroot as rootfs
- `chroot(".")`
- `execvp` to execute command

### Differences from xbps-uchroot
| Feature | xbps-uchroot | xbps-uunshare |
|---------|-------------|---------------|
| PID namespace | Yes (CLONE_NEWPID) | No |
| OverlayFS | Yes (-O, -t flags) | No |
| bind-ro | Yes (-B) | No |
| bind-rw | Yes (-b) | Yes (-b) |
| tmpfs | Yes (-t) | No |
| Signal handlers | Yes (cleanup) | No |

### Unused Code (Dead Code Warnings)
- `BindMount` struct and `bind_mounts()` method in cli.rs - not used (main uses raw strings)
- `ArgGroup` import in cli.rs - unused
- Error variants `NamespaceError`, `MountError`, `ChrootError`, `ExecError` - not constructed
- `run_unshare` stub for non-Linux - marked unused (correct, platform-gated)
- Variables `cmd`, `cmd_args`, `chroot_dir` in main.rs - assigned but not used (passed to linux_impl)
- Dependency `libc` - unused (nix re-exports needed types)

### Recommendations
- Use `BindMount` struct from cli.rs in main.rs instead of raw string vectors
- Remove unused `libc` dependency
- Remove unused `ArgGroup` import
- Add integration tests (requires Linux with namespace support)

## Compliance with Reconstruction Rules
- ✅ Pure Rust implementation
- ✅ No `extern "C"` / OpenSSL
- ✅ Uses nix crate for all syscalls (unshare, mount, chroot, execvp, write to /proc)
- ✅ Linux-specific code gated with `#[cfg(target_os = "linux")]`
- ✅ Builds in release mode
- ✅ Binary executes (CLI parsing works)

## Platform Note
This utility requires Linux kernel with:
- User namespaces (CLONE_NEWUSER)
- Mount namespaces (CLONE_NEWNS)
- IPC namespaces (CLONE_NEWIPC)
- UTS namespaces (CLONE_NEWUTS)
- /proc filesystem for uid/gid mapping
On Windows, only the CLI argument parsing works; the actual functionality is stubbed.