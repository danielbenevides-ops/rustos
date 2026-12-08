# Migration Guide

## Overview

Guides for migrating to RUSTOS from Void Linux and other distributions.

---

## From Void Linux

### In-Place Upgrade (Not Recommended)

```bash
# WARNING: This replaces base packages with RUSTOS equivalents
# Backup first!

# 1. Add RUSTOS repositories
cat > /etc/xbps.d/00-rustos-main.conf << 'EOF'
repository=https://repo.rustos.org/current/x86_64
EOF

# 2. Update and replace base packages
xbps-install -S
xbps-install -u rustos-base-system rustos-runit rustos-xbps rustos-udev

# 3. Reconfigure
xbps-reconfigure -fa

# 4. Regenerate initramfs
dracut --force --hostonly

# 5. Update bootloader
update-grub

# 6. Reboot
reboot
```

### Fresh Install (Recommended)

```bash
# 1. Backup data
# - /home
# - /etc (custom configs)
# - Package list: xbps-query -l > packages.txt

# 2. Boot RUSTOS ISO

# 3. Install with void-installer
# Choose: "Use existing partitions" or "Manual partitioning"

# 4. Restore configs selectively
# - Merge /etc configs
# - Restore /home
# - Reinstall packages from packages.txt
xbps-install -S $(cat packages.txt | awk '{print $1}')
```

### Configuration Migration

| Void Config | RUSTOS Config | Notes |
|-------------|---------------|-------|
| `/etc/rc.conf` | **Removed** | Use individual service configs |
| `/etc/runit/runsvdir/default/` | Same | Service symlinks |
| `/etc/udev/rules.d/` | Same | udev rules |
| `/etc/dhcpcd.conf` | Same | dhcpcd config |
| `/etc/chrony.conf` | Same | NTP config |
| `/etc/sudoers.d/` | Same | sudo config |
| `/etc/fstab` | Same | Mount config |
| `/etc/default/grub` | Same | GRUB config |
| `/etc/hosts` | Same | Hosts file |
| `/etc/hostname` | Same | Hostname |
| `/etc/locale.conf` | Same | Locale |
| `/etc/vconsole.conf` | Same | Keymap |
| `/etc/X11/xorg.conf.d/` | **Removed** | Wayland native, no X11 config needed |

### Package Mapping

| Void Package | RUSTOS Package | Notes |
|--------------|----------------|-------|
| `base-system` | `rustos-base-system` | Metapackage |
| `runit` | `rustos-runit` | Rust implementation |
| `xbps` | `rustos-xbps` | Rust implementation |
| `eudev` | `rustos-udev` | Rust implementation |
| `dracut` | `rustos-initrd` | Rust implementation |
| `dhcpcd` | `dhcpcd` | Unchanged |
| `chrony` | `chrony` | Unchanged |
| `openssh` | `openssh` | Unchanged |
| `linux6.12` | `rustos-kernel` | Same kernel, signed |

---

## From Arch Linux

### Key Differences

| Aspect | Arch | RUSTOS |
|--------|------|--------|
| Init | systemd | runit |
| Package Manager | pacman | XBPS |
| Repositories | Official + AUR | Official + local |
| Config | /etc/systemd/ | /etc/runit/, /etc/sv/ |
| Bootloader | systemd-boot/GRUB | GRUB2 |
| Service Management | systemctl | sv |

### Migration Steps

```bash
# 1. Backup
# - /home
# - /etc (custom)
# - Package list: pacman -Qqe > packages.txt

# 2. Boot RUSTOS ISO

# 3. Install RUSTOS

# 4. Translate packages
# Create mapping file manually or use helper:
# https://github.com/rustos/arch-to-rustos

# 5. Install packages
xbps-install -S $(cat packages-translated.txt)

# 6. Migrate configs
# Systemd → runit services
# /etc/systemd/system/*.service → /etc/sv/*/run
```

### Systemd to runit Service Conversion

**Systemd Service (`/etc/systemd/system/myapp.service`):**
```ini
[Unit]
Description=My Application
After=network.target

[Service]
Type=simple
User=myapp
ExecStart=/usr/bin/myapp --config /etc/myapp/config.toml
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

**runit Service (`/etc/sv/myapp/run`):**
```bash
#!/bin/sh
exec 2>&1
exec chpst -u myapp /usr/bin/myapp --config /etc/myapp/config.toml
```

**runit Log Service (`/etc/sv/myapp/log/run`):**
```bash
#!/bin/sh
exec svlogd -tt /var/log/myapp
```

**Enable:**
```bash
mkdir -p /var/log/myapp
chown myapp:myapp /var/log/myapp
ln -s /etc/sv/myapp /etc/runit/runsvdir/default/
```

### Common Service Mappings

| Systemd | runit |
|---------|-------|
| `systemctl start foo` | `sv up foo` |
| `systemctl stop foo` | `sv down foo` |
| `systemctl restart foo` | `sv restart foo` |
| `systemctl enable foo` | `ln -s /etc/sv/foo /etc/runit/runsvdir/default/` |
| `systemctl disable foo` | `rm /etc/runit/runsvdir/default/foo` |
| `systemctl status foo` | `sv status foo` |
| `journalctl -u foo` | `tail -f /var/log/foo/current` |
| `systemctl daemon-reload` | Not needed |

---

## From Debian/Ubuntu

### Key Differences

| Aspect | Debian/Ubuntu | RUSTOS |
|--------|---------------|--------|
| Init | systemd | runit |
| Package Manager | apt | XBPS |
| Package Format | .deb | .xbps |
| Release Model | Stable/Testing/Sid | Rolling |
| Config | /etc/systemd/ | /etc/runit/ |
| Sudo | sudo group | wheel group |

### Migration Steps

```bash
# 1. Backup
# - /home
# - /etc
# - Package list: apt list --installed > packages.txt

