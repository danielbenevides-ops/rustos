# RustOS Recovery - Tools Index

## Overview

This document provides a complete index of all recovery tools, their locations, and usage.

## Scripts Directory (`scripts/`)

These are installed to `/usr/local/bin/` in the live ISO.

| Script | Purpose | Main Command |
|--------|---------|--------------|
| `boot-repair.sh` | Bootloader repair (GRUB, systemd-boot, UEFI) | `boot-repair` |
| `partition-recovery.sh` | Partition table & file recovery | `partition-recovery` |
| `fs-repair.sh` | Filesystem repair (ext4, btrfs, zfs, xfs, f2fs) | `fs-repair` |
| `password-reset.sh` | Password reset via chroot | `password-reset` |
| `pkgdb-recovery.sh` | xbps package database recovery | `pkgdb-recovery` |
| `config-backup.sh` | Config backup/restore (etckeeper, timeshift) | `config-backup` |
| `disaster-recovery.sh` | Bare metal restore, disk imaging | `disaster-recovery` |
| `netboot-setup.sh` | PXE, iPXE, netboot.xyz setup | `netboot-setup` |
| `auto-recovery.sh` | Ansible + shell automation | `auto-recovery` |
| `recovery-menu.sh` | Interactive main menu | `recovery-menu` |

## Tools Directory (`tools/`)

Utility scripts for ISO management (not installed in ISO).

| Script | Purpose |
|--------|---------|
| `usb-writer.sh` | Write ISO to USB drive with verification |
| `verify-checksums.sh` | Verify ISO checksums (SHA256, SHA512, MD5) |
| `mount-iso.sh` | Mount ISO for inspection (read-only or read-write) |
| `extract-kernel.sh` | Extract kernel, initramfs, squashfs from ISO |
| `customize-iso.sh` | Customize ISO (add scripts, configs, kernel params) |
| `test-iso.sh` | Test ISO in QEMU (BIOS/UEFI, various options) |

## Ansible Playbooks (`ansible/`)

| Playbook | Purpose |
|----------|---------|
| `full-system-recovery.yml` | Complete automated recovery |
| `boot-repair.yml` | Bootloader repair only |
| `filesystem-repair.yml` | Filesystem repair only |
| `password-reset.yml` | Password reset only |
| `disaster-recovery.yml` | Bare metal restore |
| `config-backup.yml` | Config backup/restore |
| `netboot-setup.yml` | PXE server setup |
| `master-recovery.yml` | Master playbook (all tasks) |
| `tasks/*.yml` | Reusable task includes |
| `templates/*.j2` | Jinja2 templates for configs |

## PXE/Netboot Files (`pxe/`)

| File | Purpose |
|------|---------|
| `pxelinux.cfg/default` | Syslinux PXE menu |
| `ipxe-embed.ipxe` | iPXE embedded script |
| `dnsmasq-pxe.conf` | dnsmasq DHCP/TFTP config |
| `nginx-netboot.conf` | nginx HTTP server config |

## Configuration Files (`configs/`)

| File | Purpose |
|------|---------|
| `recovery.conf` | Main configuration for all tools |
| `timeshift.json` | Timeshift snapshot configuration |
| `etckeeper.conf` | etckeeper VCS configuration |
| `grub-theme/theme.txt` | GRUB theme definition |
| `grub-theme/background.svg` | GRUB background (SVG source) |

## Profile (`profiles/`)

| File | Purpose |
|------|---------|
| `recovery.mkiso` | mkiso profile for building ISO |

## Documentation (`docs/`)

| File | Purpose |
|------|---------|
| `README.md` | Main documentation |
| `QUICKREF.md` | Quick reference card |
| `TROUBLESHOOTING.md` | Troubleshooting guide |
| `BUILD.md` | Build guide |
| `TOOLS_INDEX.md` | This file |

## Quick Command Reference

### Boot Repair
```bash
boot-repair -d /dev/sda                    # Auto-detect
boot-repair -d /dev/sda -p /dev/sda1 -m grub      # Force GRUB
boot-repair -d /dev/sda -p /dev/sda1 -m systemd-boot  # Force systemd-boot
boot-repair -d /dev/sda -p /dev/sda1 -m uefi     # Generic UEFI
```

### Partition Recovery
```bash
partition-recovery analyze /dev/sda        # Analyze only
partition-recovery recover /dev/sda        # Interactive
partition-recovery photorec /dev/sda /mnt/recovery  # File recovery
partition-recovery backup /dev/sda /backup/part.bak
partition-recovery restore /dev/sda /backup/part.bak
```

### Filesystem Repair
```bash
fs-repair /dev/sda2                        # Auto-detect
fs-repair -t ext4 /dev/sda2                # Force ext4
fs-repair -t btrfs /dev/sda3               # Force btrfs
fs-repair -t zfs /dev/sda4                 # Force ZFS
fs-repair -f /dev/sda2                     # Force repair
fs-repair -b /dev/sda2                     # Backup superblock
```

### Password Reset
```bash
password-reset -d /dev/sda2                # Reset root (prompt)
password-reset -d /dev/sda2 -u myuser      # Reset specific user
password-reset -d /dev/sda2 -u root -p "pass"  # Non-interactive
```

### Package Database
```bash
pkgdb-recovery check                       # Check integrity
pkgdb-recovery repair                      # Repair
pkgdb-recovery rebuild                     # Rebuild
pkgdb-recovery verify                      # Verify packages
pkgdb-recovery backup /backup              # Backup
pkgdb-recovery restore /backup/xbps-...    # Restore
```

