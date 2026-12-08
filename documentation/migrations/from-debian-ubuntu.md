# Migration Guide: From Debian/Ubuntu to RUSTOS

## Overview

Debian/Ubuntu and RUSTOS differ significantly in:
- **Package manager**: apt → xbps
- **Init system**: systemd → runit
- **Package format**: .deb → .xbps
- **Release model**: Stable/LTS + backports → Rolling release
- **Repository management**: sources.list → xbps.d repositories

---

## Package Manager: apt → xbps

### Command Mapping Table

| Task | Debian/Ubuntu (apt) | RUSTOS (xbps) |
|------|---------------------|---------------|
| Update package index | `apt update` | `xbps-install -S` |
| Upgrade installed | `apt upgrade` | `xbps-install -Su` |
| Full upgrade | `apt full-upgrade` | `xbps-install -Su` |
| Install package | `apt install pkg` | `xbps-install -S pkg` |
| Remove package | `apt remove pkg` | `xbps-remove pkg` |
| Remove + config | `apt purge pkg` | `xbps-remove -R pkg` |
| Auto-remove orphans | `apt autoremove` | `xbps-remove -Oo` |
| Search package | `apt search pkg` | `xbps-query -Rs pkg` |
| Show package info | `apt show pkg` | `xbps-query -R pkg` |
| List installed | `apt list --installed` | `xbps-query -l` |
| List files in pkg | `dpkg -L pkg` | `xbps-query -f pkg` |
| Find package for file | `dpkg -S /path/file` | `xbps-query -o /path/file` |
| Clean cache | `apt clean` | `xbps-remove -O` |
| Clean all cache | `apt autoclean` | `xbps-remove -OO` |
| Hold package | `apt-mark hold pkg` | `echo "pkg" >> /etc/xbps.d/hold.conf` |
| Unhold package | `apt-mark unhold pkg` | Remove from hold.conf |
| Download .deb | `apt download pkg` | `xbps-fetch pkg` |
| Install local .deb | `dpkg -i pkg.deb` | `xbps-install ./pkg.xbps` |
| Reconfigure pkg | `dpkg-reconfigure pkg` | `xbps-reconfigure -f pkg` |
| Fix broken install | `apt --fix-broken install` | `xbps-install -f` |

### Key Differences

```bash
# apt: Separate update + upgrade steps
apt update && apt upgrade

# xbps: Combined (update index + upgrade)
xbps-install -Su

# apt: Holds prevent upgrades
apt-mark hold linux-image-amd64

# xbps: Hold via config file
echo "linux[0-9]*" > /etc/xbps.d/hold.conf
# Or use ignorepkg in xbps.d
ignorepkg=linux

# apt: Multiple repositories in sources.list
# xbps: One repository per .conf file in /etc/xbps.d/
```

### Repository Configuration

```bash
# Debian/Ubuntu: /etc/apt/sources.list + /etc/apt/sources.list.d/
# RUSTOS: /usr/share/xbps.d/ (system) + /etc/xbps.d/ (user)

# RUSTOS default repositories (auto-configured):
# /usr/share/xbps.d/00-repository-main.conf
repository=https://repo-default.voidlinux.org/current

# /usr/share/xbps.d/10-repository-nonfree.conf
repository=https://repo-default.voidlinux.org/current/nonfree

# /usr/share/xbps.d/20-repository-multilib.conf
repository=https://repo-default.voidlinux.org/current/multilib

# /usr/share/xbps.d/30-repository-multilib-nonfree.conf
repository=https://repo-default.voidlinux.org/current/multilib/nonfree

# RUSTOS additional repos:
# /etc/xbps.d/rustos.conf
repository=https://pkg.rustos.org/current/main
repository=https://pkg.rustos.org/current/extra
repository=https://pkg.rustos.org/current/rust
```

### Adding Third-Party Repositories

```bash
# Debian: Add to sources.list.d/*.list + apt-key add
# RUSTOS: Create .conf in /etc/xbps.d/

# Example: Add a custom repository
cat > /etc/xbps.d/custom.conf << 'EOF'
repository=https://custom.repo.org/current
# Optional: signed-by=/etc/xbps.d/keys/custom.pub
EOF

# Update
xbps-install -S
```

### Package Naming Differences

