# Migration Guide: From Alpine Linux to RUSTOS

## Overview

Alpine Linux and RUSTOS share some similarities (musl libc, lightweight), but differ significantly:
- **Package manager**: apk → xbps
- **Init system**: OpenRC → runit
- **Base system**: BusyBox → GNU coreutils (mostly)
- **Package count**: ~14,000 → ~25,000+ (including void-packages)
- **Philosophy**: Minimal/container-focused → General purpose desktop/server

---

## Package Manager: apk → xbps

### Command Mapping Table

| Task | Alpine (apk) | RUSTOS (xbps) |
|------|--------------|---------------|
| Update index | `apk update` | `xbps-install -S` |
| Upgrade packages | `apk upgrade` | `xbps-install -Su` |
| Install package | `apk add pkg` | `xbps-install -S pkg` |
| Remove package | `apk del pkg` | `xbps-remove pkg` |
| Remove + deps | `apk del --purge pkg` | `xbps-remove -R pkg` |
| Search package | `apk search pkg` | `xbps-query -Rs pkg` |
| Package info | `apk info pkg` | `xbps-query -R pkg` |
| List installed | `apk info` | `xbps-query -l` |
| List files in pkg | `apk info -L pkg` | `xbps-query -f pkg` |
| Find package for file | `apk info -W /path/file` | `xbps-query -o /path/file` |
| Clean cache | `apk cache clean` | `xbps-remove -O` |
| Clean all cache | `apk cache clean -v` | `xbps-remove -OO` |
| Verify package | `apk verify` | `xbps-pkgdb -a` |
| Show policy/versions | `apk policy pkg` | `xbps-query -R pkg` |
| Add repository | Edit `/etc/apk/repositories` | Add `.conf` to `/etc/xbps.d/` |
| Virtual packages | `apk add --virtual name pkgs` | Not needed (manual tracking) |
| Fix broken | `apk fix` | `xbps-install -f` |

### Key Differences

```bash
# apk: Single command for everything
apk update && apk upgrade

# xbps: Separate index update + upgrade (or combined)
xbps-install -Su

# apk: Virtual packages for build deps
apk add --virtual build-deps gcc make cmake
# ... build ...
apk del build-deps

# xbps: Install build deps, remove manually after
xbps-install -S base-devel
# ... build ...
xbps-remove -R base-devel

# apk: No recommends/suggests, minimal deps
# xbps: Hard depends only, optional deps separate packages
```

### Repository Configuration

```bash
# Alpine: /etc/apk/repositories
# https://dl-cdn.alpinelinux.org/alpine/v3.20/main
# https://dl-cdn.alpinelinux.org/alpine/v3.20/community
# @edge https://dl-cdn.alpinelinux.org/alpine/edge/main

# RUSTOS: /usr/share/xbps.d/ + /etc/xbps.d/
# System repos (read-only):
ls /usr/share/xbps.d/
# 00-repository-main.conf
# 10-repository-nonfree.conf
# 20-repository-multilib.conf
# 30-repository-multilib-nonfree.conf

# User repos:
ls /etc/xbps.d/
# rustos.conf (RUSTOS specific)
# custom.conf (user added)
```

### Adding Repositories

```bash
# Alpine: Edit /etc/apk/repositories
# RUSTOS: Create .conf in /etc/xbps.d/

cat > /etc/xbps.d/extra.conf << 'EOF'
repository=https://extra.repo.org/current
EOF

xbps-install -S
```

### Package Naming Differences

