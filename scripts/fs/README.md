# ZFS/btrfs Integration for rustos

Complete ZFS and btrfs filesystem integration for rustos, packaged as xbps packages with runit services.

## Overview

This integration provides:

1. **ZFS Kernel Modules** (DKMS) - SPL + ZFS kernel modules
2. **ZFS Userspace Tools** - zfs, zpool, zed, zfsd, zdb, etc.
3. **btrfs-progs** - mkfs.btrfs, btrfsck, snapshot, send/receive, scrub, balance
4. **GRUB Support** - ZFS and btrfs bootloader modules
5. **initramfs Hooks** - Early pool import and filesystem mount
6. **Root on ZFS** - Complete root filesystem setup
7. **Root on btrfs** - Complete root filesystem with subvolumes
8. **Encryption** - Native ZFS encryption, LUKS + btrfs
9. **RAID** - RAID-Z1/2/3, Mirror, Stripe / RAID0/1/5/6/10
10. **Monitoring** - Pool health, scrub status, capacity alerts
11. **Auto-snapshot** - Hourly/daily/weekly/monthly retention policies

## Package List

| Package | Description |
|---------|-------------|
| `spl-dkms` | Solaris Porting Layer kernel modules (DKMS) |
| `zfs-dkms` | ZFS kernel modules (DKMS) |
| `zfs-userspace` | ZFS userspace utilities |
| `btrfs-progs` | btrfs userspace utilities |
| `grub-zfs-btrfs` | GRUB modules for ZFS/btrfs |
| `initramfs-zfs-btrfs` | initramfs hooks (dracut/mkinitcpio) |
| `zfs-auto-snapshot` | Automatic ZFS snapshot management |
| `btrfs-auto-snapshot` | Automatic btrfs snapshot management |
| `zfs-monitoring` | ZFS pool monitoring and alerting |
| `btrfs-monitoring` | btrfs filesystem monitoring and alerting |

## Installation

```bash
# Build and install all packages
sudo ./install-all.sh

# Or install selectively
sudo ./install-all.sh --zfs-only          # Only ZFS
sudo ./install-all.sh --btrfs-only        # Only btrfs
sudo ./install-all.sh --no-kernel         # Skip DKMS (use pre-built modules)
sudo ./install-all.sh --no-auto-snapshot  # Skip auto-snapshot
```

## Quick Start

### Root on ZFS

```bash
# Setup root on ZFS (single disk, encrypted)
setup-root-on-zfs --disk /dev/nvme0n1 --encrypt

# Setup root on ZFS (mirror, 2 disks)
setup-root-on-zfs --disk /dev/sda --disk /dev/sdb --raid mirror

# Setup root on ZFS (RAID-Z2, 4 disks)
setup-root-on-zfs --disk /dev/sda --disk /dev/sdb --disk /dev/sdc --disk /dev/sdd --raid raidz2
```

### Root on btrfs

```bash
# Setup root on btrfs (single disk, LUKS encrypted)
setup-root-on-btrfs --disk /dev/nvme0n1 --encrypt

# Setup root on btrfs (RAID1, 2 disks)
setup-root-on-btrfs --disk /dev/sda --disk /dev/sdb --raid raid1

# Setup root on btrfs (RAID5, 3 disks)
setup-root-on-btrfs --disk /dev/sda --disk /dev/sdb --disk /dev/sdc --raid raid5
```

## Service Management

All services are managed by runit:

```bash
# Check service status
sv status zfs-* btrfs-*

# Start/stop services
sv up zfs-import
sv down zfs-zed

# View logs
sv log zfs-monitoring
```

### ZFS Services

| Service | Description |
|---------|-------------|
| `zfs-import` | Import ZFS pools at boot |
| `zfs-mount` | Mount ZFS filesystems |
| `zfs-share` | Share ZFS filesystems (NFS/SMB) |
| `zfs-zed` | ZFS Event Daemon |
| `zfs-auto-snapshot-hourly` | Hourly snapshots (keep 24) |
| `zfs-auto-snapshot-daily` | Daily snapshots (keep 31) |
| `zfs-auto-snapshot-weekly` | Weekly snapshots (keep 8) |
| `zfs-auto-snapshot-monthly` | Monthly snapshots (keep 12) |
| `zfs-monitoring` | Continuous pool health monitoring |

