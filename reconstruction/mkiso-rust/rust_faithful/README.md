# mkiso-rust

Faithful Rust reconstruction of `mkiso.sh` from [void-linux/void-mklive](https://github.com/void-linux/void-mklive).

## Features

- **Full mkiso.sh compatibility**: Parses package lists, resolves dependencies, creates rootfs, configures bootloader, generates initramfs, creates ISO9660+UDF hybrid images
- **Rust advantages**: Parallel package installation, memory-safe filesystem operations, better error handling, progress reporting, cross-platform build
- **Configuration**: TOML-based profiles (base, base-minimal, lxde, xfce, etc.) with package overrides, custom kernel params, custom overlays
- **Output**: ISO image (.iso), SHA256SUMS, SHA512SUMS, GPG signatures
- **Boot support**: BIOS (GRUB2) + UEFI (GRUB2-EFI) with secure boot option

## Requirements

- Rust 1.70+
- xbps-install, xbps-dgraph, xbps-rindex (Rust reconstructions)
- grub-mkrescue, grub-mkimage
- mksquashfs (squashfs-tools)
- xorriso
- gpg (for signing)
- zstd (for compression)

## Building

```bash
cargo build --release
```

## Installation

```bash
cargo install --path .
```

## Usage

```bash
# Build default profile (base)
mkiso

# Build specific profile
mkiso --profile base-minimal
mkiso --profile lxde
mkiso --profile xfce

# Custom architecture
mkiso --arch aarch64 --profile base

# Custom output directory
mkiso --output-dir /path/to/output

# Additional packages
mkiso --extra-packages firefox vim

# Custom kernel parameters
mkiso --kernel-params "quiet splash"

# Custom repositories
mkiso --repository https://myrepo.example.com/current --repo-name myrepo

# Dry run (validate only)
mkiso --dry-run

# Verbose output
mkiso --verbose

# Sign ISO
mkiso --gpg-key YOUR_KEY_ID

# Use custom config file
mkiso --config /path/to/mkiso.toml
```

### Subcommands

```bash
# List available profiles
mkiso list-profiles

# Show profile details
mkiso show-profile base

# Validate configuration
mkiso validate

# Generate default configuration file
mkiso generate-config --output mkiso.toml

# Clean temporary files
mkiso clean

# Verify ISO image
mkiso verify void-base-x86_64-20240101.iso
```

## Configuration

The configuration is stored in `mkiso.toml` with the following structure:

```toml
[global]
arch = "x86_64"
default_profile = "base"
repositories = [
    { url = "https://repo-default.voidlinux.org/current", name = "void-repo", enabled = true, signed = true }
]
output_dir = "."
temp_dir = "/tmp/mkiso"
jobs = 4
verbose = false

[profiles.base]
description = "Base Void Linux system"
packages = ["base-system", "bash", "linux", "grub", "dracut"]
kernel = "linux"
kernel_params = ["quiet"]
# ... more options
```

See `mkiso.toml` for complete configuration reference.

## Profiles

Built-in profiles:

- **base**: Base Void Linux system with networking, SSH, and essential tools
- **base-minimal**: Minimal system with only core packages
- **lxde**: LXDE desktop environment
- **xfce**: XFCE desktop environment

Custom profiles can be added to the configuration file.

## Architecture Support

- x86_64
- x86_64-musl
- aarch64
- armv7
- armv6
- i686
- riscv64

## Output Files

- `void-<profile>-<arch>-<date>.iso` - Hybrid ISO9660+UDF image
- `void-<profile>-<arch>-<date>.iso.sha256` - SHA256 checksum
- `void-<profile>-<arch>-<date>.iso.sha512` - SHA512 checksum
- `void-<profile>-<arch>-<date>.iso.asc` - GPG signature (if signed)
- `SHA256SUMS` - Combined SHA256 checksums
- `SHA512SUMS` - Combined SHA512 checksums

## Development

### Project Structure

```
src/
├── main.rs              # Entry point
├── lib.rs               # Library root
├── cli.rs               # Command-line interface
├── config.rs            # Configuration (TOML)
├── error.rs             # Error types
├── util.rs              # Utility functions
├── xbps.rs              # XBPS FFI bindings
└── commands/
    ├── mod.rs           # Command dispatcher
    ├── build.rs         # ISO build logic
    ├── list_profiles.rs
    ├── show_profile.rs
    ├── validate.rs
    ├── generate_config.rs
    ├── clean.rs
    └── verify.rs
```

### Adding a New Profile

1. Add profile to `mkiso.toml` under `[profiles.<name>]`
2. Run `mkiso list-profiles` to verify
3. Build with `mkiso --profile <name>`

### Testing

```bash
# Run tests
cargo test

# Build with debug symbols
cargo build

# Run with debug logging
RUST_LOG=debug mkiso --dry-run --verbose
```

## License

BSD-2-Clause (matching Void Linux)

## Credits

Based on `mkiso.sh` from [void-linux/void-mklive](https://github.com/void-linux/void-mklive).
Part of the [RustOS](https://github.com/rustos/rustos) project.