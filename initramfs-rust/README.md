# initramfs-rust

A complete, modern initramfs generator written in Rust with full module system, kernel dependency resolution, firmware handling, multiple compression algorithms, microcode loading, and a flexible hook system.

## Features

- **Module System**: Pre-defined modules for busybox, kmod, udevd, runit, network, filesystem, crypto
- **Kernel Module Dependency Resolution**: Parses `modules.dep`, `modules.alias`, `modules.builtin`, `modules.firmware`
- **Firmware Handling**: Copies firmware from `/usr/lib/firmware` with package support
- **Compression**: zstd, gzip, xz, lz4 with configurable levels and multithreading
- **Microcode Loading**: Intel and AMD microcode with early initrd support
- **Hook System**: Pre-mount, mount, cleanup hooks with custom script support
- **Windows-Compatible Build**: Cross-compile and test on Windows via WSL/QEMU
- **Profile System**: TOML-based profiles compatible with mkiso-rust
- **Templates**: Minimal, desktop, server, and live boot profiles

## Installation

```bash
# From source
git clone https://github.com/rustos/initramfs-rust
cd initramfs-rust
cargo install --path .

# Or with all compression algorithms
cargo install --path . --features all-compression
```

## Quick Start

```bash
# Generate default profile
initramfs-gen gen-profile -o my-profile.toml

# Build initramfs using default profile
initramfs-gen build my-profile.toml

# Build with specific kernel version and compression
initramfs-gen build my-profile.toml -k 6.5.0-arch1-1 -c zstd -o initramfs.img

# List available modules
initramfs-gen list-modules

# Show module dependencies
initramfs-gen deps crypto
```

## Profiles

Profiles are TOML files that define the initramfs configuration. See `profile.toml` for a complete example.

### Built-in Templates

```bash
# Minimal (embedded systems)
initramfs-gen build minimal

# Desktop (full featured)
initramfs-gen build desktop

# Server (RAID, LVM, encryption)
initramfs-gen build server

# Live boot (overlayfs)
initramfs-gen build live
```

### Profile Structure

```toml
name = "my-profile"
version = "1.0"
description = "Custom initramfs profile"

[kernel]
version = "6.5.0"              # Auto-detect if omitted
command_line = "quiet splash"  # Kernel cmdline
module_dirs = ["/lib/modules"]
builtin_modules = ["ext4", "btrfs"]

[modules]
include = ["base", "busybox", "kmod", "udevd", "network", "filesystem", "crypto"]
exclude = []
categories = ["base", "busybox", "kmod", "udevd"]
extra_binaries = ["/usr/bin/custom-tool"]
extra_libraries = ["libcustom.so"]
extra_configs = ["/etc/custom"]

[firmware]
include = ["i915/kbl_dmc_ver1_04.bin"]
exclude = []
packages = ["intel-wifi", "amd-gpu", "ethernet", "bluetooth", "storage", "audio"]
extra_dirs = ["/custom/firmware"]

[compression]
algorithm = "zstd"    # zstd, gzip, xz, lz4, none
level = 3             # Algorithm-specific
threads = 0           # 0 = auto

[microcode]
enabled = true
vendor = "auto"       # intel, amd, auto
early_initrd = true
extra_paths = []

[hooks]
builtin = ["default", "raid", "lvm", "crypto"]
custom = [
  { name = "custom-hook", point = "pre-mount", command = "/bin/custom", args = ["arg1"], timeout = 30, required = false }
]
directories = ["/etc/initramfs/hooks"]

[output]
filename = "initramfs-{kernel}.img"
directory = "."
create_symlinks = true
symlink_names = ["initramfs.img"]

[build]
parallel = true
jobs = 0
verbose = false
dry_run = false
keep_temp = false
```

## Modules

### Available Modules

| Module | Category | Description |
|--------|----------|-------------|
| `base` | base | Minimal init, shell, basic commands |
| `busybox` | busybox | Busybox multi-call binary |
| `kmod` | kmod | modprobe, lsmod, insmod, rmmod, depmod |
| `udevd` | udevd | udevd, udevadm, rules |
| `runit` | runit | runsv, runsvdir, sv, chpst, runit-init |
| `network` | network | ip, ss, dhcpcd, wpa_supplicant, iw |
| `filesystem` | filesystem | mount, blkid, lsblk, fsck, mkfs.* |
| `crypto` | crypto | cryptsetup, veritysetup, dmsetup |

### Module Dependencies

Modules declare dependencies automatically:
- `crypto` → `filesystem` → `kmod` → `busybox` → `base`
- `udevd` → `kmod` → `busybox` → `base`
- `network` → `kmod` → `busybox` → `base`
- `runit` → `busybox` → `base`

