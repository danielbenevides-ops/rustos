# mkiso Profile Authoring Guide

## Overview

RUSTOS uses **mkiso-rust** for building bootable ISO images. Profiles define the composition, packages, and configuration of each ISO variant. This guide covers creating custom profiles for different use cases.

## Profile Structure

Profiles are stored in `/etc/mkiso.d/` (system) or `~/.config/mkiso/` (user). Each profile is a directory containing:

```
myprofile/
├── profile.toml          # Main configuration
├── packages/             # Package lists
│   ├── base.pkgs         # Base system packages
│   ├── desktop.pkgs      # Desktop packages
│   └── extra.pkgs        # Additional packages
├── overlays/             # Filesystem overlays
│   ├── etc/              # /etc files
│   ├── usr/              # /usr files
│   └── boot/             # Boot files
├── scripts/              # Build hooks
│   ├── pre-build.sh      # Run before package install
│   ├── post-build.sh     # Run after package install
│   └── cleanup.sh        # Run before ISO creation
└── branding/             # Visual branding
    ├── background.png    # GRUB/boot splash
    ├── logo.png          # Installer logo
    └── theme/            # GTK/Qt theme
```

## profile.toml Reference

```toml
# myprofile/profile.toml

[profile]
name = "myprofile"
version = "1.0.0"
description = "Custom RUSTOS profile for development workstations"
author = "Your Name <you@example.com>"
arch = "x86_64"  # or aarch64, riscv64

[build]
# Output settings
output_dir = "/var/cache/mkiso/output"
iso_name = "rustos-{profile}-{version}-{arch}.iso"
compression = "zstd"  # zstd, gzip, xz, none
compression_level = 3

# Build options
parallel_jobs = 0  # 0 = auto (CPU count)
clean_workdir = true
keep_workdir = false  # Keep for debugging

# Signing
sign_iso = false
sign_key = "/etc/mkiso/keys/signing.key"

[repositories]
# Repository configuration (inherits from host /etc/xbps.d/)
# Additional repos for this profile
extra_repos = [
    "https://pkg.rustos.org/current/main",
    "https://pkg.rustos.org/current/extra",
    "https://pkg.rustos.org/current/rust"
]
# Local repo for profile-specific packages
local_repo = "/var/cache/mkiso/local-repo"

[packages]
# Package list files (relative to profile dir)
lists = [
    "packages/base.pkgs",
    "packages/desktop.pkgs",
    "packages/extra.pkgs"
]
# Packages to exclude (even if in lists)
exclude = [
    "libreoffice",  # Too large for minimal ISO
]
# Packages to install in chroot but not in final ISO
build_only = [
    "rust", "cargo", "llvm", "clang"
]

[kernel]
# Kernel package name
package = "rustos-kernel"
# Kernel command line parameters
cmdline = "quiet splash mitigations=auto rd.udev.log_level=3"
# Initramfs configuration
initramfs = "hostonly"  # hostonly, full, fallback
# Microcode
intel_ucode = true
amd_ucode = true

[bootloader]
# Bootloader configuration
type = "grub"  # grub, systemd-boot, limine
efi = true
bios = true
secure_boot = true
# GRUB theme
theme = "branding/theme/grub-theme.txt"
# Timeout
timeout = 5
# Default entry
default_entry = "RUSTOS"

[filesystem]
# Root filesystem type for installed system
root_fs = "ext4"  # ext4, btrfs, xfs, f2fs
# Filesystem options
fs_options = "defaults,noatime,discard"
# Partition layout (for installer)
partition_scheme = "auto"  # auto, gpt-efi, gpt-bios, mbr

[services]
# Services to enable by default (runit)
enabled = [
    "NetworkManager",
    "dbus",
    "polkitd",
    "seatd",
    "chronyd",
    "sshd",
    "docker",
    "wireplumber",
    "bluetoothd",
    "acpid",
    "tlp"
]
# Services to disable
disabled = [
    "dhcpcd",  # Using NetworkManager
    "getty@tty1"  # Using display manager
]

[users]
# Default user configuration
default_user = "rustos"
default_groups = [
    "wheel", "video", "audio", "input",
    "render", "kvm", "docker", "flatpak"
]
# Auto-login (for live ISO)
auto_login = true
auto_login_user = "rustos"

[desktop]
# Desktop environment
environment = "niri"  # niri, kde, gnome, sway, hyprland, none
# Display manager
display_manager = "greetd"  # greetd, sddm, gdm, lightdm, none
# Greeter (for greetd)
greeter = "tuigreet"
# Wayland compositor config
compositor_config = "overlays/etc/niri/config.kdl"

[localization]
# Default locale
locale = "en_US.UTF-8"
# Keymap
keymap = "us"
# Timezone
timezone = "UTC"
# Available locales (generated in ISO)
locales = [
    "en_US.UTF-8",
    "pt_BR.UTF-8",
    "es_ES.UTF-8",
    "fr_FR.UTF-8",
    "de_DE.UTF-8",
    "ja_JP.UTF-8",
    "zh_CN.UTF-8"
]

[installer]
# Installer configuration (for graphical installer)
enabled = true
type = "calamares"  # calamares, rustos-installer
modules = [
    "welcome", "locale", "keyboard", "partition",
    "user", "summary", "install", "finished"
]
# Custom installer config
config_file = "overlays/etc/calamares/settings.conf"

[branding]
# Visual branding
distro_name = "RUSTOS"
distro_version = "1.0"
distro_codename = "Ferrum"
background = "branding/background.png"
logo = "branding/logo.png"
colors = {
    primary = "#0078D4"
    secondary = "#005A9E"
    background = "#1E1E1E"
    text = "#FFFFFF"
}
```