### btrfs Services

| Service | Description |
|---------|-------------|
| `btrfs-scan` | Scan for btrfs devices |
| `btrfs-mount` | Mount btrfs filesystems |
| `btrfs-scrub` | Periodic scrub |
| `btrfs-balance` | Balance status check |
| `btrfs-auto-snapshot-hourly` | Hourly snapshots (keep 24) |
| `btrfs-auto-snapshot-daily` | Daily snapshots (keep 31) |
| `btrfs-auto-snapshot-weekly` | Weekly snapshots (keep 8) |
| `btrfs-auto-snapshot-monthly` | Monthly snapshots (keep 12) |
| `btrfs-monitoring` | Continuous filesystem health monitoring |

## Encryption

### ZFS Native Encryption

```bash
# Create encrypted pool
zfs-encryption-setup create-pool --pool tank /dev/disk/by-id/ATA_DISK

# Create encrypted dataset
zfs-encryption-setup create-dataset --pool tank --dataset tank/secure --keylocation file:///etc/zfs/keys/tank.key

# Load/unload keys
zfs-encryption-setup load-key --dataset tank/secure
zfs-encryption-setup unload-key --dataset tank/secure

# Send/receive encrypted (raw)
zfs-encryption-setup send --dataset tank/secure@snap | ssh backup zfs receive tank/backup
```

### LUKS + btrfs

```bash
# Setup LUKS + btrfs
btrfs-luks-setup setup --disk /dev/nvme0n1 --encrypt

# Open/close containers
btrfs-luks-setup open --name cryptroot
btrfs-luks-setup close

# Key management
btrfs-luks-setup add-key --keyfile /root/keyfile
btrfs-luks-setup change-key
btrfs-luks-setup backup-header
```

## RAID Management

### ZFS RAID

```bash
# Create RAID pool
zfs-raid-setup create --pool tank --raid raidz2 --disk /dev/sda --disk /dev/sdb --disk /dev/sdc --disk /dev/sdd

# Add vdev
zfs-raid-setup add-vdev --pool tank --raid mirror --disk /dev/sde --disk /dev/sdf

# Replace failed device
zfs-raid-setup replace --pool tank /dev/sda /dev/sdg

# Expand after replacing all devices in vdev
zfs-raid-setup expand --pool tank

# Status and maintenance
zfs-raid-setup status --pool tank
zfs-raid-setup scrub --pool tank
```

### btrfs RAID

```bash
# Create filesystem with RAID
btrfs-raid-setup create --mount /mnt/data --raid raid1 --disk /dev/sda --disk /dev/sdb

# Add device
btrfs-raid-setup add-device --mount /mnt/data --disk /dev/sdc

# Convert RAID level
btrfs-raid-setup convert --mount /mnt/data --data-raid raid1 --meta-raid raid1

# Balance (after adding devices or converting)
btrfs-raid-setup balance --mount /mnt/data

# Device management
btrfs-raid-setup replace --mount /mnt/data /dev/sda /dev/sdd
btrfs-raid-setup remove-device --mount /mnt/data /dev/sda

# Maintenance
btrfs-raid-setup status --mount /mnt/data
btrfs-raid-setup scrub --mount /mnt/data
```

## Monitoring

Both monitoring daemons run continuously and check:

- Pool/filesystem state (ONLINE/DEGRADED/FAULTED)
- Error counters (checksum, read, write errors)
- Capacity usage (warning at 80%, critical at 90%+)
- Scrub status (running, completed, errors found)
- Balance status (btrfs)
- Kernel log errors

Alerts are sent via:
- System logs (journald/syslog)
- Email (if configured)
- Webhook (if configured)

```bash
# Run once for testing
zfs-monitor.sh --once
btrfs-monitor.sh --once

# Configure alerts
zfs-monitor.sh --email admin@example.com --webhook https://hooks.slack.com/...
```

