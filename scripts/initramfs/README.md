# RUSTOS Initramfs Generator Integration

This directory contains the integration scripts and configuration for building initramfs images using `initramfs-rust` (a dracut-like initramfs generator written in Rust).

## Overview

The initramfs generator integration provides:

1. **Configuration-driven initramfs generation** via `config.toml`
2. **Build script** (`build_initramfs.sh`) for standalone initramfs building
3. **Rust integration module** (`initramfs_integration.rs`) for programmatic use
4. **Mkiso-rust integration** (`mkiso_integration.rs`) for ISO builds
5. **Updated mkiso.toml** with proper kernel command line and module lists

## Features

- **Compression**: Zstandard (zstd) at level 19 for maximum compression
- **Modules**: Virtio, SCSI, filesystem (ext4, xfs, btrfs, vfat, squashfs, zstd), NLS
- **Firmware**: Intel microcode, AMD microcode, linux-firmware
- **Hooks**: base, udev, autodetect, modconf, block, filesystems, keyboard, fsck, resume
- **Kernel command line**: `root=LABEL=RUSTOS_ROOT rw quiet initrd=initramfs-linux.img`

## Directory Structure

```
scripts/initramfs/
├── config.toml              # Main configuration file
├── build_initramfs.sh       # Standalone build script
├── initramfs_integration.rs # Rust integration library
├── mkiso_integration.rs     # Mkiso-rust integration
├── mkiso_initramfs_patch.rs # Patch for mkiso-rust build.rs
└── README.md                # This file
```

## Quick Start

### Build initramfs standalone

```bash
cd H:\rustos\scripts\initramfs
./build_initramfs.sh
```

This will:
1. Build `initramfs-gen` if not already built
2. Auto-detect kernel version and modules directory
3. Generate initramfs with all configured modules
4. Output to `dist/initramfs/initramfs-linux.img`
5. Copy to ISO boot directory (`target/iso/boot/initramfs-linux.img`)

### Build with specific kernel

```bash
./build_initramfs.sh -k 6.8.0 -o initramfs-custom.img
```

### Dry run (show what would be included)

```bash
./build_initramfs.sh --dry-run
```

### Verbose output

```bash
./build_initramfs.sh -v
```

## Configuration

Edit `config.toml` to customize:

- **Modules**: Add/remove modules in `force_modules`, `add_modules`, `omit_modules`
- **Hooks**: Modify the `hooks` array order
- **Compression**: Change algorithm and level
- **Firmware**: Add custom firmware directories
- **Kernel command line**: Modify `default_params` in `[kernel_params]`

## Integration with mkiso-rust

The mkiso-rust configuration (`reconstruction/mkiso-rust/rust_faithful/mkiso.toml`) has been updated to:

1. Use `initramfs-rust` modules list in all profiles
2. Set kernel command line with `initrd=initramfs-linux.img`
3. Use `root=LABEL=RUSTOS_ROOT` for root filesystem detection

### Profiles Updated

- `base` - Base Void Linux system
- `base-minimal` - Minimal system
- `lxde` - LXDE desktop
- `xfce` - XFCE desktop

### Building ISO with initramfs-rust

```bash
cd H:\rustos\reconstruction\mkiso-rust\rust_faithful
cargo build --release
./target/release/mkiso build base
```

The build process will automatically use `initramfs-rust` if available.

## Module List

The following kernel modules are included by default:

### Virtio
- `virtio` - Virtio core
- `virtio_blk` - Virtio block device
- `virtio_net` - Virtio network device
- `virtio_scsi` - Virtio SCSI device

### SCSI
- `scsi_mod` - SCSI core
- `sd_mod` - SCSI disk
- `sr_mod` - SCSI CD-ROM
- `cdrom` - CD-ROM support

### Loop Device
- `loop` - Loop device support

### Filesystems
- `squashfs` - SquashFS
- `zstd` - Zstd compression (for squashfs)
- `xfs` - XFS
- `btrfs` - Btrfs
- `ext4` - ext4
- `vfat` - FAT32/VFAT

### NLS (Native Language Support)
- `nls_utf8` - UTF-8 support
- `nls_cp437` - Codepage 437 support

## Hooks

Hooks are executed in order:

1. **base** - Base system initialization
2. **udev** - Device event handling
3. **autodetect** - Hardware detection
4. **modconf** - Module configuration
5. **block** - Block device support
6. **filesystems** - Filesystem support
7. **keyboard** - Keyboard support
8. **fsck** - Filesystem checking
9. **resume** - Resume from hibernation

## Firmware

The following firmware is included:

- `intel-ucode` - Intel CPU microcode
- `amd-ucode` - AMD CPU microcode
- `linux-firmware` - General Linux firmware

## Output

- **Standalone**: `dist/initramfs/initramfs-linux.img`
- **ISO Boot**: `target/iso/boot/initramfs-linux.img`
- **Kernel**: `target/iso/boot/vmlinuz-linux` (copied from kernel modules directory)

## Requirements

- Rust toolchain (for building initramfs-rust)
- Kernel modules installed in `/lib/modules/<version>/`
- zstd compression tool
- Standard Linux utilities (cpio, find, etc.)

## Building initramfs-rust

```bash
cd H:\rustos\reconstruction\initramfs-rust\rust_faithful
cargo build --release --bin initramfs-gen
```

## Troubleshooting

### Kernel modules not found

Ensure kernel modules are installed:
```bash
ls /lib/modules/$(uname -r)/
```

### initramfs-gen not found

Build it first:
```bash
cd H:\rustos\reconstruction\initramfs-rust\rust_faithful
cargo build --release --bin initramfs-gen
```

### Initramfs too small

If the generated initramfs is less than 1MB, it may be incomplete. Check:
1. Kernel modules directory exists and has modules
2. Firmware directories exist
3. Required binaries are in PATH

### Module loading failures

Check the initramfs contents:
```bash
# Using initramfs-list (if built)
./target/release/initramfs-list dist/initramfs/initramfs-linux.img

# Or manually extract
mkdir -p /tmp/initramfs && cd /tmp/initramfs
zstd -d < /path/to/initramfs-linux.img | cpio -idmv
```

## License

BSD-2-Clause - Same as RUSTOS project.