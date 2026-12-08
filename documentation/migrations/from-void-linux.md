# Migration Guide: From Void Linux to RUSTOS

## Overview

RUSTOS is based on Void Linux and uses the same **xbps** package manager, **runit** init system, and repository structure. This makes migration straightforward with minimal friction.

---

## Package Manager (xbps) - Fully Compatible

### What's the Same
| Command | Void Linux | RUSTOS |
|---------|------------|--------|
| Install package | `xbps-install -S pkg` | `xbps-install -S pkg` |
| Remove package | `xbps-remove pkg` | `xbps-remove pkg` |
| Update system | `xbps-install -Su` | `xbps-install -Su` |
| Search package | `xbps-query -Rs pkg` | `xbps-query -Rs pkg` |
| List installed | `xbps-query -l` | `xbps-query -l` |
| Package info | `xbps-query -R pkg` | `xbps-query -R pkg` |
| Verify package | `xbps-pkgdb -a` | `xbps-pkgdb -a` |
| Clean cache | `xbps-remove -O` | `xbps-remove -O` |

### RUSTOS Enhancements
```bash
# RUSTOS provides additional convenience wrappers
rustos-install <package>        # Smart install with dependency resolution
rustos-update                   # Full system update + firmware
rustos-clean                    # Clean cache + orphaned packages
```

---

## Service Management (runit) - Fully Compatible

### Service Directories
| Void Linux | RUSTOS |
|------------|--------|
| `/etc/sv/` | `/etc/sv/` (identical) |
| `/var/service/` | `/var/service/` (identical) |
| `/run/runit/` | `/run/runit/` (identical) |

### Service Commands
```bash
# Enable service (identical)
ln -s /etc/sv/<service> /var/service/

# Disable service (identical)
rm /var/service/<service>

# Service status
sv status <service>
sv up <service>
sv down <service>
sv restart <service>

# RUSTOS additions
rustos-service enable <service>   # Enable + start
rustos-service disable <service>  # Stop + disable
rustos-service list               # List all services with status
```

### Default Services Comparison
| Service | Void Linux | RUSTOS |
|---------|------------|--------|
| dhcpcd | Enabled | Enabled (NetworkManager optional) |
| dbus | Enabled | Enabled |
| polkitd | Optional | Enabled |
| seatd | Optional | Enabled (Wayland) |
| bluetoothd | Optional | Enabled |
| pipewire | Optional | Enabled (default audio) |

---

## Repository Configuration

### Repository Files
| Void Linux | RUSTOS |
|------------|--------|
| `/usr/share/xbps.d/` | `/usr/share/xbps.d/` (base repos) |
| `/etc/xbps.d/` | `/etc/xbps.d/` (user overrides) |

### Default Repositories (identical)
```bash
# /usr/share/xbps.d/00-repository-main.conf
repository=https://repo-default.voidlinux.org/current

# /usr/share/xbps.d/10-repository-nonfree.conf
repository=https://repo-default.voidlinux.org/current/nonfree

# /usr/share/xbps.d/20-repository-multilib.conf
repository=https://repo-default.voidlinux.org/current/multilib

# /usr/share/xbps.d/30-repository-multilib-nonfree.conf
repository=https://repo-default.voidlinux.org/current/multilib/nonfree
```

### RUSTOS Additional Repositories
```bash
# /etc/xbps.d/rustos.conf (auto-generated)
repository=https://pkg.rustos.org/current/main
repository=https://pkg.rustos.org/current/extra
repository=https://pkg.rustos.org/current/rust
```

### Switching Mirrors
```bash
# Void Linux method (works on RUSTOS)
mkdir -p /etc/xbps.d
cp /usr/share/xbps.d/*.conf /etc/xbps.d/
# Edit /etc/xbps.d/*.conf to change mirror

# RUSTOS helper
rustos-mirror select          # Interactive mirror selector
rustos-mirror fastest         # Auto-select fastest mirror
```

---

## Configuration File Locations

### System Configuration (identical)
| Configuration | Location |
|---------------|----------|
| Hostname | `/etc/hostname` |
| Locale | `/etc/default/libc-locales` |
| Keymap | `/etc/rc.conf` (KEYMAP=) |
| Timezone | `/etc/localtime` (symlink) |
| Network | `/etc/NetworkManager/` or `/etc/rc.conf` |
| fstab | `/etc/fstab` |
| sudoers | `/etc/sudoers` |

### RUSTOS-Specific Configurations
| Configuration | Location |
|---------------|----------|
| RUSTOS version | `/etc/rustos-release` |
| Hardware profile | `/etc/rustos/hardware.conf` |
| Boot parameters | `/etc/rustos/boot.conf` |
| Theme/branding | `/etc/rustos/branding.conf` |
| Auto-login | `/etc/rustos/autologin.conf` |

### User Configuration (identical)
```
~/.bashrc / ~/.zshrc      # Shell config
~/.config/                # XDG config home
~/.local/share/           # XDG data home
```

---

## Key Differences to Know

### 1. Kernel
```bash
# Void Linux: linux<version> packages
# RUSTOS: rustos-kernel (custom hardened kernel)
# Check kernel
uname -r
# Output: 6.x.x-rustos-hardened
```

### 2. Initramfs
```bash
# Void: update-grub / xbps-reconfigure -fa
# RUSTOS:
rustos-mkinitcpio           # Regenerate initramfs
rustos-boot-update          # Update bootloader
```

### 3. User Groups (RUSTOS adds)
```bash
# Additional default groups in RUSTOS
usermod -aG video,audio,input,render,kvm,docker,flatpak <user>
```

### 4. Flatpak Integration
```bash
# Pre-configured in RUSTOS
flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak remote-add --if-not-exists rustos-apps https://apps.rustos.org/flatpak
```

---

## Migration Checklist

```bash
# 1. Backup your configs
tar -czf ~/void-backup-$(date +%Y%m%d).tar.gz /etc/ ~/.config/

# 2. Install RUSTOS (see installation guide)

# 3. Restore compatible configs
#    - /etc/fstab (review UUIDs)
#    - /etc/hostname
#    - ~/.config/* (user configs)

# 4. Reinstall packages
#    Export package list from Void:
xbps-query -l | awk '{print $2}' > ~/void-packages.txt

#    Install on RUSTOS:
xargs -a ~/void-packages.txt xbps-install -S

# 5. Enable services
#    Compare /var/service/ between systems

# 6. Update bootloader
rustos-boot-update

# 7. Reboot
reboot
```

---

## Troubleshooting

### Package Conflicts
```bash
# If xbps complains about conflicts
xbps-install -Su --force
# Or remove conflicting packages first
xbps-remove -R <conflicting-package>
```

### Service Failures
```bash
# Check service logs
sv log <service>
# Or use RUSTOS journal
rustos-journal -u <service>
```

### Network Issues
```bash
# RUSTOS uses NetworkManager by default
nmcli device status
nmcli connection show

# If using dhcpcd (Void style)
sv status dhcpcd
```

### Locale Not Generating
```bash
# RUSTOS uses musl libc locales
echo "en_US.UTF-8 UTF-8" >> /etc/default/libc-locales
xbps-reconfigure -f glibc-locales
```

---

## Resources

- [RUSTOS Installation Guide](../installation.md)
- [RUSTOS Package Management](../package-management.md)
- [Void Linux Handbook](https://docs.voidlinux.org/)
- [xbps Manual](https://man.voidlinux.org/xbps-install.1.html)
- [runit Documentation](http://smarden.org/runit/)