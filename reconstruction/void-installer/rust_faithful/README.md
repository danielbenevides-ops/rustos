# Void Linux Native Installer

A modern, Rust-native installer for Void Linux with TUI and CLI interfaces, supporting advanced features like encryption, Btrfs/ZFS, RAID/LVM, and network boot.

## Features

### Core Installation
- **TUI Interface** - Full keyboard navigation (vim keys), multi-language support, progress bars
- **CLI Interface** - Scriptable, unattended installation support
- **Modular Architecture** - Trait-based steps with dependency resolution
- **Rollback Support** - Automatic checkpoints with full rollback on failure
- **Dry-run Mode** - Preview all operations without making changes
- **Comprehensive Logging** - File + syslog with structured output
- **Reproducible Config** - Export installation config for future use

### Installation Steps
1. **Keyboard/Layout Selection** - Full keymap support with variants
2. **Network Configuration** - DHCP, static, wireless with wpa_supplicant
3. **Disk Partitioning** - Native partitioning with cfdisk integration
4. **Filesystem Selection** - ext4, btrfs, xfs, f2fs, ZFS (experimental)
5. **Encryption** - LUKS2 with Argon2id key derivation
6. **Bootloader** - GRUB2 (BIOS/UEFI), systemd-boot, rEFInd, Limine
7. **User Accounts** - Root lock/password, regular users with sudo
8. **System Config** - Hostname, timezone, locale, services, kernel params
9. **Package Selection** - Profiles (minimal/base/desktop/server/dev) + custom
10. **Confirmation Summary** - Review before committing

### Advanced Features
- **Encrypted Root** - Full LUKS2 encryption with Argon2id
- **Btrfs Subvolumes** - @, @home, @snapshots, @var_log, @var_cache, @var_tmp, @srv, @opt, @tmp
- **ZFS Root** - Experimental ZFS support with dataset configuration
- **RAID/LVM** - mdadm RAID (0/1/5/6/10) and LVM2
- **Network Install** - Netboot via PXE/iPXE/HTTP
- **Unattended Install** - Full configuration file support

## Architecture

```
installer-core/     # Core installation logic, traits, types
installer-tui/      # Ratatui-based TUI frontend
installer-cli/      # CLI frontend with dialoguer
installer-netboot/  # PXE/HTTP/TFTP/DHCP netboot server
```

### Core Traits
```rust
trait InstallStep {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn dependencies(&self) -> Vec<&str>;
    async fn validate(&self, ctx: &mut StepContext) -> Result<()>;
    async fn execute(&self, ctx: &mut StepContext) -> Result<StepResult>;
    async fn rollback(&self, ctx: &mut StepContext) -> Result<()>;
}
```

## Building

```bash
# Build all components
cargo build --release --workspace

# Build with specific features
cargo build --release --features "tui,encryption,btrfs,lvm,raid"

# Build individual components
cargo build --release -p installer-cli
cargo build --release -p installer-tui
cargo build --release -p installer-netboot
```

## Usage

### Interactive TUI (Recommended)
```bash
# Run as root
sudo ./installer-tui

# Or with custom config
sudo ./installer-tui --config my-config.toml
```

### CLI Mode
```bash
# Interactive CLI
sudo ./installer-cli install

# Unattended from config
sudo ./installer-cli unattended --config config.toml

# Generate example config
./installer-cli generate-config --output config.toml --format toml

# Validate config
./installer-cli validate-config --config config.toml

# List disks
./installer-cli list-disks
```

### Netboot Server
```bash
# Generate netboot artifacts
./installer-netboot generate \
    --kernel /boot/vmlinuz \
    --initramfs /boot/initramfs.img \
    --installer ./installer-tui \
    --output ./netboot

# Generate PXE config
./installer-netboot pxe-config \
    --kernel /boot/vmlinuz \
    --initramfs /boot/initramfs.img \
    --output ./pxe

# Start netboot server (HTTP + TFTP + DHCP)
sudo ./installer-netboot serve \
    --bind 0.0.0.0 \
    --port 8080 \
    --dhcp \
    --dhcp-start 192.168.1.100 \
    --dhcp-end 192.168.1.200
```

## Configuration

See `example-config.toml` for a complete configuration reference.

### Minimal Config
```toml
[disk]
device = "/dev/sda"

[filesystem]
root_fs = "ext4"

[packages]
profile = "base"

[system]
hostname = "voidlinux"
timezone = "UTC"
locale = "en_US.UTF-8"
keymap = "us"
```

### Encrypted Root with Btrfs
```toml
[disk]
device = "/dev/nvme0n1"

[[disk.partitions]]
name = "boot"
role = "efi_system"
size = { fixed = 536870912 }
filesystem = "fat32"
mountpoint = "/boot/efi"
flags = ["esp", "boot"]

[[disk.partitions]]
name = "root"
role = "root"
size = { remaining = true }
filesystem = "btrfs"
mountpoint = "/"
encryption = true

[filesystem]
root_fs = "btrfs"
[filesystem.btrfs_subvolumes]
create_default = true

[encryption]
type = "luks2"
algorithm = "aes"
key_size = 256
hash = "sha256"
argon2 = { variant = "argon2id", memory_kib = 1048576, iterations = 4, parallelism = 4 }
```

## Supported Languages

- English (en) - Default
- Spanish (es)
- French (fr)
- German (de)
- Portuguese (pt)
- Russian (ru)
- Chinese (zh)
- Japanese (ja)
- Korean (ko)
- Italian (it)
- Dutch (nl)
- Polish (pl)
- Turkish (tr)
- Arabic (ar)
- Hebrew (he)

## Keyboard Navigation (TUI)

| Key | Action |
|-----|--------|
| `j` / `↓` | Down |
| `k` / `↑` | Up |
| `h` / `←` | Left |
| `l` / `→` | Right |
| `Space` / `Enter` | Select/Toggle |
| `Tab` / `Ctrl+j` | Next field |
| `Shift+Tab` / `Ctrl+k` | Previous field |
| `Ctrl+Tab` / `Ctrl+n` | Next tab |
| `Ctrl+Shift+Tab` / `Ctrl+p` | Previous tab |
| `Esc` / `q` | Cancel/Back |
| `?` / `F1` | Help |
| `Ctrl+l` | Toggle logs |
| `F12` | Debug info |
| `Ctrl+I` | Start installation |

## Requirements

### Build Dependencies
- Rust 1.75+
- `libudev-dev`, `libssl-dev`, `pkg-config` (Linux)

### Runtime Dependencies
- `xbps-install`, `xbps-query` (Void package manager)
- `cryptsetup` (for LUKS encryption)
- `grub` / `systemd-boot` / `refind` / `limine` (bootloaders)
- `btrfs-progs` (for Btrfs)
- `zfsutils-linux` (for ZFS)
- `mdadm` (for RAID)
- `lvm2` (for LVM)
- `dhcpcd` / `NetworkManager` (network)
- `chrony` (NTP)

## Testing

```bash
# Run unit tests
cargo test --workspace

# Run integration tests (requires root)
cargo test --workspace -- --ignored

# Test specific component
cargo test -p installer-core
```

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests: `cargo test --workspace`
5. Submit a PR

## License

BSD-2-Clause - See LICENSE file for details.

## Credits

- Void Linux team for the distribution
- ratatui/crossterm for TUI framework
- All Rust crate authors