### Config Backup
```bash
config-backup backup /backup/configs       # Backup /etc
config-backup restore /backup/configs/...  # Restore
config-backup list                         # List backups
config-backup diff                         # Show diff
config-backup etckeeper-init               # Init etckeeper
config-backup timeshift-create             # Create snapshot
config-backup timeshift-restore <id>       # Restore snapshot
```

### Disaster Recovery
```bash
disaster-recovery create-image -c /dev/sda /backup/system.img
disaster-recovery restore-image /backup/system.img.zst /dev/sda
disaster-recovery clone-disk /dev/sda /dev/sdb
disaster-recovery verify-image /backup/system.img.zst
```

### Network Boot
```bash
netboot-setup pxe-install                  # Install PXE server
netboot-setup ipxe-build                   # Build iPXE
netboot-setup netboot-xyz                  # Download netboot.xyz
netboot-setup serve /path/to/iso           # Serve ISO via HTTP
netboot-setup client-config MAC IP         # Client config
```

### Automated Recovery
```bash
auto-recovery run full-system-recovery.yml # Run playbook
auto-recovery shell script.sh              # Run shell script
auto-recovery list                         # List resources
auto-recovery create my-recovery           # Create playbook
auto-recovery inventory                    # Generate inventory
```

### ISO Tools
```bash
# Write to USB
./tools/usb-writer.sh rustos-recovery.iso /dev/sdX

# Verify checksums
./tools/verify-checksums.sh rustos-recovery.iso

# Mount for inspection
./tools/mount-iso.sh rustos-recovery.iso /mnt/iso

# Extract kernel/initramfs
./tools/extract-kernel.sh rustos-recovery.iso ./extracted

# Customize ISO
./tools/customize-iso.sh -s ./scripts -c ./config.conf input.iso output.iso

# Test in QEMU
./tools/test-iso.sh rustos-recovery.iso
./tools/test-iso.sh -u -m 4G rustos-recovery.iso
```

## Configuration Files

### `/etc/recovery.conf` (from `configs/recovery.conf`)

Main configuration for all recovery tools. Sections:
- `[general]` - Global defaults
- `[boot_repair]` - Boot repair defaults
- `[partition_recovery]` - Partition recovery defaults
- `[filesystem_repair]` - Filesystem repair defaults
- `[password_reset]` - Password reset defaults
- `[pkgdb_recovery]` - Package DB recovery defaults
- `[config_backup]` - Config backup defaults
- `[disaster_recovery]` - Disaster recovery defaults
- `[netboot]` - Network boot defaults
- `[ansible]` - Ansible defaults
- `[recovery_menu]` - Menu defaults
- `[logging]` - Logging configuration
- `[security]` - Security settings

### `/etc/timeshift.json` (from `configs/timeshift.json`)

Timeshift configuration for system snapshots.

### `/etc/etckeeper/etckeeper.conf` (from `configs/etckeeper.conf`)

etckeeper configuration for /etc version control.

## GRUB Theme

Located in `configs/grub-theme/`:
- `theme.txt` - GRUB theme definition
- `background.svg` - Source SVG for background

To use: Convert SVG to PNG and place in `/boot/grub/themes/rustos-recovery/`

```bash
# Convert SVG to PNG (requires inkscape or rsvg-convert)
rsvg-convert -w 1024 -h 768 background.svg -o background.png
# Or
inkscape background.svg --export-filename=background.png --export-width=1024 --export-height=768
```

## File Locations in Live ISO

| Tool/Config | Location in Live ISO |
|-------------|---------------------|
| Recovery scripts | `/usr/local/bin/` |
| Main config | `/etc/recovery.conf` |
| Timeshift config | `/etc/timeshift/default.json` |
| etckeeper config | `/etc/etckeeper/etckeeper.conf` |
| GRUB theme | `/boot/grub/themes/rustos-recovery/` |
| Ansible playbooks | `/etc/recovery/ansible/` |
| Shell scripts | `/etc/recovery/scripts/` |
| Netboot files | `/srv/netboot/` |
| Config backups | `/var/backups/config/` |
| Package DB backups | `/var/backups/xbps/` |
| Disk images | `/var/backups/images/` |
| Timeshift snapshots | `/timeshift/` |
| etckeeper repo | `/etc/.git/` |
| Recovery mount | `/mnt/target/` |
| Backup mount | `/mnt/backup/` |
| Recovery scratch | `/mnt/recovery/` |

## Environment Variables

| Variable | Purpose | Default |
|----------|---------|---------|
| `RECOVERY_MENU_STARTED` | Prevent menu auto-start loop | (unset) |
| `TARGET_DISK` | Default target disk for tools | (unset) |
| `TARGET_PARTITION` | Default target partition | (unset) |
| `BACKUP_DIR` | Default backup directory | `/mnt/backup` |
| `RECOVERY_DIR` | Default recovery directory | `/mnt/recovery` |

## Exit Codes

All tools follow standard exit codes:
- `0` - Success
- `1` - General error
- `2` - Invalid arguments
- `3` - Permission denied
- `4` - Resource not found
- `5` - Operation failed

## Logging

Tools log to:
- Console (stdout/stderr)
- `/var/log/recovery.log` (if configured)
- Syslog (facility local0)

Log levels: debug, info, warn, error

## Version Information

All tools support `--version` flag:
```bash
boot-repair --version
partition-recovery --version
fs-repair --version
# etc.
```

Returns version from ISO build metadata.