| Debian/Ubuntu | RUSTOS/Void |
|---------------|-------------|
| `build-essential` | `base-devel` |
| `linux-headers-$(uname -r)` | `linux-headers` (matches running kernel) |
| `linux-image-amd64` | `rustos-kernel` |
| `firmware-linux` | `linux-firmware` |
| `gnome` | `gnome` (meta-package) |
| `kde-plasma-desktop` | `plasma-desktop` |
| `xorg` | `xorg` |
| `pipewire` | `pipewire` |
| `wireplumber` | `wireplumber` |
| `docker.io` | `docker` |
| `podman` | `podman` |
| `flatpak` | `flatpak` |
| `snapd` | Not available (use Flatpak) |
| `aptitude` | Not available |
| `synaptic` | Not available (use `rustos-pkg` GUI) |
| `gnome-software` | `gnome-software` (Flatpak frontend) |

---

## Service Management: systemd → runit

### Command Mapping

| systemd (Debian/Ubuntu) | runit (RUSTOS) |
|------------------------|----------------|
| `systemctl enable svc` | `ln -s /etc/sv/svc /var/service/` |
| `systemctl disable svc` | `rm /var/service/svc` |
| `systemctl start svc` | `sv up svc` |
| `systemctl stop svc` | `sv down svc` |
| `systemctl restart svc` | `sv restart svc` |
| `systemctl status svc` | `sv status svc` |
| `systemctl is-enabled svc` | `test -L /var/service/svc && echo enabled` |
| `journalctl -u svc` | `sv log svc` or `rustos-journal -u svc` |
| `systemctl daemon-reload` | Not needed |
| `systemctl mask svc` | `touch /etc/sv/svc/down` |
| `systemctl --user` | Not applicable |

### Service Directory Structure

```bash
# systemd: /lib/systemd/system/*.service, /etc/systemd/system/*.service
# runit: /etc/sv/<service>/
#   ├── run          # Start script (executable)
#   ├── finish       # Stop script (optional)
#   ├── conf         # Environment variables (optional)
#   ├── check        # Health check (optional)
#   └── log/         # Log service (optional)
#       └── run      # Logger script

# Example: /etc/sv/nginx/run
#!/bin/sh
exec nginx -g "daemon off;" 2>&1
```

### Common Service Mappings

| Debian/Ubuntu Service | RUSTOS Service |
|----------------------|----------------|
| `networking` / `NetworkManager` | `NetworkManager` |
| `systemd-resolved` | `NetworkManager` (handles DNS) |
| `systemd-timesyncd` | `chronyd` |
| `ssh` / `sshd` | `sshd` |
| `docker` | `docker` |
| `bluetooth` | `bluetoothd` |
| `cups` | `cupsd` |
| `cron` | `cronie` |
| `acpid` | `acpid` |
| `thermald` | `thermald` |
| `tlp` | `tlp` |
| `dbus` | `dbus` |
| `polkit` | `polkitd` |
| `accounts-daemon` | `accounts-daemon` |
| `gdm` / `sddm` / `lightdm` | Same name |
| `apparmor` | Not used (Landlock instead) |

### Enabling Services

```bash
# Debian: systemctl enable --now ssh
# RUSTOS:
xbps-install -S openssh
ln -s /etc/sv/sshd /var/service/
# Service starts immediately

# Check status
sv status sshd

# For user services (pipewire, etc.)
# RUSTOS uses wireplumber globally
ln -s /etc/sv/wireplumber /var/service/
```

---

## Package Format: .deb → .xbps

### Structure Comparison

```
# .deb package:
pkg.deb/
├── debian-binary
├── control.tar.gz     # Metadata, scripts
│   ├── control        # Package info
│   ├── preinst        # Pre-install script
│   ├── postinst       # Post-install script
│   ├── prerm          # Pre-remove script
│   └── postrm         # Post-remove script
└── data.tar.gz        # Actual files
    ├── usr/bin/
    ├── etc/
    └── ...

# .xbps package:
pkg.xbps (single compressed archive)
├── metadata.plist     # Package info (plist format)
├── files/             # File list with permissions
└── payload/           # Actual files (same as data.tar.gz)
```

### Key Differences

| Aspect | .deb | .xbps |
|--------|------|-------|
| Scripts | preinst, postinst, prerm, postrm | Run in chroot via template hooks |
| Dependencies | Depends, Recommends, Suggests | depends, build_depends |
| Triggers | dpkg triggers | xbps triggers (reconfigure) |
| Diversions | dpkg-divert | Not needed (config files protected) |
| Alternatives | update-alternatives | update-alternatives (same) |
| Conffiles | Marked in control | Auto-detected (/etc files) |

### Converting .deb to .xbps (Not Recommended)

```bash
# Don't convert - use native packages or build from source
# Instead:

# 1. Check if in RUSTOS repos
xbps-query -Rs <name>

# 2. Check void-packages templates
rustos-pkg search <name>

# 3. Build from source using xbps-src
cd void-packages
./xbps-src pkg <name>

# 4. Use Flatpak for proprietary apps
flatpak install flathub com.example.App

# 5. Use AppImage
chmod +x app.AppImage && ./app.AppImage
```

