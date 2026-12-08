# xbps-uchroot - Analysis Notes

## Build Status
- ✅ `cargo build --release` - SUCCESS
- ✅ `cargo test` - SUCCESS (0 tests, no test suite exists)
- ✅ Binary smoke test - WORKS (CLI parsing, --version)

## Binary Verification
```bash
> xbps-uchroot.exe --version
0.1.0
```
Note: Actual functionality requires Linux with user namespaces (unshare, mount, fork, etc.)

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
├── error.rs      - Error types (XbpsUchrootError)
├── linux_impl.rs - Linux-specific implementation using nix crate
```

### linux_impl.rs - Key Functions (uses nix crate)
- `run_uchroot` - Main entry point
- `setup_signal_handlers` - SIGINT/SIGTERM/SIGQUIT handlers
- `child_process` - Child process after fork:
  - `unshare(CLONE_NEWUSER | CLONE_NEWNS | CLONE_NEWIPC | CLONE_NEWUTS | CLONE_NEWPID)`
  - `mount` / as private (MS_PRIVATE | MS_REC)
  - OverlayFS setup (if requested)
  - Bind mounts: /proc, /sys, /dev, /dev/shm, user-specified
  - `chdir` to chroot dir
  - Bind mount chroot to itself
  - `mount(MS_MOVE)` to move chroot as rootfs
  - `chroot(".")`
  - `setgid`/`setuid` to restore original uid/gid
  - `execvp` to execute command
- `setup_overlayfs` - Creates upperdir/workdir/masterdir, mounts overlay
- `bind_mount` / `remount_rdonly` / `add_bind_mount` - Mount helpers

### Unused Code (Dead Code Warnings)
- `BindMount` struct and `bind_mounts()` method in cli.rs - not used (main uses raw strings)
- `parse_bind_mount` in cli.rs - not used (duplicated in linux_impl.rs)
- Error variants `NamespaceError`, `MountError`, `ChrootError`, `ExecError`, `WaitError` - not constructed
- `run_uchroot` stub for non-Linux - marked unused (correct, platform-gated)
- Variables `cmd`, `cmd_args`, `chroot_dir` in main.rs - assigned but not used (passed to linux_impl)
- Dependency `libc` - unused (nix re-exports needed types)
- Dependency `tempfile` - only used in dev-dependencies but also in target cfg

### Recommendations
- Use `BindMount` struct from cli.rs in main.rs instead of raw string vectors
- Remove duplicate `parse_bind_mount` from linux_impl.rs
- Remove unused `libc` dependency
- Move `tempfile` to target-specific dependencies (only used on Linux)
- Add integration tests (requires Linux with namespace support)

## Compliance with Reconstruction Rules
- ✅ Pure Rust implementation
- ✅ No `extern "C"` / OpenSSL
- ✅ Uses nix crate for all syscalls (unshare, mount, fork, chroot, execvp, etc.)
- ✅ Linux-specific code gated with `#[cfg(target_os = "linux")]`
- ✅ Builds in release mode
- ✅ Binary executes (CLI parsing works)

## Platform Note
This utility requires Linux kernel with:
- User namespaces (CLONE_NEWUSER)
- Mount namespaces (CLONE_NEWNS)
- IPC namespaces (CLONE_NEWIPC)
- UTS namespaces (CLONE_NEWUTS)
- PID namespaces (CLONE_NEWPID)
- OverlayFS support (for -O flag)
On Windows, only the CLI argument parsing works; the actual functionality is stubbed.