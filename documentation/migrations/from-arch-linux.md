# Migration Guide: From Arch Linux to RUSTOS

## Overview

Arch Linux and RUSTOS are both **rolling release** distributions, but they differ fundamentally in:
- **Package manager**: pacman → xbps
- **Init system**: systemd → runit
- **Build system**: AUR/PKGBUILD → xbps-src/void-packages
- **Philosophy**: Minimalist DIY → Curated with sensible defaults

---

## Package Manager: pacman → xbps

### Command Mapping Table

| Task | Arch (pacman) | RUSTOS (xbps) |
|------|---------------|---------------|
| Install package | `pacman -S pkg` | `xbps-install -S pkg` |
| Install local file | `pacman -U pkg.pkg.tar.zst` | `xbps-install pkg.xbps` |
| Remove package | `pacman -R pkg` | `xbps-remove pkg` |
| Remove + deps | `pacman -Rns pkg` | `xbps-remove -R pkg` |
| Update system | `pacman -Syu` | `xbps-install -Su` |
| Search packages | `pacman -Ss pkg` | `xbps-query -Rs pkg` |
| Search installed | `pacman -Qs pkg` | `xbps-query -s pkg` |
| Package info (repo) | `pacman -Si pkg` | `xbps-query -R pkg` |
| Package info (local) | `pacman -Qi pkg` | `xbps-query -p pkg` |
| List files in pkg | `pacman -Ql pkg` | `xbps-query -f pkg` |
| Owns file | `pacman -Qo /path/file` | `xbps-query -o /path/file` |
| Clean cache | `pacman -Sc` | `xbps-remove -O` |
| Clean all cache | `pacman -Scc` | `xbps-remove -OO` |
| Verify packages | `pacman -Qk` | `xbps-pkgdb -a` |
| Orphaned packages | `pacman -Qtdq` | `xbps-query -O` |
| Remove orphans | `pacman -Rns $(pacman -Qtdq)` | `xbps-remove -Oo` |
| Downgrade package | `pacman -U /var/cache/pacman/pkg/...` | `xbps-install -f <version> pkg` |

### Key Differences

```bash
# pacman: -S = sync (from repo), -U = upgrade (local file)
# xbps: -S = sync (update repo index), install assumes repo
# xbps-install pkg      # Install from repo (after -S)
# xbps-install ./pkg.xbps  # Install local file

# pacman uses /var/cache/pacman/pkg/
# xbps uses /var/cache/xbps/ (auto-cleaned)

# pacman has parallel downloads by default
# xbps: use XBPS_FETCH_CONCURRENCY=4 xbps-install -Su
```

### Repository Configuration
```bash
# Arch: /etc/pacman.conf + /etc/pacman.d/mirrorlist
# RUSTOS: /usr/share/xbps.d/ + /etc/xbps.d/

# Enable RUSTOS repos (in /etc/xbps.d/rustos.conf)
repository=https://pkg.rustos.org/current/main
repository=https://pkg.rustos.org/current/extra
repository=https://pkg.rustos.org/current/rust

# Enable multilib (32-bit support)
# Void/xbps calls this "multilib" not "multilib"
# Copy from /usr/share/xbps.d/20-repository-multilib.conf to /etc/xbps.d/
```

---

## Service Management: systemd → runit

### Concept Mapping

| systemd | runit |
|---------|-------|
| Unit file (`/usr/lib/systemd/system/`) | Service directory (`/etc/sv/`) |
| `systemctl enable` | `ln -s /etc/sv/<svc> /var/service/` |
| `systemctl disable` | `rm /var/service/<svc>` |
| `systemctl start` | `sv up <svc>` |
| `systemctl stop` | `sv down <svc>` |
| `systemctl restart` | `sv restart <svc>` |
| `systemctl status` | `sv status <svc>` |
| `systemctl daemon-reload` | Not needed |
| `journalctl -u <svc>` | `sv log <svc>` or `rustos-journal -u <svc>` |
| `systemctl --user` | Not applicable (runit is system-only) |
| Targets (`multi-user.target`) | Runlevels (1-6, default 2) |

### Service Directory Structure
```bash
# systemd unit: /usr/lib/systemd/system/nginx.service
# runit service: /etc/sv/nginx/
#   ├── run          # Executable start script
#   ├── finish       # Optional stop script
#   ├── conf         # Optional environment variables
#   └── check        # Optional health check

# Example /etc/sv/nginx/run:
#!/bin/sh
exec nginx -g "daemon off;" 2>&1
```

### Common Service Mappings