## Package List Files

Package lists are simple text files, one package per line:

```text
# packages/base.pkgs
# Base system (required)
base-system
rustos-kernel
linux-firmware
glibc
musl
busybox
coreutils
findutils
grep
sed
gawk
bash
vim
xbps
runit
udev
dhcpcd
NetworkManager
chrony
openssh
sudo
ca-certificates
curl
wget
git
zstd
xz
bzip2
gzip
tar
cpio
pciutils
usbutils
lsblk
parted
cryptsetup
lvm2
mdadm
btrfs-progs
xfsprogs
dosfstools
e2fsprogs
f2fs-tools
```

```text
# packages/desktop.pkgs
# Desktop environment
niri
waybar
yamiwall
foot
alacritty
fuzzel
mako
swaylock-effects
grim
slurp
wl-clipboard
xdg-desktop-portal
xdg-desktop-portal-wlr
polkit-kde-agent
kde-gtk-config
qt6ct
nwg-look
gtk3
gtk4
adwaita-icon-theme
jetbrains-mono-nerd-font
noto-fonts
noto-fonts-emoji
pipewire
wireplumber
pipewire-pulse
alsa-utils
pavucontrol
blueman
network-manager-applet
firefox
thunar
thunar-archive-plugin
thunar-media-tags-plugin
tumbler
ffmpegthumbnailer
file-roller
gvfs
gvfs-mtp
gvfs-smb
```

```text
# packages/extra.pkgs
# Additional tools
neovim
helix
vscode
lapce
zsh
starship
btop
htop
iotop
iftop
nethogs
ncdu
duf
dust
eza
fd
ripgrep
bat
delta
procs
sd
zoxide
fzf
jq
yq
httpie
curl
wget
rsync
borg
restic
timeshift
snapper
btrfs-assistant
flatpak
podman
docker
distrobox
virt-manager
qemu
libvirt
```

## Overlays

Overlays are filesystem trees that get merged into the ISO root and installed system:

```
overlays/
├── etc/
│   ├── hostname
│   ├── rc.conf
│   ├── default/
│   │   └── libc-locales
│   ├── xbps.d/
│   │   └── rustos.conf
│   ├── niri/
│   │   └── config.kdl
│   ├── waybar/
│   │   ├── config
│   │   └── style.css
│   ├── yamiwall/
│   │   └── config.toml
│   ├── greetd/
│   │   └── config.toml
│   ├── tuigreet/
│   │   └── config.toml
│   ├── NetworkManager/
│   │   └── NetworkManager.conf
│   ├── chrony/
│   │   └── chrony.conf
│   ├── ssh/
│   │   └── sshd_config
│   ├── sudoers.d/
│   │   └── wheel
│   ├── profile.d/
│   │   └── rustos.sh
│   └── mkinitcpio.conf
├── usr/
│   ├── share/
│   │   ├── backgrounds/
│   │   │   └── rustos-default.png
│   │   ├── themes/
│   │   │   └── RUSTOS/
│   │   └── icons/
│   │       └── RUSTOS/
│   └── lib/
│       └── rustos/
│           └── hooks/
└── boot/
    └── grub/
        └── themes/
            └── rustos/
                ├── theme.txt
                └── assets/
```

## Build Hooks

Hooks are shell scripts run at different build stages:

### pre-build.sh
Runs before package installation. Use for:
- Modifying repository configuration
- Adding custom keys
- Pre-seeding packages

```bash
#!/bin/sh
# myprofile/scripts/pre-build.sh
set -e

echo "Running pre-build hook..."

# Add custom repository key
mkdir -p /etc/xbps.d/keys
cp /path/to/custom.pub /etc/xbps.d/keys/

# Update repository config
cat > /etc/xbps.d/custom.conf << EOF
repository=https://custom.repo.org/current
signed-by=/etc/xbps.d/keys/custom.pub
EOF
```

### post-build.sh
Runs after package installation but before ISO creation. Use for:
- Configuring services
- Setting up users
- Generating initramfs
- Compiling schemas

```bash
#!/bin/sh
# myprofile/scripts/post-build.sh
set -e

echo "Running post-build hook..."

# Enable services
for svc in NetworkManager dbus polkitd seatd chronyd sshd docker wireplumber bluetoothd acpid tlp; do
    ln -sf /etc/sv/$svc /var/service/
done

# Create default user
useradd -m -G wheel,video,audio,input,render,kvm,docker,flatpak -s /bin/bash rustos
echo "rustos:rustos" | chpasswd

# Configure sudo
echo "%wheel ALL=(ALL:ALL) ALL" > /etc/sudoers.d/wheel

# Generate initramfs
rustos-mkinitcpio

# Update bootloader
rustos-boot-update

# Compile GSettings schemas
glib-compile-schemas /usr/share/glib-2.0/schemas/

# Update font cache
fc-cache -f

# Update icon cache
gtk-update-icon-cache -f /usr/share/icons/hicolor

# Update desktop database
update-desktop-database /usr/share/applications
```

### cleanup.sh
Runs before ISO creation. Use for:
- Removing build-only packages
- Cleaning cache
- Removing sensitive files

```bash
#!/bin/sh
# myprofile/scripts/cleanup.sh
set -e

echo "Running cleanup hook..."

# Remove build-only packages
xbps-remove -y rust cargo llvm clang

# Clean package cache
xbps-remove -O

# Remove temporary files
rm -rf /tmp/* /var/tmp/*

# Remove SSH host keys (regenerated on first boot)
rm -f /etc/ssh/ssh_host_*

# Remove machine-id (regenerated on first boot)
rm -f /etc/machine-id
touch /etc/machine-id

# Clean logs
find /var/log -type f -name "*.log" -delete
find /var/log -type f -name "*.gz" -delete
```

## Building a Profile

```bash
# Build with default settings
mkiso -p myprofile

# Build with custom output
mkiso -p myprofile -o /path/to/output

# Build with custom work directory
mkiso -p myprofile -w /path/to/work

# Build only specific stages
mkiso -p myprofile --stage packages
mkiso -p myprofile --stage iso

# Verbose output
mkiso -p myprofile -v

# Dry run (show what would be done)
mkiso -p myprofile --dry-run
```

## Profile Inheritance

Profiles can inherit from a base profile:

```toml
# myprofile/profile.toml
[profile]
name = "myprofile"
inherits = "desktop"  # Base profile name

[packages]
# Additional packages on top of base
lists = [
    "packages/extra.pkgs"
]
```

## Testing Profiles

```bash
# Test in QEMU
mkiso -p myprofile --test

# Test with specific QEMU options
mkiso -p myprofile --test --qemu-args "-m 4G -smp 4 -enable-kvm"

# Boot ISO directly
qemu-system-x86_64 -cdrom output/rustos-myprofile-1.0.0-x86_64.iso -m 4G -enable-kvm
```

## Distributing Profiles

### As Package

Create an xbps package containing the profile:

```bash
# Profile package template
pkgname=rustos-profile-myprofile
version=1.0.0
revision=1
build_style=meta
depends="rustos-profiles"
```

Install profile package:
```bash
xbps-install -S rustos-profile-myprofile
mkiso -p myprofile
```

### As Repository

Add profile directory to a repository and install via xbps.

## Common Patterns

### Minimal Server Profile

```toml
[profile]
name = "server"
description = "Minimal server installation"

[packages]
lists = ["packages/base.pkgs"]

[services]
enabled = ["NetworkManager", "chronyd", "sshd", "docker"]
disabled = ["dhcpcd", "getty@tty1"]

[desktop]
environment = "none"
display_manager = "none"
auto_login = false

[installer]
enabled = false
```

### Developer Workstation

```toml
[profile]
name = "dev"
description = "Full development environment"

[packages]
lists = [
    "packages/base.pkgs",
    "packages/desktop.pkgs",
    "packages/dev.pkgs"
]

[packages.dev.pkgs]
# Development tools
rust
cargo
rust-analyzer
clang
llvm
cmake
meson
ninja
git
github-cli
docker
podman
distrobox
virt-manager
vscode
helix
neovim
zsh
tmux
direnv
```

### Live ISO with Persistence

```toml
[profile]
name = "live"
description = "Live ISO with persistence support"

[build]
iso_name = "rustos-live-{version}-{arch}.iso"

[bootloader]
cmdline = "quiet splash persistent"

[filesystem]
root_fs = "overlay"  # Overlayfs for persistence
```

## Troubleshooting

### Build Fails with Missing Package

```bash
# Check package exists in repos
xbps-query -Rs pkgname

# Add missing repo to profile.toml
extra_repos = ["https://repo.example.com/current"]
```

### ISO Too Large

```bash
# Exclude large packages
exclude = ["libreoffice", "texlive", "android-sdk"]

# Use higher compression
compression = "zstd"
compression_level = 19
```

### Boot Issues

```bash
# Check kernel cmdline
cmdline = "loglevel=7 debug ignore_loglevel"

# Add kernel modules
[kernel]
initramfs = "full"
```

### Service Not Starting

```bash
# Check service exists
ls /etc/sv/myservice

# Check run script
cat /etc/sv/myservice/run

# Debug in post-build.sh
/etc/sv/myservice/run
```

## Best Practices

1. **Version your profiles** - Use semantic versioning in profile.toml
2. **Test in VM first** - Use `--test` flag before burning ISO
3. **Keep profiles modular** - Use inheritance for variants
4. **Document customizations** - Comment overlay files and hooks
5. **Use local repos** - For profile-specific packages
6. **Sign your ISOs** - Enable `sign_iso = true` for distribution
7. **Automate builds** - CI/CD pipeline for regular ISO builds

## Examples

See `/usr/share/mkiso/profiles/` for built-in profiles:
- `base` - Minimal CLI system
- `desktop` - Full desktop (niri)
- `kde` - KDE Plasma desktop
- `gnome` - GNOME desktop
- `server` - Server installation
- `dev` - Development workstation
- `live` - Live ISO

## See Also

- mkiso(1) - ISO builder command
- rustos-installer(1) - Graphical installer
- xbps.d(5) - Repository configuration
- template(5) - Package template format

---

*Last Updated: 2026-12-08*
*Version: 1.0*