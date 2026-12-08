# Frequently Asked Questions (FAQ)

## General

### What is RUSTOS?
RUSTOS is a rolling-release Linux distribution based on Void Linux, featuring:
- **xbps** package manager (fast, secure, signed packages)
- **runit** init system (simple, reliable, parallel startup)
- **Hardened kernel** with Rust-for-Linux support
- **Wayland-first** desktop (niri compositor)
- **Musl libc** with glibc compatibility layer
- **Pure Rust** reimplementation of core userspace tools

### Is RUSTOS a fork of Void Linux?
RUSTOS is **derived from** Void Linux. We use Void's xbps package format, runit init, and repository structure. We add:
- Custom hardened kernel (rustos-kernel)
- Rust reimplementations of xbps tools, runit, udev, dhcpcd
- Curated desktop environment (niri, waybar, yamiwall)
- Additional repositories (main, extra, rust)
- ISO builder with Secure Boot support

### What architectures are supported?
- **x86_64** (primary, fully supported)
- **aarch64** (experimental, Raspberry Pi 4/5, generic ARM64)
- **riscv64** (experimental)

### Is RUSTOS stable enough for daily use?
Yes, for experienced Linux users. It's a rolling release, so:
- Update weekly: `xbps-install -Su`
- Read `rustos-news` before major updates
- Keep a backup kernel (automatic in GRUB)
- Use Btrfs/ZFS snapshots for easy rollback

### How often are updates released?
- **Core packages**: Daily (synced from Void Linux)
- **Kernel**: Weekly (custom hardened builds)
- **Security patches**: Immediately (from Void)
- **RUSTOS-specific**: As needed (desktop, tools, kernel)

### Where can I get help?
- **Handbook**: docs.rustos.org (this documentation)
- **Matrix**: #rustos:matrix.org
- **Discord**: discord.gg/rustos
- **Reddit**: r/rustos
- **GitHub Issues**: github.com/rustos/rustos/issues
- **IRC**: #rustos on Libera.Chat

---

## Installation

### How do I verify the ISO?
```bash
# Download checksums
curl -O https://pkg.rustos.org/current/iso/sha256sums.txt
curl -O https://pkg.rustos.org/current/iso/sha256sums.txt.sig

# Verify signature (requires RUSTOS public key)
gpg --verify sha256sums.txt.sig sha256sums.txt

# Check ISO
sha256sum -c sha256sums.txt
```

### Can I dual-boot with Windows?
Yes. See [Dual-Boot Guide](migrations/dual-boot-guide.md).
- Install Windows first (easier)
- Disable Fast Startup: `powercfg /h off`
- Disable BitLocker or decrypt drive
- RUSTOS installer detects Windows automatically

### My WiFi doesn't work during install
- Use Ethernet for installation
- Or: `iwctl` → `station wlan0 connect "SSID"` → enter password
- Install `linux-firmware` if missing: `xbps-install -S linux-firmware`

### "No bootable device" after install
Boot live ISO, chroot, reinstall GRUB:
```bash
mount /dev/nvme0n1p2 /mnt        # root partition
mount /dev/nvme0n1p1 /mnt/boot/efi  # EFI partition
for d in dev proc sys run; do mount --rbind /$d /mnt/$d; done
xchroot /mnt
grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=RUSTOS
grub-mkconfig -o /boot/grub/grub.cfg
exit
reboot
```

### Can I install on ZFS/Btrfs?
Yes. Installer supports:
- **Btrfs**: Native, with snapshots (timeshift, snapper)
- **ZFS**: Via zfs-dkms, root on ZFS supported
- **ext4/xfs**: Default, well-tested

---

## Package Management (xbps)

### How do I update the system?
```bash
xbps-install -Su
# Always run -S (sync) with -u (upgrade)
```

### Package not found?
```bash
# Update repo index first
xbps-install -S

# Search with partial name
xbps-query -Rs partial-name

# Check void-packages (AUR equivalent)
rustos-pkg search name

# Check alternative names (e.g., apache2 → apache)
```

### How do I hold a package (prevent updates)?
```bash
# Method 1: hold.conf
echo "pkgname" >> /etc/xbps.d/hold.conf

# Method 2: ignorepkg in repo conf
# /etc/xbps.d/custom.conf
repository=https://repo.example.com/current
ignorepkg=pkgname
```

### How do I install a local .xbps file?
```bash
xbps-install ./package-1.0.0_1.xbps
# Or from local repo:
xbps-rindex -a /path/to/repo/*.xbps
echo "repository=file:///path/to/repo" > /etc/xbps.d/local.conf
xbps-install -S
xbps-install package
```