| Arch systemd Service | RUSTOS runit Service |
|---------------------|---------------------|
| `NetworkManager` | `NetworkManager` |
| `bluetooth` | `bluetoothd` |
| `cups` | `cupsd` |
| `docker` | `docker` |
| `sshd` | `sshd` |
| `chronyd` / `ntpd` | `chronyd` |
| `thermald` | `thermald` |
| `tlp` | `tlp` |
| `acpid` | `acpid` |
| `dbus` | `dbus` |
| `polkit` | `polkitd` |
| `seatd` | `seatd` |
| `pipewire` | `pipewire` (user service via wireplumber) |

### Managing User Services
```bash
# Arch: systemctl --user enable pipewire
# RUSTOS: User services managed by shepherd or run via .xinitrc/.profile

# For PipeWire (auto-started by wireplumber)
# Enable globally:
ln -s /etc/sv/wireplumber /var/service/

# User session starts via:
# ~/.config/pipewire/pipewire.conf
# Or use the RUSTOS default session
```

### Runlevels vs Targets
```bash
# systemd targets → runit runlevels
# graphical.target    → runlevel 5 (default with display manager)
# multi-user.target   → runlevel 3 (default without display manager)
# rescue.target       → runlevel 1

# Check current runlevel
runlevel
# Output: N 2  (N=none, 2=current)

# Change runlevel
runit-init 3
```

---

## AUR vs xbps-src / void-packages

### Philosophy Difference

| AUR (Arch) | xbps-src (Void/RUSTOS) |
|------------|------------------------|
| User-submitted PKGBUILDs | Curated templates in void-packages repo |
| Built locally with makepkg | Built in clean chroot (xbps-src) |
| Binary packages optional | Binary packages from build infrastructure |
| No official review | Reviewed via PR process |
| `yay`, `paru` helpers | `xbps-src` CLI, `rustos-pkg` helper |

### Installing from Source (AUR equivalent)

```bash
# Arch: yay -S <aur-package>
# RUSTOS:

# 1. Clone void-packages (once)
git clone https://github.com/void-linux/void-packages.git
cd void-packages
./xbps-src binary-bootstrap

# 2. Build package
./xbps-src pkg <package-name>

# 3. Install locally built package
xi <package-name>  # xi = xbps-install from local repo

# RUSTOS helper (wraps xbps-src)
rustos-pkg build <package-name>
rustos-pkg install <package-name>
```

### Finding Packages
```bash
# Arch: yay -Ss <term>  (searches repos + AUR)
# RUSTOS:
xbps-query -Rs <term>        # Official repos only
rustos-pkg search <term>     # Searches void-packages templates too
```

### Creating Custom Packages
```bash
# Arch: Create PKGBUILD, makepkg -si
# RUSTOS: Create template in void-packages/srcpkgs/<name>/template

# Template example:
# version=1.0.0
# revision=1
# fetch=https://example.com/foo-$version.tar.gz
# checksum=<sha256>
# depends="bar baz"
# build() { make; make install DESTDIR=$DESTDIR; }

# Then:
./xbps-src pkg <name>
```

---

## Rolling Release: Both Rolling, But Different

### Update Frequency
| Aspect | Arch | RUSTOS |
|--------|------|--------|
| Core updates | Daily | Daily (synced from Void) |
| Kernel updates | Weekly | Weekly (custom hardened) |
| Security patches | Immediate | Immediate (from Void) |
| Breaking changes | Occasional | Rare (staged rollout) |
| Partial upgrades | Supported (not recommended) | Not supported |

### Update Best Practices
```bash
# Arch: pacman -Syu (anytime)
# RUSTOS:
# 1. Always full system update
xbps-install -Su

# 2. Read news before updating
rustos-news

# 3. Reboot if kernel updated
rustos-boot-update && reboot

# 4. Handle config merges
# xbps creates .new files for modified configs
find /etc -name "*.new" -exec sh -c 'diff -u "${1%.new}" "$1"' _ {} \;
```

---

## Configuration File Mapping

### System Configuration

| Arch (systemd) | RUSTOS (runit) |
|----------------|----------------|
| `/etc/hostname` | `/etc/hostname` |
| `/etc/locale.conf` | `/etc/default/libc-locales` |
| `/etc/vconsole.conf` | `/etc/rc.conf` (KEYMAP=, FONT=) |
| `/etc/systemd/timesyncd.conf` | `/etc/chrony/chrony.conf` |
| `/etc/systemd/resolved.conf` | `/etc/NetworkManager/NetworkManager.conf` |
| `/etc/systemd/logind.conf` | `/etc/elogind/logind.conf` |
| `/etc/mkinitcpio.conf` | `/etc/rustos/mkinitcpio.conf` |
| `/etc/default/grub` | `/etc/default/grub` (same) |
| `/etc/pacman.conf` | `/etc/xbps.d/*.conf` |
| `/etc/sudoers` | `/etc/sudoers` (same) |
| `/etc/fstab` | `/etc/fstab` (same) |

