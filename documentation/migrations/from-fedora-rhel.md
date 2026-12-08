# Migration Guide: From Fedora/RHEL to RUSTOS

## Overview

Fedora/RHEL and RUSTOS differ in:
- **Package manager**: dnf/rpm → xbps
- **Init system**: systemd → runit
- **Package format**: .rpm → .xbps
- **Security**: SELinux → AppArmor/Landlock
- **Release model**: Fixed releases (6-12 months) → Rolling release

---

## Package Manager: dnf → xbps

### Command Mapping Table

| Task | Fedora/RHEL (dnf) | RUSTOS (xbps) |
|------|-------------------|---------------|
| Update package index | `dnf check-update` | `xbps-install -S` |
| Upgrade packages | `dnf upgrade` | `xbps-install -Su` |
| Install package | `dnf install pkg` | `xbps-install -S pkg` |
| Remove package | `dnf remove pkg` | `xbps-remove pkg` |
| Remove + deps | `dnf autoremove` | `xbps-remove -Oo` |
| Search package | `dnf search pkg` | `xbps-query -Rs pkg` |
| Package info (repo) | `dnf info pkg` | `xbps-query -R pkg` |
| Package info (local) | `rpm -qi pkg` | `xbps-query -p pkg` |
| List installed | `dnf list installed` | `xbps-query -l` |
| List files in pkg | `rpm -ql pkg` | `xbps-query -f pkg` |
| Find package for file | `rpm -qf /path/file` | `xbps-query -o /path/file` |
| Clean cache | `dnf clean all` | `xbps-remove -OO` |
| Verify package | `rpm -V pkg` | `xbps-pkgdb -a` |
| Download .rpm | `dnf download pkg` | `xbps-fetch pkg` |
| Install local .rpm | `dnf install ./pkg.rpm` | `xbps-install ./pkg.xbps` |
| Reinstall package | `dnf reinstall pkg` | `xbps-install -f pkg` |
| List repos | `dnf repolist` | `xbps-query -L` |
| Enable repo | `dnf config-manager --set-enabled repo` | Edit `/etc/xbps.d/*.conf` |
| Module streams | `dnf module list` | Not applicable |
| Group install | `dnf group install "Group"` | Meta-packages (e.g., `base-devel`) |

### Key Differences

```bash
# dnf: Modular streams, groups, transaction history
dnf module install nodejs:18
dnf group install "Development Tools"
dnf history undo 5

# xbps: Simpler, no modules/groups
xbps-install -S nodejs
xbps-install -S base-devel
# No transaction history undo (use backups/snapshots)

# dnf: Weak dependencies (Recommends, Supplements)
dnf install --setopt=install_weak_deps=False pkg

# xbps: Only hard depends
# Optional deps handled via separate packages or manual install
```

### Repository Configuration

```bash
# Fedora/RHEL: /etc/yum.repos.d/*.repo
# RUSTOS: /usr/share/xbps.d/ (system) + /etc/xbps.d/ (user)

# Fedora repo example:
# [fedora]
# name=Fedora $releasever - $basearch
# metalink=https://mirrors.fedoraproject.org/metalink?repo=fedora-$releasever&arch=$basearch
# enabled=1

# RUSTOS repos (auto-configured):
# /usr/share/xbps.d/00-repository-main.conf
repository=https://repo-default.voidlinux.org/current

# /etc/xbps.d/rustos.conf
repository=https://pkg.rustos.org/current/main
repository=https://pkg.rustos.org/current/extra
repository=https://pkg.rustos.org/current/rust
```

### Adding Third-Party Repositories (RPM Fusion, COPR)

```bash
# Fedora: dnf install https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm
# RUSTOS: Add to /etc/xbps.d/

# Example: Custom repo
cat > /etc/xbps.d/custom.conf << 'EOF'
repository=https://custom.repo.org/current
EOF

# For signed repos:
# repository=https://custom.repo.org/current
# signed-by=/etc/xbps.d/keys/custom.pub
```

### Package Naming Differences

| Fedora/RHEL | RUSTOS/Void |
|-------------|-------------|
| `@development-tools` / `gcc make cmake` | `base-devel` |
| `kernel-devel` | `linux-headers` |
| `kernel-headers` | `linux-headers` (same package) |
| `glibc-devel` | `glibc-devel` |
| `openssl-devel` | `openssl-devel` |
| `systemd-devel` | `elogind-devel` (runit uses elogind) |
| `NetworkManager` | `NetworkManager` |
| `firewalld` | `nftables` (no firewalld) |
| `selinux-policy` | Not used (AppArmor/Landlock) |
| `dnf` / `yum` | `xbps-install` |
| `rpm` | `xbps-query` / `xbps-install` |
| `flatpak` | `flatpak` (same) |
| `podman` | `podman` (same) |
| `toolbox` | `distrobox` (similar) |