---

## Repository Management

### Debian/Ubuntu Sources

```bash
# /etc/apt/sources.list
deb http://deb.debian.org/debian bookworm main contrib non-free
deb http://security.debian.org/debian-security bookworm-security main

# /etc/apt/sources.list.d/*.list
deb [signed-by=/etc/apt/keyrings/docker.gpg] https://download.docker.com/linux/debian bookworm stable
```

### RUSTOS Repositories

```bash
# System repos (read-only, in /usr/share/xbps.d/)
ls /usr/share/xbps.d/
# 00-repository-main.conf
# 10-repository-nonfree.conf
# 20-repository-multilib.conf
# 30-repository-multilib-nonfree.conf

# User repos (in /etc/xbps.d/)
ls /etc/xbps.d/
# rustos.conf
# custom.conf

# Repository format (one per line):
repository=https://mirror.example.com/current
# Optional: signed-by=/etc/xbps.d/keys/repo.pub
```

### Mirror Selection

```bash
# Debian: Choose mirror during install or edit sources.list
# RUSTOS:
rustos-mirror select      # Interactive
rustos-mirror fastest     # Auto-select fastest
rustos-mirror list        # List available mirrors

# Manual: Copy and edit
cp /usr/share/xbps.d/*.conf /etc/xbps.d/
sed -i 's|repo-default.voidlinux.org|mirror.example.com|g' /etc/xbps.d/*.conf
xbps-install -S
```

---

## Release Model: Stable/LTS → Rolling

### Update Philosophy

| Debian/Ubuntu | RUSTOS |
|---------------|--------|
| Major release every 2 years (Debian) / 6 months (Ubuntu) | Continuous rolling updates |
| Security updates only for stable | Security updates immediately |
| Backports for newer software | Latest versions in main repo |
| `apt upgrade` = safe | `xbps-install -Su` = always latest |
| LTS = 5 years support | No LTS, but stable rolling |

### Best Practices for Rolling

```bash
# 1. Update regularly (weekly minimum)
xbps-install -Su

# 2. Read news before major updates
rustos-news

# 3. Handle config file changes
# xbps creates .new files for modified configs
find /etc -name "*.new" -exec sh -c 'diff -u "${1%.new}" "$1"' _ {} \;

# 4. Reboot if kernel updated
if xbps-query -l | grep -q "rustos-kernel.*\[installed\]"; then
    rustos-boot-update && reboot
fi

# 5. Keep a backup kernel (automatic in RUSTOS)
# grub menu shows previous kernel entries
```

---

## Configuration File Mapping

| Debian/Ubuntu | RUSTOS |
|---------------|--------|
| `/etc/hostname` | `/etc/hostname` |
| `/etc/hosts` | `/etc/hosts` |
| `/etc/timezone` | `/etc/localtime` (symlink) |
| `/etc/locale.gen` | `/etc/default/libc-locales` |
| `/etc/default/locale` | `/etc/default/libc-locales` |
| `/etc/vconsole.conf` | `/etc/rc.conf` (KEYMAP=, FONT=) |
| `/etc/network/interfaces` | NetworkManager (nmcli) |
| `/etc/netplan/*.yaml` | NetworkManager (nmcli) |
| `/etc/systemd/resolved.conf` | NetworkManager handles DNS |
| `/etc/systemd/timesyncd.conf` | `/etc/chrony/chrony.conf` |
| `/etc/fstab` | `/etc/fstab` |
| `/etc/sudoers` | `/etc/sudoers` |
| `/etc/ssh/sshd_config` | `/etc/ssh/sshd_config` |
| `/etc/docker/daemon.json` | `/etc/docker/daemon.json` |
| `/etc/default/grub` | `/etc/default/grub` |
| `/etc/apt/sources.list` | `/etc/xbps.d/*.conf` |
| `/etc/apt/preferences.d/` | `/etc/xbps.d/hold.conf` |

### Network Configuration

```bash
# Debian/Ubuntu: Netplan or /etc/network/interfaces
# RUSTOS: NetworkManager (recommended)

# Install
xbps-install -S NetworkManager
ln -s /etc/sv/NetworkManager /var/service/

# Configure via CLI
nmcli con add type ethernet ifname eth0 con-name wired
nmcli con up wired

# Static IP
nmcli con mod wired ipv4.addresses 192.168.1.100/24
nmcli con mod wired ipv4.gateway 192.168.1.1
nmcli con mod wired ipv4.dns "1.1.1.1 8.8.8.8"
nmcli con mod wired ipv4.method manual

# WiFi
nmcli dev wifi connect "SSID" password "passphrase"
```