| Alpine (apk) | RUSTOS/Void (xbps) |
|--------------|-------------------|
| `alpine-base` | `base-system` (implicit) |
| `build-base` | `base-devel` |
| `linux-lts` / `linux-virt` | `rustos-kernel` (hardened) |
| `linux-headers` | `linux-headers` |
| `musl-dev` | `musl-devel` (same) |
| `openssl-dev` | `openssl-devel` |
| `zlib-dev` | `zlib-devel` |
| `curl-dev` | `curl-devel` |
| `git` | `git` |
| `vim` | `vim` |
| `bash` | `bash` |
| `openrc` | `runit` (different init) |
| `busybox` | `busybox` (available but not default) |
| `busybox-suid` | `busybox` (suid built-in) |
| `docker` | `docker` |
| `podman` | `podman` |
| `flatpak` | `flatpak` |
| `gnome` | `gnome` (meta) |
| `kde` | `plasma-desktop` |
| `xorg-server` | `xorg-server` |
| `pipewire` | `pipewire` |
| `wireplumber` | `wireplumber` |

---

## Init System: OpenRC → runit

### Command Mapping

| OpenRC (Alpine) | runit (RUSTOS) |
|-----------------|----------------|
| `rc-update add svc` | `ln -s /etc/sv/svc /var/service/` |
| `rc-update del svc` | `rm /var/service/svc` |
| `rc-service svc start` | `sv up svc` |
| `rc-service svc stop` | `sv down svc` |
| `rc-service svc restart` | `sv restart svc` |
| `rc-service svc status` | `sv status svc` |
| `rc-status` | `sv status /var/service/*` |
| `rc-update show` | `ls -l /var/service/` |
| `/etc/init.d/svc` | `/etc/sv/svc/run` |

### Service Directory Structure

```bash
# OpenRC: /etc/init.d/<service> (shell script with start/stop functions)
# runit: /etc/sv/<service>/
#   ├── run          # Executable start script (daemon in foreground)
#   ├── finish       # Optional stop script
#   └── conf         # Environment variables

# OpenRC example (/etc/init.d/nginx):
#!/sbin/openrc-run
name="nginx"
command="/usr/sbin/nginx"
command_args="-g 'daemon off;'"
pidfile="/run/nginx/nginx.pid"

# runit example (/etc/sv/nginx/run):
#!/bin/sh
exec nginx -g "daemon off;" 2>&1
```

### Common Service Mappings

| Alpine (OpenRC) | RUSTOS (runit) |
|-----------------|----------------|
| `networking` / `NetworkManager` | `NetworkManager` |
| `sshd` | `sshd` |
| `docker` | `docker` |
| `chronyd` | `chronyd` |
| `crond` | `cronie` |
| `acpid` | `acpid` |
| `dbus` | `dbus` |
| `seatd` | `seatd` |
| `pipewire` | `wireplumber` (global) |
| `gdm` / `sddm` / `lightdm` | Same name |
| `local` (local.start) | Custom runit services |
| `iptables` / `ip6tables` | `nftables` |

### Enabling Services

```bash
# Alpine: rc-update add docker default; rc-service docker start
# RUSTOS:
xbps-install -S docker
ln -s /etc/sv/docker /var/service/
usermod -aG docker $USER

# Check status
sv status docker
```

### Runlevels

```bash
# Alpine: default, boot, sysinit, shutdown
# runit: Single runlevel (default 2), services start in parallel

# Check current
runlevel
# N 2

# runit doesn't have multiple runlevels like OpenRC
# All enabled services start at boot
```

---

## libc: musl Compatibility

Both Alpine and RUSTOS use **musl libc**, which provides good compatibility for static/standalone binaries.

### What Works
- Static binaries built on Alpine often run on RUSTOS
- Go/Rust static binaries work on both
- musl-specific patches often apply to both

### Differences
| Aspect | Alpine | RUSTOS |
|--------|--------|--------|
| musl version | Latest stable | Latest stable (synced) |
| Headers | `/usr/include/` | `/usr/include/` |
| Dynamic linker | `/lib/ld-musl-x86_64.so.1` | Same |
| Static linking | Default for many packages | Available, not default |
| Compatibility libs | `libc6-compat` (glibc) | `glibc` package available |

### glibc Compatibility Layer