### "Transaction lock held" error
```bash
# Check if xbps is running
ps aux | grep xbps

# If not, remove stale lock
rm /var/db/xbps/lock
```

### "Signature verification failed"
```bash
# Refresh keys
xbps-install -S

# If persists, remove and re-fetch
rm -rf /var/db/xbps/keys/*
xbps-install -S
```

### How do I clean package cache?
```bash
# Clean old versions (keep current)
xbps-remove -O

# Clean ALL cache
xbps-remove -OO

# Manual
rm -rf /var/cache/xbps/*
```

### How do I find which package owns a file?
```bash
xbps-query -o /path/to/file
```

### How do I list files in a package?
```bash
# Installed package
xbps-query -f pkgname

# Remote package (not installed)
xbps-query -Rf pkgname
```

---

## Service Management (runit)

### How do I enable a service?
```bash
ln -s /etc/sv/servicename /var/service/
# Service starts immediately
```

### How do I disable a service?
```bash
rm /var/service/servicename
# Service stops immediately
```

### How do I check service status?
```bash
sv status servicename
# Output: run: servicename: (pid 123) 45s
```

### How do I view service logs?
```bash
# Follow live
tail -f /var/log/servicename/current

# Or use sv log
sv log servicename
```

### How do I create a custom service?
```bash
mkdir -p /etc/sv/myapp
cat > /etc/sv/myapp/run << 'EOF'
#!/bin/sh
exec myapp --foreground 2>&1
EOF
chmod +x /etc/sv/myapp/run

# Enable
ln -s /etc/sv/myapp /var/service/
```

### Service keeps restarting (crash loop)
```bash
# Check logs
tail -f /var/log/servicename/current

# Run manually to see error
/etc/sv/servicename/run

# Check for OOM
dmesg -T | grep -i 'out of memory'
```

### How do I run a service as a specific user?
```bash
# In /etc/sv/myapp/run
#!/bin/sh
exec chpst -u user:group myapp 2>&1
```

---

## Desktop Environment (niri/Wayland)

### niri won't start / black screen
```bash
# Check GPU driver
lspci -k | grep -A3 -i vga

# Install firmware
xbps-install -S linux-firmware

# Start niri manually for logs
niri 2>&1 | head -30

# Check Wayland session
echo $WAYLAND_DISPLAY
```

### waybar not showing
```bash
# Test config syntax
waybar -c ~/.config/waybar/config -s ~/.config/waybar/style.css

# Check for JSON/CSS errors
# Run in foreground for logs
waybar -c config -s style.css
```

### Applications not themed (GTK/Qt)
```bash
# GTK: Set theme via nwg-look or environment
export GTK_THEME=Adwaita:dark
# Or use gtk3/4 settings.ini

# Qt: Use qt6ct
qt6ct
# Set QT_QPA_PLATFORMTHEME=qt6ct in environment
```

### yamiwall not changing wallpapers
```bash
# Check wallpaper directory exists
yamiwall-ctl list

# Add directory
yamiwall-ctl add ~/Pictures/wallpapers

# Check IPC socket
ls -l /run/user/1000/yamiwall.sock

# Run in foreground for logs
yamiwall -d
```

### Font rendering issues
```bash
# Regenerate font cache
fc-cache -fv

# Install Nerd Fonts
xbps-install -S nerd-fonts

# Check fontconfig
fc-match "JetBrains Mono"
```

### Screen tearing / vsync
```bash
# niri config: enable vsync
# ~/.config/niri/config.kdl
output "eDP-1" {
    vsync true
}

# Or force via environment
export WLR_RENDERER=vulkan
export WLR_DRM_NO_ATOMIC=1
```

---

## Network

### No network after install
```bash
# Enable NetworkManager
ln -s /etc/sv/NetworkManager /var/service/

# Configure
nmcli con add type ethernet ifname eth0 con-name wired
nmcli con up wired

# Or use dhcpcd (simpler)
ln -s /etc/sv/dhcpcd /var/service/
```

### WiFi not working
```bash
# Install firmware
xbps-install -S linux-firmware iwd

# Enable iwd
ln -s /etc/sv/iwd /var/service/

# Connect
iwctl
# [iwd]# station wlan0 connect "SSID"
# Enter password
```

### DNS not resolving
```bash
# Check resolv.conf
cat /etc/resolv.conf

# NetworkManager manages it by default
# For static: edit /etc/NetworkManager/conf.d/dns.conf
```

### Firewall blocking connections
```bash
# Check nftables rules
nft list ruleset

# Allow port
nft add rule inet filter input tcp dport 80 accept

# Persist: edit /etc/nftables.conf
```

---

## Audio (PipeWire)