### Locale

```bash
# Debian: dpkg-reconfigure locales
# RUSTOS:
echo "en_US.UTF-8 UTF-8" >> /etc/default/libc-locales
echo "pt_BR.UTF-8 UTF-8" >> /etc/default/libc-locales
xbps-reconfigure -f glibc-locales

# Set default
echo "LANG=en_US.UTF-8" > /etc/locale.conf
```

---

## Migration Checklist

```bash
# 1. Backup Debian/Ubuntu system
#    - /etc/ configs
#    - /home/ user data
#    - Package list: apt list --installed > ~/debian-packages.txt
#    - Snap/Flatpak lists: snap list > ~/snaps.txt; flatpak list > ~/flatpaks.txt

# 2. Convert package list
#    Create mapping file (many packages have same names)
#    Use xbps-query -Rs to verify names

# 3. Install RUSTOS base

# 4. Restore configurations
#    - /etc/fstab (verify UUIDs)
#    - /etc/hostname
#    - /etc/ssh/sshd_config
#    - ~/.ssh/, ~/.gnupg/, ~/.config/

# 5. Install packages
xbps-install -S $(cat ~/mapped-packages.txt)

# 6. Enable services (map systemd → runit)
#    See service mapping table above

# 7. Configure NetworkManager
nmcli con add type ethernet ifname eth0 con-name wired
nmcli con up wired

# 8. Set user groups
usermod -aG video,audio,input,render,kvm,docker,flatpak,wheel $USER

# 9. Update bootloader
rustos-boot-update

# 10. Reboot
reboot
```

---

## Troubleshooting

### Package Not Found
```bash
# Check alternative names
xbps-query -Rs <partial-name>

# Common name differences:
# apache2 → apache
# nginx → nginx (same)
# postgresql → postgresql (same)
# mysql → mariadb (default) or mysql
# php → php (same)
# python3 → python3 (same)
# nodejs → nodejs (same)
# golang → go
# openjdk-17-jdk → openjdk17
```

### Service Won't Start
```bash
# Check run script
cat /etc/sv/<service>/run

# Run manually to debug
/etc/sv/<service>/run

# Check logs
sv log <service>
```

### Network Not Working
```bash
# Check NetworkManager status
sv status NetworkManager
nmcli device status
nmcli connection show

# If using dhcpcd instead
sv status dhcpcd
```

### Locale Issues
```bash
# Generate locales
echo "en_US.UTF-8 UTF-8" >> /etc/default/libc-locales
xbps-reconfigure -f glibc-locales

# Set system locale
localectl set-locale LANG=en_US.UTF-8
```

### Missing Firmware
```bash
xbps-install -S linux-firmware
rustos-mkinitcpio
rustos-boot-update
```

### Snap Packages
```bash
# RUSTOS doesn't support snapd
# Alternatives:
# 1. Flatpak (preferred)
flatpak install flathub <app>

# 2. AppImage
# 3. Native xbps package
# 4. Build from source
# 5. Docker/Podman container
```

---

## Quick Reference Card

```
DEBIAN/UBUNTU COMMAND    →  RUSTOS EQUIVALENT
────────────────────────────────────────────────────────────
apt update               →  xbps-install -S
apt upgrade              →  xbps-install -Su
apt install pkg          →  xbps-install -S pkg
apt remove pkg           →  xbps-remove pkg
apt purge pkg            →  xbps-remove -R pkg
apt autoremove           →  xbps-remove -Oo
apt search pkg           →  xbps-query -Rs pkg
apt show pkg             →  xbps-query -R pkg
dpkg -L pkg              →  xbps-query -f pkg
dpkg -S file             →  xbps-query -o file
apt clean                →  xbps-remove -O
apt-mark hold pkg        →  echo "pkg" >> /etc/xbps.d/hold.conf
systemctl enable svc     →  ln -s /etc/sv/svc /var/service/
systemctl start svc      →  sv up svc
systemctl status svc     →  sv status svc
journalctl -u svc        →  sv log svc
dpkg-reconfigure pkg     →  xbps-reconfigure -f pkg
update-grub              →  rustos-boot-update
locale-gen               →  xbps-reconfigure -f glibc-locales
```

---

## Resources

- [RUSTOS Installation Guide](../installation.md)
- [RUSTOS Package Management](../package-management.md)
- [Void Linux Handbook](https://docs.voidlinux.org/) (RUSTOS base)
- [xbps Manual](https://man.voidlinux.org/xbps-install.1.html)
- [runit Documentation](http://smarden.org/runit/)
- [Debian Administrator's Handbook](https://debian-handbook.info/)
- [Ubuntu Server Guide](https://ubuntu.com/server/docs)