```bash
# Alpine: apk add libc6-compat (partial glibc)
# RUSTOS: Full glibc available
xbps-install -S glibc

# Use for proprietary binaries requiring glibc
# Steam, games, some Node.js native modules
```

---

## Core Utilities: BusyBox → GNU coreutils

### Default Differences

| Utility | Alpine (BusyBox) | RUSTOS (GNU coreutils) |
|---------|------------------|------------------------|
| `ls` | BusyBox (limited flags) | GNU (full flags) |
| `cp`/`mv`/`rm` | BusyBox | GNU |
| `grep` | BusyBox | GNU |
| `sed` | BusyBox | GNU |
| `awk` | BusyBox | gawk (GNU) |
| `find` | BusyBox | GNU findutils |
| `tar` | BusyBox | GNU tar |
| `ps` | BusyBox | procps-ng |
| `top` | BusyBox | procps-ng / htop |
| `sh` | BusyBox ash | bash (default) |
| `vi` | BusyBox vi | vim |

### Implications

```bash
# Scripts written for BusyBox may need adjustment
# BusyBox: ls -l (no --color=auto)
# GNU: ls -l --color=auto

# BusyBox: grep -r (no --include)
# GNU: grep -r --include="*.txt"

# Shebang compatibility:
#!/bin/sh  # Works on both (ash on Alpine, bash on RUSTOS)
# But bashisms in /bin/sh script will fail on Alpine

# Recommendation: Use #!/bin/bash for bash scripts
# Or install busybox on RUSTOS for testing:
xbps-install -S busybox
```

### Installing BusyBox on RUSTOS

```bash
xbps-install -S busybox

# Use busybox explicitly
busybox ls -l
busybox sh script.sh

# Or replace coreutils (not recommended)
# xbps-remove coreutils && xbps-install busybox  # Breaks things!
```

---

## Configuration File Mapping

| Alpine | RUSTOS |
|--------|--------|
| `/etc/hostname` | `/etc/hostname` |
| `/etc/hosts` | `/etc/hosts` |
| `/etc/resolv.conf` | `/etc/resolv.conf` (managed by NetworkManager) |
| `/etc/network/interfaces` | NetworkManager (nmcli) |
| `/etc/apk/repositories` | `/etc/xbps.d/*.conf` |
| `/etc/inittab` | N/A (runit) |
| `/etc/rc.conf` | `/etc/rc.conf` (KEYMAP, FONT, etc.) |
| `/etc/conf.d/*` | `/etc/sv/*/conf` |
| `/etc/fstab` | `/etc/fstab` |
| `/etc/passwd` / `/etc/group` | Same |
| `/etc/shadow` | Same |
| `/etc/sudoers` | Same |
| `/etc/ssh/sshd_config` | Same |
| `/etc/chrony/chrony.conf` | Same |
| `/etc/default/grub` | Same |

### Network Configuration

```bash
# Alpine: /etc/network/interfaces
# auto eth0
# iface eth0 inet dhcp

# RUSTOS: NetworkManager
xbps-install -S NetworkManager
ln -s /etc/sv/NetworkManager /var/service/

nmcli con add type ethernet ifname eth0 con-name wired
nmcli con up wired

# Static
nmcli con mod wired ipv4.addresses 192.168.1.100/24
nmcli con mod wired ipv4.gateway 192.168.1.1
nmcli con mod wired ipv4.dns "1.1.1.1 8.8.8.8"
nmcli con mod wired ipv4.method manual
```

### Locale/Keymap

```bash
# Alpine: setup-keymap, setup-timezone
# RUSTOS:

# Keymap
echo "KEYMAP=us" >> /etc/rc.conf
# Or: loadkeys us (immediate)

# Timezone
ln -sf /usr/share/zoneinfo/America/New_York /etc/localtime

# Locale
echo "en_US.UTF-8 UTF-8" >> /etc/default/libc-locales
xbps-reconfigure -f glibc-locales
```

---

## Migration Checklist