---

## Service Management: systemd → runit

### Command Mapping

| systemd (Fedora/RHEL) | runit (RUSTOS) |
|----------------------|----------------|
| `systemctl enable svc` | `ln -s /etc/sv/svc /var/service/` |
| `systemctl disable svc` | `rm /var/service/svc` |
| `systemctl start svc` | `sv up svc` |
| `systemctl stop svc` | `sv down svc` |
| `systemctl restart svc` | `sv restart svc` |
| `systemctl status svc` | `sv status svc` |
| `systemctl is-active svc` | `sv status svc` |
| `journalctl -u svc` | `sv log svc` or `rustos-journal -u svc` |
| `systemctl daemon-reload` | Not needed |
| `systemctl mask svc` | `touch /etc/sv/svc/down` |
| `systemctl --user` | Not applicable |

### Service Directory Structure

```bash
# systemd: /usr/lib/systemd/system/*.service
# runit: /etc/sv/<service>/
#   ├── run          # Executable start script
#   ├── finish       # Optional stop script
#   ├── conf         # Environment variables
#   └── check        # Health check

# Example: /etc/sv/docker/run
#!/bin/sh
exec dockerd 2>&1
```

### Common Service Mappings

| Fedora/RHEL Service | RUSTOS Service |
|--------------------|----------------|
| `NetworkManager` | `NetworkManager` |
| `sshd` | `sshd` |
| `docker` | `docker` |
| `podman` (socket) | `podman` (socket) |
| `chronyd` | `chronyd` |
| `firewalld` | `nftables` (different!) |
| `bluetooth` | `bluetoothd` |
| `cups` | `cupsd` |
| `crond` | `cronie` |
| `atd` | `atd` |
| `acpid` | `acpid` |
| `thermald` | `thermald` |
| `tlp` | `tlp` |
| `dbus-daemon` | `dbus` |
| `polkit` | `polkitd` |
| `accounts-daemon` | `accounts-daemon` |
| `gdm` / `sddm` | Same name |
| `rngd` | `rngd` |

### Enabling Services

```bash
# Fedora: systemctl enable --now docker
# RUSTOS:
xbps-install -S docker
ln -s /etc/sv/docker /var/service/
usermod -aG docker $USER

# Check status
sv status docker
```

### Firewall: firewalld → nftables

```bash
# Fedora: firewall-cmd --add-port=80/tcp --permanent
# RUSTOS: nftables

# Install
xbps-install -S nftables
ln -s /etc/sv/nftables /var/service/

# Basic config (/etc/nftables.conf)
#!/usr/sbin/nft -f

flush ruleset

table inet filter {
    chain input {
        type filter hook input priority 0; policy drop;
        iif "lo" accept
        ct state established,related accept
        tcp dport { 22, 80, 443 } accept
        icmp type echo-request accept
    }
    chain forward {
        type filter hook forward priority 0; policy drop;
    }
    chain output {
        type filter hook output priority 0; policy accept;
    }
}

# Apply
nft -f /etc/nftables.conf
```

---

## Package Format: .rpm → .xbps

### Structure Comparison

```
# .rpm package:
pkg.rpm (cpio archive with metadata)
├── Header (metadata, dependencies, scripts)
├── Payload (files, compressed)
│   ├── usr/bin/
│   ├── etc/
│   └── ...
└── Scripts: %pre, %post, %preun, %postun, %pretrans, %posttrans

# .xbps package:
pkg.xbps (single compressed archive)
├── metadata.plist     # Package info (plist)
├── files/             # File list with permissions
└── payload/           # Actual files
```

### Key Differences

| Aspect | .rpm | .xbps |
|--------|------|-------|
| Scripts | %pre, %post, %preun, %postun, %trigger | Template hooks (pre-install, post-install, etc.) |
| Dependencies | Requires, Recommends, Suggests, Supplements | depends (hard only) |
| File triggers | %triggerin, %triggerun | xbps triggers |
| Macros | %define, %{macro} | Template variables |
| Spec file | .spec | template (shell script) |
| Build system | rpmbuild | xbps-src (chroot) |

### Converting RPM to XBPS (Not Recommended)

```bash
# Don't convert - use native packages
# Instead:

# 1. Check RUSTOS repos
xbps-query -Rs <name>

# 2. Check void-packages
rustos-pkg search <name>

# 3. Build from source
cd void-packages
./xbps-src pkg <name>

# 4. Use Flatpak
flatpak install flathub <app>

# 5. Use COPR-like: Build in Copr, install .rpm via alien (last resort)
# alien -r package.rpm  # Converts to .deb, not .xbps
```