## Kernel Module Resolution

The generator automatically:
1. Loads `modules.dep` for the target kernel version
2. Parses `modules.alias` for hardware matching
3. Reads `modules.builtin` for built-in modules
4. Processes `modules.firmware` for required firmware
5. Resolves all transitive dependencies

## Firmware Packages

Pre-defined firmware packages:
- `intel-wifi` - Intel WiFi firmware (iwlwifi)
- `amd-gpu` - AMD GPU firmware (amdgpu, radeon)
- `nvidia` - NVIDIA firmware
- `bluetooth` - Bluetooth firmware (brcm, intel, qca)
- `ethernet` - Ethernet firmware (e1000e, igb, ixgbe, rtl, etc.)
- `storage` - Storage controller firmware (megaraid, mpt3sas, nvme)
- `audio` - Audio DSP firmware (intel sof)
- `all` - All firmware

## Compression

| Algorithm | Extension | Levels | Threads | Best For |
|-----------|-----------|--------|---------|----------|
| zstd | .zst | -131072 to 22 | Yes | General purpose (default) |
| gzip | .gz | 1-9 | No | Maximum compatibility |
| xz | .xz | 0-9 | No | Maximum compression |
| lz4 | .lz4 | 1-12 | No | Maximum speed |
| none | (none) | - | - | Development |

## Microcode

Automatically detects CPU vendor and includes appropriate microcode:
- Intel: `/usr/lib/firmware/intel-ucode/*`
- AMD: `/usr/lib/firmware/amd-ucode/*`

Creates early initrd for microcode loading before main initramfs.

## Hooks

### Hook Points

- `pre-mount` - Before root filesystem mount (module loading, udev, RAID, LVM, crypto)
- `mount` - During mount (mount root, sysfs, procfs, devtmpfs)
- `cleanup` - Before switching root (unmount, stop services)

### Built-in Hook Sets

- `default` - Basic hooks for most systems
- `minimal` - Only mount-root hook
- `raid` - mdadm assembly
- `lvm` - LVM volume group activation
- `crypto` - LUKS decryption
- `overlay` - OverlayFS setup

### Custom Hooks

```toml
[hooks]
custom = [
  { name = "my-hook", point = "pre-mount", command = "/bin/my-script", args = ["--verbose"], timeout = 60, required = true, environment = { VAR = "value" } }
]
```

Hook scripts receive environment variables:
- `INITRAMFS_HOOK_NAME` - Hook name
- `INITRAMFS_HOOK_POINT` - Hook point
- `INITRAMFS_ROOT` - Initramfs root directory
- `INITRAMFS_KERNEL_VERSION` - Kernel version
- `INITRAMFS_KERNEL_CMDLINE` - Kernel command line

## Windows Support

On Windows, initramfs-rust provides:

1. **Cross-compilation**: Build for Linux using `x86_64-unknown-linux-musl` target
2. **WSL Integration**: Build inside WSL distro
3. **QEMU Testing**: Test initramfs in QEMU with WHPX acceleration

```bash
# Setup cross-compilation
cargo install cross
cross build --target x86_64-unknown-linux-musl --release

# Or use the portable build environment
initramfs-gen-test --create-env ./build-env
```

### Windows QEMU Test

```bash
initramfs-gen test initramfs.img -k vmlinuz -m 1024
```

Requires QEMU for Windows with WHPX support.

## Integration with mkiso-rust

Profiles are compatible with mkiso-rust profile system:

```toml
# In mkiso-rust profile
[initramfs]
profile = "desktop"
kernel = "6.5.0"
compression = "zstd"
```

## Development

### Building

```bash
# Debug build
cargo build

# Release build with all features
cargo build --release --features all-compression

# Run tests
cargo test

# Run integration tests
cargo test --test integration_test
```

### Project Structure

```
src/
├── main.rs              # CLI entry point
├── lib.rs               # Library exports
├── module/              # Module system
├── kernel/              # Kernel module resolution
├── firmware/            # Firmware handling
├── compression/         # Compression algorithms
├── microcode/           # Microcode loading
├── hooks/               # Hook system
├── profile/             # Profile management
├── windows/             # Windows compatibility
└── builder/             # Main builder logic
```

## License

MIT OR Apache-2.0

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests: `cargo test`
5. Submit a pull request

## Related Projects

- [mkiso-rust](https://github.com/rustos/mkiso-rust) - ISO image generator
- [rustos](https://github.com/rustos) - Rust operating system components