### No sound
```bash
# Check PipeWire status
systemctl --user status pipewire wireplumber

# List devices
wpctl status

# Set default sink
wpctl set-default <id>

# Unmute and set volume
wpctl set-mute @DEFAULT_AUDIO_SINK@ 0
wpctl set-volume @DEFAULT_AUDIO_SINK@ 50%
```

### Microphone not working
```bash
# Check input devices
wpctl status

# Set default source
wpctl set-default <source-id>

# Check permissions (Flatpak apps)
flatpak permission-set microphone pulseaudio org.example.App yes
```

### Bluetooth audio
```bash
# Enable bluetoothd
ln -s /etc/sv/bluetoothd /var/service/

# Pair via bluetoothctl
bluetoothctl
# [bluetooth]# pair MAC
# [bluetooth]# connect MAC
# [bluetooth]# trust MAC
```

---

## Containers (Podman)

### "Permission denied" on volume mount
```bash
# SELinux: use :Z (private) or :z (shared)
podman run -v /host/path:/container/path:Z image

# Or disable SELinux for container
podman run --security-opt label=disable -v /host:/data image
```

### Container can't reach network
```bash
# Check podman network
podman network ls

# Use host network
podman run --network host image

# Check firewall
nft list ruleset
```

### Rootless containers need more IDs
```bash
# Increase user namespaces
echo 'user.max_user_namespaces=15000' > /etc/sysctl.d/userns.conf
sysctl --system

# Check subuid/subgid
cat /etc/subuid
cat /etc/subgid
```

---

## Kernel & Hardware

### How do I add kernel parameters?
```bash
# Edit /etc/default/grub
GRUB_CMDLINE_LINUX_DEFAULT="quiet splash mitigations=off"

# Update
rustos-boot-update
```

### How do I blacklist a module?
```bash
# /etc/modprobe.d/blacklist.conf
blacklist nouveau

# Regenerate initramfs
rustos-mkinitcpio
rustos-boot-update
```

### Missing firmware warnings
```bash
xbps-install -S linux-firmware
rustos-mkinitcpio
rustos-boot-update
```

### NVIDIA GPU
```bash
# Install
xbps-install -S nvidia

# Or for Optimus (laptop)
xbps-install -S nvidia optimus-manager

# Regenerate initramfs
rustos-mkinitcpio
rustos-boot-update
```

### Kernel panic on boot
1. Select previous kernel in GRUB (Advanced options)
2. Boot with `loglevel=7 debug ignore_loglevel`
3. Check `dmesg -T | grep -i error`
4. Reinstall kernel: `xbps-install -f rustos-kernel`

---

## Development

### How do I build a package?
```bash
# Setup void-packages (once)
git clone https://github.com/void-linux/void-packages
cd void-packages
./xbps-src binary-bootstrap

# Build
./xbps-src pkg packagename

# Install locally
xi packagename
```

### How do I create a template?
See [xbps Template Writing Guide](xbps-template-guide.md)

### Rust development
```bash
# Rust is pre-installed
rustup update
cargo install ripgrep fd-find bat eza

# For kernel modules
rustup target add x86_64-unknown-linux-gnu
```

### Cross-compilation
```bash
# xbps-src supports cross-compilation
./xbps-src -a aarch64 pkg packagename

# Or use podman
podman run -it --rm -v $(pwd):/src rust:latest cargo build --target=aarch64-unknown-linux-gnu
```

---

## Troubleshooting Commands Cheat Sheet

```bash
# System info
uname -a
cat /etc/os-release
rustos-version

# Package db
xbps-pkgdb -a          # Verify all packages
xbps-pkgdb -d          # Fix broken deps

# Services
sv status /var/service/*
sv log servicename

# Logs
dmesg -T | head -50
journalctl -b -p err
rustos-journal -b -p err

# Hardware
lspci -nn
lsusb -t
lsblk -f

# Network
ip addr show
ip route show
nmcli device status

# Disk
df -h
smartctl -a /dev/nvme0n1

# Performance
htop
iotop
iftop -i eth0

# Collect logs for bug report
/tmp/collect-logs.sh
```

---

## Reporting Bugs

Before reporting:
1. Search existing issues: github.com/rustos/rustos/issues
2. Update system: `xbps-install -Su`
3. Collect logs: `/tmp/collect-logs.sh`
4. Include: hardware, steps to reproduce, expected vs actual

### Template
```markdown
**Description**: Brief summary
**Steps to Reproduce**:
1. ...
2. ...
**Expected**: What should happen
**Actual**: What happens
**Logs**: Attach collect-logs.sh output
**Hardware**: CPU, GPU, Disk, etc.
**Version**: rustos-version output
```

---

*Last Updated: 2026-12-08*
*Version: 1.0*