---

## Security: SELinux → AppArmor / Landlock

### SELinux (Fedora/RHEL) vs RUSTOS

| SELinux | RUSTOS |
|---------|--------|
| Mandatory Access Control (MAC) | AppArmor (MAC) + Landlock (sandboxing) |
| Labels on files/processes | Path-based profiles |
| `semanage`, `setsebool`, `restorecon` | `aa-enforce`, `aa-complain`, `apparmor_parser` |
| `/etc/selinux/config` | `/etc/apparmor/` |
| Booleans (`getsebool -a`) | Profile tuning |
| `audit2allow` for policy generation | `aa-logprof` for profile generation |

### AppArmor in RUSTOS

```bash
# Install
xbps-install -S apparmor apparmor-profiles
ln -s /etc/sv/apparmor /var/service/

# Check status
aa-status

# Profiles in /etc/apparmor.d/
# Enforce mode
aa-enforce /etc/apparmor.d/usr.bin.firefox

# Complain mode (learning)
aa-complain /etc/apparmor.d/usr.bin.firefox

# Generate profile from logs
aa-logprof

# Disable specific profile
ln -s /etc/apparmor.d/usr.bin.firefox /etc/apparmor.d/disable/
apparmor_parser -R /etc/apparmor.d/usr.bin.firefox
```

### Landlock (Linux 5.13+)

```bash
# Landlock is built into kernel, used by applications
# No configuration needed - apps opt-in
# Examples: Flatpak, Chrome/Firefox sandbox, custom apps

# Check support
grep -i landlock /proc/filesystems
# Or: lsm.lsm=landlock in kernel cmdline
```

### Migrating SELinux Policies

```bash
# No direct conversion - different models
# Approach:

# 1. Use AppArmor upstream profiles
#    Most common services have profiles in apparmor-profiles package

# 2. Generate custom profiles
#    Run app in complain mode, exercise functionality, then aa-logprof

# 3. For containers (podman/docker)
#    SECCOMP profiles still work
#    podman run --security-opt seccomp=profile.json ...

# 4. For system services
#    Check if AppArmor profile exists
ls /etc/apparmor.d/ | grep <service>
```

---

## Configuration File Mapping

| Fedora/RHEL | RUSTOS |
|-------------|--------|
| `/etc/hostname` | `/etc/hostname` |
| `/etc/locale.conf` | `/etc/default/libc-locales` |
| `/etc/vconsole.conf` | `/etc/rc.conf` (KEYMAP=, FONT=) |
| `/etc/sysconfig/network-scripts/` | NetworkManager (nmcli) |
| `/etc/chrony.conf` | `/etc/chrony/chrony.conf` |
| `/etc/firewalld/` | `/etc/nftables.conf` |
| `/etc/selinux/config` | N/A (AppArmor) |
| `/etc/fstab` | `/etc/fstab` |
| `/etc/sudoers` | `/etc/sudoers` |
| `/etc/ssh/sshd_config` | `/etc/ssh/sshd_config` |
| `/etc/docker/daemon.json` | `/etc/docker/daemon.json` |
| `/etc/default/grub` | `/etc/default/grub` |
| `/etc/dnf/dnf.conf` | `/etc/xbps.d/*.conf` |
| `/etc/yum.repos.d/` | `/etc/xbps.d/` |

### Network Configuration

```bash
# Fedora: NetworkManager (keyfile) or legacy ifcfg
# RUSTOS: NetworkManager

# Install
xbps-install -S NetworkManager
ln -s /etc/sv/NetworkManager /var/service/

# Configure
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

### SELinux → AppArmor for Services

```bash
# Fedora: semanage fcontext -a -t httpd_sys_content_t "/web(/.*)?"
# RUSTOS: AppArmor profile for nginx/apache

# Example: Custom nginx profile
cat > /etc/apparmor.d/usr.sbin.nginx << 'EOF'
#include <tunables/global>