## Auto-snapshot

Automatic snapshot creation with configurable retention:

| Schedule | ZFS Keep | btrfs Keep |
|----------|----------|------------|
| Hourly   | 24       | 24         |
| Daily    | 31       | 31         |
| Weekly   | 8        | 8          |
| Monthly  | 12       | 12         |

```bash
# Manual snapshot
zfs-auto-snapshot --label=hourly --keep=24 --recursive //
btrfs-auto-snapshot --label=hourly --keep=24 --recursive /

# List snapshots
zfs list -t snapshot
btrfs subvolume list /.snapshots
```

## initramfs Configuration

The initramfs hooks automatically:

1. **ZFS**: Load modules, import pools from cachefile, mount root dataset
2. **btrfs**: Load module, scan devices, mount root subvolume

Kernel command line parameters:

```bash
# ZFS root
root=ZFS=rpool/ROOT/default

# btrfs root
root=UUID=xxxx rootflags=subvol=@

# Encrypted btrfs
root=/dev/mapper/cryptroot rootflags=subvol=@ rd.luks.name=UUID=xxxx=cryptroot
```

## GRUB Configuration

GRUB automatically includes ZFS/btrfs modules. Configuration in `/etc/default/grub.d/zfs-btrfs.cfg`:

```bash
GRUB_PRELOAD_MODULES="zfs btrfs luks2 cryptodisk"
GRUB_CMDLINE_LINUX_DEFAULT="root=ZFS=rpool/ROOT/default ro quiet"
GRUB_ENABLE_ZFS=true
GRUB_ENABLE_BTRFS=true
GRUB_ENABLE_CRYPTODISK=y
```

## Directory Structure

```
H:\rustos\scripts\fs\
├── packages/                 # xbps package templates
│   ├── spl-dkms/
│   ├── zfs-dkms/
│   ├── zfs-userspace/
│   ├── btrfs-progs/
│   ├── grub-zfs-btrfs/
│   ├── initramfs-zfs-btrfs/
│   ├── zfs-auto-snapshot/
│   ├── btrfs-auto-snapshot/
│   ├── zfs-monitoring/
│   └── btrfs-monitoring/
├── runit/                    # runit service definitions
│   ├── spl-dkms/
│   ├── zfs-dkms/
│   ├── zfs-import/
│   ├── zfs-mount/
│   ├── zfs-share/
│   ├── zfs-zed/
│   ├── btrfs-scan/
│   ├── btrfs-mount/
│   ├── btrfs-scrub/
│   ├── btrfs-balance/
│   ├── grub-zfs-btrfs/
│   ├── initramfs-zfs-btrfs/
│   ├── zfs-auto-snapshot-*/
│   ├── btrfs-auto-snapshot-*/
│   ├── zfs-monitoring/
│   └── btrfs-monitoring/
├── initramfs-hooks/          # dracut/mkinitcpio hooks
│   ├── 90zfs/
│   ├── 90btrfs/
│   ├── 90zfs-import/
│   ├── dracut.conf.d/
│   └── initcpio/
├── root-setup/               # Root filesystem setup scripts
│   ├── zfs/
│   └── btrfs/
├── encryption/               # Encryption setup scripts
│   ├── zfs-encryption-setup.sh
│   └── btrfs-luks-setup.sh
├── raid/                     # RAID management scripts
│   ├── zfs-raid-setup.sh
│   └── btrfs-raid-setup.sh
├── monitoring/               # Monitoring daemons
│   ├── zfs-monitor.sh
│   └── btrfs-monitor.sh
├── auto-snapshot/            # Auto-snapshot scripts
│   ├── zfs-auto-snapshot
│   └── btrfs-auto-snapshot
└── install-all.sh            # Master installation script
```

## Requirements

- Void Linux (xbps package manager)
- runit init system
- Linux kernel headers (for DKMS)
- GRUB2 bootloader
- dracut or mkinitcpio

## License

GPL-2.0-or-later / CDDL-1.0 (ZFS components)