### Network Configuration
```bash
# Arch: systemd-networkd / NetworkManager / iwd
# RUSTOS: NetworkManager (default) or dhcpcd

# NetworkManager (recommended)
nmcli con add type ethernet ifname eth0 con-name wired
nmcli con up wired

# Static IP
nmcli con mod wired ipv4.addresses 192.168.1.100/24
nmcli con mod wired ipv4.gateway 192.168.1.1
nmcli con mod wired ipv4.dns "1.1.1.1 8.8.8.8"
nmcli con mod wired ipv4.method manual
```

### Bootloader
```bash
# Arch: grub-mkconfig -o /boot/grub/grub.cfg
# RUSTOS:
rustos-boot-update
# Or manually:
grub-mkconfig -o /boot/grub/grub.cfg
```

---

## Migration Checklist

```bash
# 1. Backup Arch system
#    - /etc/ configs
#    - /home/ user data
#    - Package list: pacman -Qqe > ~/arch-packages.txt
#    - AUR packages: pacman -Qqm > ~/arch-aur.txt

# 2. Install RUSTOS base system

# 3. Convert package list
#    Official packages (mostly same names):
grep -vxFf <(xbps-query -Rs '' | awk '{print $2}' | sort -u) ~/arch-packages.txt > ~/to-install.txt
#    Or use rustos-pkg for AUR equivalents

# 4. Install packages
xargs -a ~/to-install.txt xbps-install -S

# 5. Migrate configurations
#    /etc/fstab (check UUIDs)
#    /etc/hostname
#    ~/.config/ (user configs mostly compatible)
#    ~/.ssh/, ~/.gnupg/ (copy directly)

# 6. Enable services
#    Map systemd services to runit (see table above)

# 7. Configure bootloader
rustos-boot-update

# 8. Set user groups
usermod -aG video,audio,input,render,kvm,docker,flatpak,wheel $USER

# 9. Reboot
reboot
```

---

## Troubleshooting

### Package Not Found
```bash
# Check if in void-packages (AUR equivalent)
rustos-pkg search <name>

# Check alternative names
xbps-query -Rs <partial-name>

# Some Arch packages have different names:
# linux-headers → linux-headers (same)
# base-devel → base-devel (same, but smaller)
# nvidia → nvidia (same)
# mesa → mesa (same)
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

### Locale Issues
```bash
# Arch: locale-gen
# RUSTOS:
echo "en_US.UTF-8 UTF-8" >> /etc/default/libc-locales
xbps-reconfigure -f glibc-locales
```

### Missing Firmware
```bash
# Arch: linux-firmware
# RUSTOS:
xbps-install -S linux-firmware
rustos-mkinitcpio
rustos-boot-update
```

### Python/Haskell/Node Version Management
```bash
# Arch: uses system python, AUR for versions
# RUSTOS: Use version managers
# Python: pyenv / uv
# Node: nvm / fnm / volta
# Rust: rustup (pre-installed)
# Go: gvm / goenv
```

---

## Quick Reference Card

```
ARCH COMMAND          →  RUSTOS EQUIVALENT
────────────────────────────────────────────────────────────
pacman -Syu           →  xbps-install -Su
pacman -S pkg         →  xbps-install -S pkg
pacman -Rns pkg       →  xbps-remove -R pkg
pacman -Ss pkg        →  xbps-query -Rs pkg
pacman -Ql pkg        →  xbps-query -f pkg
pacman -Qo file       →  xbps-query -o file
pacman -Qdtq          →  xbps-query -O
journalctl -u svc     →  sv log svc / rustos-journal -u svc
systemctl enable svc  →  ln -s /etc/sv/svc /var/service/
systemctl start svc   →  sv up svc
systemctl status svc  →  sv status svc
makepkg -si           →  ./xbps-src pkg name && xi name
yay -S aur-pkg        →  rustos-pkg install aur-pkg
grub-mkconfig -o...   →  rustos-boot-update
locale-gen            →  xbps-reconfigure -f glibc-locales
```

---

## Resources

- [RUSTOS Installation Guide](../installation.md)
- [xbps Manual](https://man.voidlinux.org/xbps-install.1.html)
- [runit Documentation](http://smarden.org/runit/)
- [void-packages Repository](https://github.com/void-linux/void-packages)
- [Arch Wiki](https://wiki.archlinux.org/) (for reference)
- [RUSTOS Package Management](../package-management.md)