```bash
# 1. Backup Alpine
#    - /etc/ configs
#    - /home/ data
#    - Package list: apk info > ~/alpine-packages.txt
#    - Enabled services: rc-update show > ~/services.txt
#    - Local scripts: /etc/local.d/

# 2. Convert package list
#    Many packages have same names
#    Use xbps-query -Rs to verify

# 3. Install RUSTOS base

# 4. Restore configurations
#    - /etc/fstab (verify UUIDs)
#    - /etc/hostname
#    - /etc/ssh/sshd_config
#    - ~/.ssh/, ~/.gnupg/, ~/.config/

# 5. Install packages
xbps-install -S $(cat ~/mapped-packages.txt)

# 6. Enable services (OpenRC → runit mapping)

# 7. Configure NetworkManager

# 8. Set up locale/keymap/timezone

# 9. Set user groups
usermod -aG video,audio,input,render,kvm,docker,flatpak,wheel $USER

# 10. Update bootloader
rustos-boot-update

# 11. Reboot
reboot
```

---

## Troubleshooting

### Package Not Found
```bash
# Check alternative names
xbps-query -Rs <partial-name>

# Common differences:
# build-base → base-devel
# linux-lts → rustos-kernel (kernel package)
# openrc → runit (different init)
# busybox → busybox (available but not default)
# libc6-compat → glibc (full glibc)
# doas → doas (same) or sudo
```

### Service Won't Start
```bash
# Check run script
cat /etc/sv/<service>/run

# Run manually
/etc/sv/<service>/run

# Check logs
sv log <service>
```

### Shell Script Compatibility
```bash
# Test with bash explicitly
bash script.sh

# Install busybox for testing
xbps-install -S busybox
busybox sh script.sh

# Fix shebangs
# #!/bin/sh → #!/bin/bash (if using bashisms)
# Or make POSIX compliant
```

### Missing Firmware
```bash
xbps-install -S linux-firmware
rustos-mkinitcpio
rustos-boot-update
```

### Static Binary Issues
```bash
# Alpine static binary on RUSTOS:
# Should work if purely musl-linked
# Check: ldd binary  # Should show musl

# If needs glibc:
xbps-install -S glibc
# Or use container
podman run -it --rm -v $(pwd):/data alpine:latest /data/binary
```

### Container/Podman
```bash
# Podman works similarly
# Rootless: same setup
# systemd → runit for auto-start
podman generate systemd --name mycontainer > /etc/sv/mycustom/run
# Edit to run podman directly
```

---

## Quick Reference Card

```
ALPINE COMMAND          →  RUSTOS EQUIVALENT
────────────────────────────────────────────────────────────
apk update              →  xbps-install -S
apk upgrade             →  xbps-install -Su
apk add pkg             →  xbps-install -S pkg
apk del pkg             →  xbps-remove pkg
apk del --purge pkg     →  xbps-remove -R pkg
apk search pkg          →  xbps-query -Rs pkg
apk info pkg            →  xbps-query -R pkg
apk info -L pkg         →  xbps-query -f pkg
apk info -W file        →  xbps-query -o file
apk cache clean         →  xbps-remove -O
rc-update add svc       →  ln -s /etc/sv/svc /var/service/
rc-service svc start    →  sv up svc
rc-service svc status   →  sv status svc
rc-status               →  sv status /var/service/*
setup-keymap            →  echo "KEYMAP=xx" >> /etc/rc.conf
setup-timezone          →  ln -sf /usr/share/zoneinfo/... /etc/localtime
```

---

## Resources

- [RUSTOS Installation Guide](../installation.md)
- [RUSTOS Package Management](../package-management.md)
- [Void Linux Handbook](https://docs.voidlinux.org/) (RUSTOS base)
- [xbps Manual](https://man.voidlinux.org/xbps-install.1.html)
- [runit Documentation](http://smarden.org/runit/)
- [Alpine Linux Wiki](https://wiki.alpinelinux.org/)
- [musl libc](https://musl.libc.org/)