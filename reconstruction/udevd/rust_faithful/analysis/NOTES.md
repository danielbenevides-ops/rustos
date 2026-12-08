# udevd Rust Faithful Reconstruction - Implementation Notes

## Overview
This is a faithful Rust reconstruction of the udevd (udev daemon) from void-linux. The implementation provides:

1. **udevd** - The daemon that listens for kernel uevents via netlink
2. **udevadm** - CLI tool for managing udev (trigger, settle, info, test, control, hwdb, monitor)

## Architecture

### Workspace Structure
- `udevd-rules` - Rule parser and matcher (nom-based parser)
- `udevd-core` - Core functionality: device database, netlink listener, hwdb, builtins, rules engine, file watcher
- `udevd-daemon` - Daemon entry point with signal handling
- `udevadm` - CLI admin tool with clap-based argument parsing

### Key Components

#### 1. Rule Parser (`udevd-rules/src/parser.rs`)
- Uses `nom` parser combinator library
- Parses `/etc/udev/rules.d/*.rules` files
- Supports match operators: `==`, `!=`, `=~`, `!~`
- Supports assignment operators: `=`, `+=`, `:=`
- Handles quoted and unquoted values
- Generates `Rule` structs with match and assignment tokens

#### 2. Rule Matcher (`udevd-rules/src/matcher.rs`)
- Compiles regex patterns on-demand with caching
- Applies rules to device properties
- Supports rule reloading via inotify

#### 3. Device Database (`udevd-core/src/device.rs`)
- In-memory device storage with `Arc<Device>` for sharing
- Indexed by devpath, syspath, and devname
- Persists to `/run/udev/devices.db` (JSON)
- Loads on startup

#### 4. Netlink Listener (`udevd-core/src/netlink.rs`)
- Linux: Uses `nix` crate for NETLINK_KOBJECT_UEVENT socket
- Non-Linux: Stub implementation
- Parses uevent payload (null-separated key=value pairs)
- Async with `tokio::io::unix::AsyncFd`

#### 5. Hardware Database (`udevd-core/src/hwdb.rs`)
- Parses `.hwdb` files from `/etc/udev/hwdb.d/`
- Matches on modalias, subsystem, devtype, USB IDs, PCI IDs
- Applies properties to devices

#### 6. Built-in Commands (`udevd-core/src/builtin.rs`)
- hwdb, settle, trigger, info, test, control
- Extensible registry pattern

#### 7. Rules Engine (`udevd-core/src/rules.rs`)
- Bridges core DeviceProperties with rules DeviceProperties
- Applies hwdb then rules to each device

#### 8. File Watcher (`udevd-core/src/watch.rs`)
- Uses `notify` crate with inotify (Linux) / ReadDirectoryChanges (Windows)
- Watches `/etc/udev/rules.d/` for `.rules` file changes
- Triggers rule reload on modify/create/remove

## Platform Support
- **Linux**: Full netlink support, inotify, daemonize with fork/setsid
- **Windows**: Stub netlink, ReadDirectoryChanges for file watching, no daemonize

## Build
```bash
cargo build --release
```

Produces:
- `target/release/udevd.exe` (~2.1 MB)
- `target/release/udevadm.exe` (~1.6 MB)

## Testing
Both binaries respond to `--help` correctly. Full testing requires Linux environment with:
- Kernel uevents (NETLINK_KOBJECT_UEVENT)
- `/sys` filesystem
- `/dev` management permissions

## Known Limitations
1. Rule parser is simplified - doesn't handle all edge cases (LABEL/GOTO, complex shell patterns)
2. Netlink listener only works on Linux
3. Device node creation (mknod) not implemented - requires root/CAP_MKNOD
4. RUN+= builtin execution not implemented
5. Persistent symlinks not created in `/dev`
6. No uevent monitoring in udevadm monitor
7. Signal handling only on Linux

## Dependencies
Key crates:
- `nix` - Netlink socket (Linux)
- `tokio` - Async runtime
- `nom` - Rule parsing
- `notify` - File watching
- `regex` - Pattern matching
- `clap` - CLI parsing
- `serde` - JSON persistence
- `parking_lot` - Fast locking
- `ahash` - Fast hashing
- `tracing` - Logging