# xbps-fbulk - Analysis Notes

## Build Status
- ✅ `cargo build --release` - SUCCESS
- ✅ `cargo test` - SUCCESS (0 tests, no test suite exists)
- ✅ Binary smoke test - WORKS (CLI parsing, --version)

## Binary Verification
```bash
> xbps-fbulk.exe --version
0.1.0
```
Note: Actual functionality requires a void-packages repository with xbps-src and initialized masterdir.

## Architecture Review

### Follows xbps-uhelper Patterns ✅
- **Pure Rust**: No `extern "C"` or FFI to C libraries
- **No nix crate**: No direct syscalls needed (uses std::process::Command to spawn xbps-src)
- **No OpenSSL**: No cryptographic operations
- **Error handling**: Uses `thiserror` for error types
- **CLI**: Uses `clap` v4 with derive

### Structure
```
src/
├── main.rs   - Entry point, argument validation, setup
├── cli.rs    - Command-line argument definitions
├── error.rs  - Error types (XbpsFbulkError)
├── bulk.rs   - Core bulk build logic
```

### bulk.rs - Core Implementation
- `BulkState` - Manages build state:
  - `items`: HashMap of package name -> Item
  - `build_list` / `run_list`: Queues
  - Counters: n_parallel, n_running, n_built, n_finished, n_checked, n_total
  - log_dir, verbose, void_packages paths

- `Item` - Package build item:
  - `status`: Waiting, DepFail, Build, Run, Done
  - `pkgn`: Package name
  - `dcount`: Dependency count
  - `deps` / `rdeps`: Dependencies and reverse dependencies
  - `xcode`: Exit code
  - `pid`: Child process ID

- `ordered_depends(pkgn)` - Recursively resolves build dependencies:
  - Runs `xbps-src show-build-deps <pkgn>` 
  - Parses output for dependencies
  - Recursively processes each dependency
  - Tracks reverse dependencies and dependency counts
  - Adds to build_list when all deps satisfied

- `run_builds()` - Spawns up to n_parallel builds:
  - Runs `./xbps-src -E -N -t pkg <pkgn>` in background
  - Captures stdout/stderr to log_dir/run/<pkgn>.txt
  - Tracks PIDs in run_list

- `wait_running()` - Checks for completed processes:
  - Uses `ps -p <pid>` to check if process exists
  - Processes completions, updates dependency counts
  - Handles dependency failures (DepFail status)

- `run_bulk()` - Main entry point:
  - Scans srcpkgs for templates
  - Filters by requested packages (or all)
  - Calls ordered_depends for each
  - Loops run_builds/wait_running until complete

### Unused Code (Dead Code Warnings)
- `PathBuf` import in main.rs - unused
- Error variant `PackageNotFound` - not constructed
- `Item.pkgn` field - never read (only used as HashMap key)
- System rebuild mode (`-s` flag) - not implemented (returns early)
- Dependencies: `anyhow`, `libc`, `serde`, `serde_json`, `tempfile` (duplicated), `walkdir` - all unused

### Recommendations
- Remove unused dependencies from Cargo.toml
- Implement system rebuild mode (`-s` flag)
- Add unit tests for dependency resolution logic
- Consider using `walkdir` for srcpkgs scanning (currently uses fs::read_dir)
- Add proper process waiting (currently uses `ps` command which is Unix-specific)
- Consider cross-platform process management

## Compliance with Reconstruction Rules
- ✅ Pure Rust implementation
- ✅ No `extern "C"` / OpenSSL
- ✅ No direct syscalls needed (spawns xbps-src as child process)
- ✅ Builds in release mode
- ✅ Binary executes (CLI parsing works)

## Platform Note
This utility is designed to run on the build host (typically Linux) where:
- void-packages repository exists
- xbps-src is available in the void-packages directory
- masterdir is initialized (binary-bootstrap run)
On Windows, the CLI works but actual bulk building would require WSL or Linux environment.