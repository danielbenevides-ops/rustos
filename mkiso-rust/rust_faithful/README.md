# rustos-mkiso

RUSTOS ISO image builder - Creates bootable ISO images for RUSTOS with:

- **Rust kernel** (from `/h/rustos/kernel/rust/`)
- **runit init system** (no systemd)
- **Base packages** (xbps, coreutils, busybox, etc. from Void Linux repositories)
- **Desktop environment** (niri, waybar, foot, wlroots, pipewire, wireplumber)
- **yamiwall animated wallpaper** (from `/h/rustos/userspace/desktop-rice/yamiwall_port/`)
- **GRUB2 bootloader** with BIOS and UEFI support
- **SquashFS root filesystem** with Zstd compression
- **Reproducible builds** (SOURCE_DATE_EPOCH support)

## Profiles

| Profile | Description | Packages |
|---------|-------------|----------|
| `base` | Minimal RUSTOS system with runit | ~20 packages |
| `desktop` | Full desktop with niri/waybar/foot/yamiwall | ~70 packages |
| `dev` | Desktop + development tools (rust, cargo, gcc, etc.) | ~100 packages |

## Requirements

- Rust 1.70+
- xbps tools (`xbps-install`, `xbps-rindex`)
- GRUB tools (`grub-mkrescue`, `grub-mkimage`)
- `mksquashfs` (squashfs-tools)
- `xorriso`
- `zstd`
- `gpg` (for signing)
- QEMU (for testing)

On Void Linux:
```bash
xbps-install -S rust cargo xbps squashfs-tools grub xorriso zstd gpg qemu
```

On other distros, install equivalent packages.

## Building

```bash
# Build default (desktop) profile
cargo build --release
./target/release/rustos-mkiso

# Build specific profile
./target/release/rustos-mkiso --profile base
./target/release/rustos-mkiso --profile desktop
./target/release/rustos-mkiso --profile dev

# Custom output directory
./target/release/rustos-mkiso --output-dir /path/to/output

# Extra packages
./target/release/rustos-mkiso --extra-packages firefox vim

# Kernel parameters
./target/release/rustos-mkiso --kernel-params "quiet splash"

# Verbose output
./target/release/rustos-mkiso --verbose

# Dry run (don't create ISO)
./target/release/rustos-mkiso --dry-run

# Reproducible build with specific timestamp
SOURCE_DATE_EPOCH=1700000000 ./target/release/rustos-mkiso
```

## Configuration

The tool uses `rustos-mkiso.toml` for configuration. Generate a default config:

```bash
./target/release/rustos-mkiso generate-config --output rustos-mkiso.toml
```

Key configuration options:

```toml
[global]
arch = "x86_64"
default_profile = "desktop"
output_dir = "."
temp_dir = "/tmp/rustos-mkiso"
jobs = 0  # 0 = auto
verbose = false
dry_run = false
keep_temp = false
source_date_epoch = 0  # 0 = current time

# Paths to RUSTOS components
kernel_path = "/h/rustos/kernel/rust"
initramfs_path = "/h/rustos/initramfs-rust"
yamiwall_path = "/h/rustos/userspace/desktop-rice/yamiwall_port"
desktop_config_path = "/h/rustos/userspace/desktop-rice/.config"

[[global.repositories]]
url = "https://repo-default.voidlinux.org/current"
name = "void-repo"
enabled = true
signed = true
```

## Commands

```bash
# Build ISO (default command)
rustos-mkiso [--profile NAME] [OPTIONS]

# List available profiles
rustos-mkiso list-profiles

# Show profile details
rustos-mkiso show-profile desktop

# Validate configuration
rustos-mkiso validate

# Generate default configuration file
rustos-mkiso generate-config --output rustos-mkiso.toml

# Clean temporary files
rustos-mkiso clean [--temp-dir DIR]

# Verify ISO image
rustos-mkiso verify rustos-live-x86_64-20240101.iso
```

## Output

The tool creates:
- `rustos-live-<arch>-<date>.iso` - Hybrid ISO9660+UDF image
- `SHA256SUMS` / `SHA512SUMS` - Checksum files
- `rustos-live-<arch>-<date>.iso.asc` - GPG signature (if gpg_key configured)

## Boot Support

- **BIOS**: GRUB2 i386-pc with El Torito boot
- **UEFI**: GRUB2 x86_64-efi with EFI system partition
- **Hybrid**: Single ISO works for both BIOS and UEFI

## Testing in QEMU

```bash
# BIOS boot
qemu-system-x86_64 -cdrom rustos-live-x86_64-20240101.iso -m 2G

# UEFI boot (requires OVMF)
qemu-system-x86_64 -bios /usr/share/OVMF/OVMF_CODE.fd \
    -cdrom rustos-live-x86_64-20240101.iso -m 2G
```

## Reproducible Builds

Set `SOURCE_DATE_EPOCH` environment variable or configure in `rustos-mkiso.toml`:

```bash
export SOURCE_DATE_EPOCH=1700000000
rustos-mkiso --profile desktop
```

This ensures:
- SquashFS timestamps are deterministic
- ISO9660 timestamps are deterministic
- CPIO archive timestamps are deterministic
- GPG signatures are deterministic (with fixed key)

## Architecture

Based on void-mklive/mkiso from Void Linux, reconstructed in pure Rust.

Key modules:
- `src/main.rs` - Entry point
- `src/lib.rs` - Main library
- `src/config.rs` - Configuration structures
- `src/cli.rs` - Command-line interface
- `src/profile.rs` - Package profiles (base, desktop, dev)
- `src/rootfs.rs` - Rootfs assembly with xbps
- `src/boot.rs` - GRUB/UEFI setup and initramfs generation
- `src/iso.rs` - SquashFS and ISO creation
- `src/commands/` - Command implementations
- `src/util.rs` - Utility functions
- `src/error.rs` - Error types

## License

BSD-2-Clause