/usr/sbin/nginx {
  #include <abstractions/base>
  #include <abstractions/networking>
  
  capability setgid,
  capability setuid,
  capability dac_override,
  
  /usr/sbin/nginx mr,
  /etc/nginx/** r,
  /var/log/nginx/** w,
  /var/www/** r,
  /run/nginx.pid rw,
}
EOF

apparmor_parser -r /etc/apparmor.d/usr.sbin.nginx
aa-enforce /etc/apparmor.d/usr.sbin.nginx
```

---

## Release Model: Fixed Releases → Rolling

### Update Differences

| Fedora/RHEL | RUSTOS |
|-------------|--------|
| `dnf upgrade` = within release | `xbps-install -Su` = always latest |
| Major upgrade: `dnf system-upgrade` | No major upgrades, continuous |
| EOL: 13 months (Fedora), 10 years (RHEL) | No EOL, rolling |
| Kernel updates: rebased per release | Kernel updates: frequent, hardened |
| Third-party: RPM Fusion, COPR, EPEL | void-packages, Flatpak, native |

### Best Practices

```bash
# 1. Update frequently (weekly)
xbps-install -Su

# 2. Read news
rustos-news

# 3. Handle config merges
find /etc -name "*.new" -exec sh -c 'diff -u "${1%.new}" "$1"' _ {} \;

# 4. Reboot on kernel update
rustos-boot-update && reboot

# 5. Use Btrfs/ZFS snapshots for safety
# timeshift, snapper, btrfs-assistant
```

---

## Migration Checklist

```bash
# 1. Backup Fedora/RHEL
#    - /etc/ configs
#    - /home/ data
#    - Package list: dnf list installed > ~/fedora-packages.txt
#    - Enabled services: systemctl list-unit-files --state=enabled > ~/services.txt
#    - SELinux status: getenforce, semanage boolean -l

# 2. Convert package list
#    Map names (many same, some different)
#    Use xbps-query -Rs to verify

# 3. Install RUSTOS base

# 4. Restore configs
#    - /etc/fstab (check UUIDs)
#    - /etc/hostname
#    - /etc/ssh/sshd_config
#    - ~/.ssh/, ~/.gnupg/, ~/.config/

# 5. Install packages
xbps-install -S $(cat ~/mapped-packages.txt)

# 6. Enable services (systemd → runit mapping)

# 7. Configure firewall (firewalld → nftables)

# 8. Set up AppArmor profiles for custom services

# 9. Configure NetworkManager

# 10. Set user groups
usermod -aG video,audio,input,render,kvm,docker,flatpak,wheel $USER

# 11. Update bootloader
rustos-boot-update

# 12. Reboot
reboot
```

---

## Troubleshooting

### Package Not Found
```bash
# Check alternative names
xbps-query -Rs <partial-name>

# Common differences:
# kernel-devel → linux-headers
# firewalld → nftables (different tool)
# selinux-policy → apparmor
# dnf-plugins-core → Not needed
# subscription-manager → Not needed
# cockpit → Not in base (install separately)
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

### Firewall Issues
```bash
# Check nftables rules
nft list ruleset

# Verify service
sv status nftables

# Test connectivity
nc -zv host port
```

### AppArmor Denials
```bash
# Check denials
dmesg -T | grep apparmor
# Or
aa-notify -p

# Generate profile
aa-logprof

# Temporarily disable
aa-disable /etc/apparmor.d/profile.name
```

### Missing Firmware
```bash
xbps-install -S linux-firmware
rustos-mkinitcpio
rustos-boot-update
```

### Container/Podman Issues
```bash
# Podman works similarly
# Rootless: same
# systemd integration: use podman generate systemd → runit service
podman generate systemd --name mycontainer > /etc/sv/mycustom/run
# Edit to run via podman directly
```

---

## Quick Reference Card

```
FEDORA/RHEL COMMAND     →  RUSTOS EQUIVALENT
────────────────────────────────────────────────────────────
dnf upgrade             →  xbps-install -Su
dnf install pkg         →  xbps-install -S pkg
dnf remove pkg          →  xbps-remove pkg
dnf autoremove          →  xbps-remove -Oo
dnf search pkg          →  xbps-query -Rs pkg
dnf info pkg            →  xbps-query -R pkg
rpm -ql pkg             →  xbps-query -f pkg
rpm -qf file            →  xbps-query -o file
dnf clean all           →  xbps-remove -OO
rpm -V pkg              →  xbps-pkgdb -a
systemctl enable svc    →  ln -s /etc/sv/svc /var/service/
systemctl start svc     →  sv up svc
systemctl status svc    →  sv status svc
journalctl -u svc       →  sv log svc
firewall-cmd --add-port →  nft add rule ...
semanage fcontext -a    →  AppArmor profile
restorecon -R           →  AppArmor reload
dnf system-upgrade      →  xbps-install -Su (continuous)
```

---

## Resources

- [RUSTOS Installation Guide](../installation.md)
- [RUSTOS Package Management](../package-management.md)
- [Void Linux Handbook](https://docs.voidlinux.org/) (RUSTOS base)
- [xbps Manual](https://man.voidlinux.org/xbps-install.1.html)
- [runit Documentation](http://smarden.org/runit/)
- [AppArmor Documentation](https://apparmor.net/)
- [nftables Documentation](https://wiki.nftables.org/)
- [Fedora Docs](https://docs.fedoraproject.org/)
- [RHEL Documentation](https://access.redhat.com/documentation/)