# 2. Boot RUSTOS ISO

# 3. Install RUSTOS

# 4. Translate packages
# Use deb-to-xbps mapping or search:
xbps-query -Rs package_name

# 5. Install packages
xbps-install -S package1 package2 ...

# 6. Migrate configs
# systemd → runit (see Arch section)
# /etc/apt/sources.list → /etc/xbps.d/*.conf
# /etc/sudoers.d/ → same (but wheel group)
```

### User Group Differences

```bash
# Debian: user in 'sudo' group
# RUSTOS: user in 'wheel' group

# After creating user:
usermod -a -G wheel username

# Sudo config (already in RUSTOS):
# /etc/sudoers.d/wheel: %wheel ALL=(ALL:ALL) ALL
```

---

## From Fedora/RHEL

### Key Differences

| Aspect | Fedora/RHEL | RUSTOS |
|--------|-------------|--------|
| Init | systemd | runit |
| Package Manager | dnf/rpm | XBPS |
| Package Format | .rpm | .xbps |
| SELinux | Enforcing | AppArmor |
| Firewall | firewalld | nftables/iptables |

### Migration Notes

- **SELinux → AppArmor**: Different MAC systems, policies don't translate
- **firewalld → nftables**: Direct rule translation needed
- **dnf → XBPS**: Different dependency resolution

---

## From NixOS

### Key Differences

| Aspect | NixOS | RUSTOS |
|--------|-------|--------|
| Config | `/etc/nixos/configuration.nix` | `/etc/` files + runit |
| Package Manager | nix | XBPS |
| Reproducibility | Declarative | Imperative |
| Rollback | Generations | xbps-pkgdb hold/transaction |
| Services | systemd + NixOS modules | runit |

### Migration Approach

NixOS is fundamentally different. Fresh install recommended.

```bash
# 1. Export NixOS config for reference
nixos-option --xml > nixos-config.xml

# 2. Install RUSTOS fresh

# 3. Manually recreate:
# - Users/groups
# - Network config
# - Service configs (systemd → runit)
# - Package list (nix-env -q → xbps-install)
```

---

## From Alpine Linux

### Key Differences

| Aspect | Alpine | RUSTOS |
|--------|--------|--------|
| Libc | musl | glibc |
| Init | OpenRC | runit |
| Package Manager | apk | XBPS |
| Package Format | .apk | .xbps |

### Migration Notes

- **musl → glibc**: Binary incompatibility, must reinstall all packages
- **OpenRC → runit**: Different service model
- **apk → XBPS**: Different repositories

---

## Dual Boot Considerations

### GRUB Configuration

```bash
# RUSTOS GRUB entry for other OS
# /etc/grub.d/40_custom

menuentry "Windows 11" {
    insmod part_gpt
    insmod fat
    insmod search_fs_uuid
    insmod chain
    search --fs-uuid --set=root XXXX-XXXX
    chainloader /EFI/Microsoft/Boot/bootmgfw.efi
}

menuentry "Ubuntu" {
    insmod part_gpt
    insmod ext2
    set root='hd0,gpt3'
    linux /vmlinuz root=/dev/nvme0n1p3 ro quiet
    initrd /initrd.img
}
```

### os-prober

```bash
# Enable os-prober in GRUB
echo "GRUB_DISABLE_OS_PROBER=false" >> /etc/default/grub
update-grub
```

---

## Post-Migration Checklist

### System Verification

```bash
# 1. Boot verify
uname -r           # Should show 6.12.11_1-rustos
cat /etc/os-release

# 2. Services
sv status /etc/runit/runsvdir/default/*

# 3. Network
ip addr show
ping -c 3 1.1.1.1

# 4. Package manager
xbps-install -S
xbps-query -l

# 5. User
id $USER
groups $USER
sudo -l

# 6. Desktop (if installed)
niri --version
waybar --version
```

### Configuration Review

- [ ] `/etc/fstab` - mounts correct
- [ ] `/etc/hostname` - hostname set
- [ ] `/etc/hosts` - localhost entries
- [ ] `/etc/locale.conf` - locale correct
- [ ] `/etc/vconsole.conf` - keymap correct
- [ ] `/etc/dhcpcd.conf` - network config
- [ ] `/etc/sudoers.d/wheel` - sudo access
- [ ] `/etc/ssh/sshd_config` - SSH hardened
- [ ] `/etc/nftables.conf` - firewall rules
- [ ] `/etc/chrony.conf` - NTP servers

### Package Verification

```bash
# Check for missing packages
xbps-pkgdb -a

# Verify critical packages
xbps-query -l | grep -E "base-system|runit|xbps|udev|kernel|glibc"

# Reinstall if needed
xbps-install -f package_name
```

---

## Rollback Plan

### If Migration Fails

```bash
# 1. Boot previous OS (dual boot or live USB)

# 2. Restore from backup
# - /home
# - /etc
# - Package list

# 3. Document issues for RUSTOS team
# - Hardware: lspci -nn, lsusb
# - Logs: dmesg, service logs
# - Steps to reproduce
```

---

## Getting Help

- **GitHub Issues**: Migration-specific issues
- **Documentation**: This handbook + Void Linux handbook
- **Community**: Matrix/IRC (TBD)
- **Reference**: Void Linux migration guides (similar process)

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*