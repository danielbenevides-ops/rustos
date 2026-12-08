# rustos ZFS/btrfs Integration

Complete ZFS and btrfs filesystem integration for rustos, packaged as xbps packages with runit services.

## Directory Structure

```
H:\rustos\fs\
├── zfs/
│   ├── dkms/                    # DKMS kernel module template
│   ├── userspace-tools/         # zfs, zpool, zed tools template
│   ├── initramfs-hooks/         # Initramfs hooks for ZFS root
│   ├── grub-integration/        # GRUB modules and config
│   ├── snapshot-rollback/       # Automated snapshot/rollback
│   ├── encryption/              # Native ZFS encryption tools
│   ├── raid/                    # RAID-Z management
│   ├── monitoring/              # Health and performance monitoring
│   ├── xbps-packages/           # xbps package templates
│   └── runit-services/          # runit service definitions
├── btrfs/
│   ├── userspace-tools/         # btrfs-progs template
│   ├── initramfs-hooks/         # Initramfs hooks for btrfs root
│   ├── grub-integration/        # GRUB config for btrfs
│   ├── snapshot-rollback/       # Automated snapshot/rollback
│   ├── encryption/              # LUKS encryption tools
│   ├── raid/                    # btrfs RAID profile management
│   ├── monitoring/              # Health and performance monitoring
│   ├── xbps-packages/           # xbps package templates
│   └── runit-services/          # runit service definitions
└── common/
    ├── initramfs/               # Unified initramfs builder
    ├── bootloader/              # Unified GRUB setup
    ├── root-on-fs/              # Root-on-ZFS/btrfs installers
    └── runit-services/          # Common runit services
```

## ZFS Packages

| Package | Description |
|---------|-------------|
| `zfs-dkms` | DKMS kernel module (zfs, spl, zunicode, etc.) |
| `zfs-tools` | Userspace tools (zfs, zpool, zed, zfsd) |
| `zfs-snapshot` | Automated snapshot with retention policies |
| `zfs-encrypt` | Native ZFS encryption key management |
| `zfs-raid` | RAID-Z pool creation and management |
| `zfs-monitor` | Health, capacity, scrub monitoring |
| `zfs-grub` | GRUB modules for ZFS root |
| `zfs` | Meta-package pulling all components |

## btrfs Packages

| Package | Description |
|---------|-------------|
| `btrfs-tools` | Userspace tools (mkfs, fsck, snapshot, send/receive) |
| `btrfs-snapshot` | Automated snapshot with retention policies |
| `btrfs-luks` | LUKS encryption for btrfs |
| `btrfs-raid` | RAID profile management (raid1, raid5, raid6, etc.) |
| `btrfs-monitor` | Health, usage, scrub, device monitoring |
| `btrfs-grub` | GRUB config for btrfs root |
| `btrfs-progs` | Meta-package pulling all components |

## Installation

### Building Packages

```bash
# Build ZFS packages
cd H:\rustos\fs\zfs\xbps-packages
xbps-build -A .

# Build btrfs packages
cd H:\rustos\fs\btrfs\xbps-packages
xbps-build -A .
```

### Installing on Target System

```bash
# Install ZFS suite
xbps-install -S zfs

# Install btrfs suite
xbps-install -S btrfs-progs
```

## Runit Services

All services are installed to `/etc/runit/sv/` and symlinked to `/etc/runit/runsvdir/default/`:

### ZFS Services
- `zfs-import` - Import pools on boot
- `zfs-mount` - Mount ZFS filesystems
- `zfs-share` - Share filesystems (NFS/SMB)
- `zfs-zed` - ZFS Event Daemon
- `zfs-snapshot` - Automated snapshots (every 15 min)
- `zfs-monitor` - Health monitoring daemon

### btrfs Services
- `btrfs-scrub` - Periodic scrub daemon
- `btrfs-balance` - Periodic balance daemon
- `btrfs-defrag` - Periodic defrag daemon
- `btrfs-snapshot` - Automated snapshots (every 15 min)
- `btrfs-monitor` - Health monitoring daemon

### Common Services
- `fs-monitor` - Unified filesystem monitor

## Root Filesystem Setup

### Root on ZFS

```bash
# Create pool
/usr/bin/root-on-zfs.sh create rpool /dev/nvme0n1p2

# Install system
/usr/bin/root-on-zfs.sh install rpool

# Configure bootloader
/usr/bin/root-on-zfs.sh configure rpool

# Create initial snapshot
/usr/bin/root-on-zfs.sh snapshot rpool
```

### Root on btrfs

```bash
# Create filesystem
/usr/bin/root-on-btrfs.sh create /dev/nvme0n1p2

# Install system
/usr/bin/root-on-btrfs.sh install /mnt/btrfs-root

# Configure bootloader
/usr/bin/root-on-btrfs.sh configure /mnt/btrfs-root

# Create initial snapshot
/usr/bin/root-on-btrfs.sh snapshot /mnt/btrfs-root
```

## Automated Snapshots

Both ZFS and btrfs include automated snapshot services with configurable retention:

```bash
# Configuration files
/etc/zfs/snapshot.conf      # ZFS snapshot config
/etc/btrfs/snapshot.conf    # btrfs snapshot config

# Default retention policies:
# - frequent: every 15 min, keep 4 (1 hour)
# - hourly: every 1 hour, keep 24 (1 day)
# - daily: every 1 day, keep 31 (1 month)
# - weekly: every 1 week, keep 8 (2 months)
# - monthly: every 1 month, keep 12 (1 year)
# - yearly: every 1 year, keep 10 (10 years)
```

### Manual Snapshot Management

```bash
# ZFS
/usr/bin/zfs-snapshot.sh          # Run snapshot manually
/usr/bin/zfs-rollback.sh /pool    # Interactive rollback
/usr/bin/zfs-rollback.sh -l /pool # List snapshots

# btrfs
/usr/bin/btrfs-snapshot.sh        # Run snapshot manually
/usr/bin/btrfs-rollback.sh /      # Interactive rollback
/usr/bin/btrfs-rollback.sh -l /   # List snapshots
```

## Encryption

### ZFS Native Encryption

```bash
# Create key
/usr/bin/zfs-encrypt.sh create-key mykey

# Create encrypted dataset
/usr/bin/zfs-encrypt.sh create-dataset mykey pool/encrypted

# Load/unload key
/usr/bin/zfs-encrypt.sh load-key pool/encrypted
/usr/bin/zfs-encrypt.sh unload-key pool/encrypted

# Change/rekey
/usr/bin/zfs-encrypt.sh change-key pool/encrypted newkey
/usr/bin/zfs-encrypt.sh rekey pool/encrypted newkey
```

### btrfs on LUKS

```bash
# Create encrypted btrfs
/usr/bin/btrfs-luks.sh create /dev/nvme0n1p2 cryptroot

# Open/close
/usr/bin/btrfs-luks.sh open /dev/nvme0n1p2 cryptroot
/usr/bin/btrfs-luks.sh close cryptroot

# Key management
/usr/bin/btrfs-luks.sh add-key /dev/nvme0n1p2
/usr/bin/btrfs-luks.sh backup-header /dev/nvme0n1p2 /backup/luks-header.img
```

## RAID Management

### ZFS RAID-Z

```bash
# Create pool with RAID-Z
/usr/bin/zfs-raid.sh create pool raidz1 /dev/sda /dev/sdb /dev/sdc

# Add vdev
/usr/bin/zfs-raid.sh add pool raidz2 /dev/sdd /dev/sde /dev/sdf /dev/sdg

# Replace device
/usr/bin/zfs-raid.sh replace pool /dev/sda /dev/sdnew

# Scrub
/usr/bin/zfs-raid.sh scrub pool
/usr/bin/zfs-raid.sh status pool
```

### btrfs RAID Profiles

```bash
# Create filesystem
/usr/bin/btrfs-raid.sh create raid1 /dev/sda /dev/sdb

# Add devices
/usr/bin/btrfs-raid.sh add /mnt raid1 /dev/sdc /dev/sdd

# Convert profile
/usr/bin/btrfs-raid.sh convert /mnt raid5

# Balance
/usr/bin/btrfs-raid.sh balance /mnt

# Status
/usr/bin/btrfs-raid.sh status /mnt
/usr/bin/btrfs-raid.sh usage /mnt
```

## Monitoring

```bash
# Run health checks
/usr/bin/zfs-monitor.sh check
/usr/bin/btrfs-monitor.sh check

# Generate reports
/usr/bin/zfs-monitor.sh report -o json
/usr/bin/btrfs-monitor.sh report -o prometheus

# Run as daemon (via runit)
# Services: zfs-monitor, btrfs-monitor, fs-monitor
```

### Prometheus Metrics

Both monitors support Prometheus format:
- `zfs_pool_health`, `zfs_pool_capacity_percent`, `zfs_pool_errors_total`
- `btrfs_mounted`, `btrfs_usage_percent`, `btrfs_device_errors_total`

## Initramfs

Unified initramfs builder detects required filesystem support:

```bash
/usr/bin/hooks.sh [kernel_version]
```

Includes:
- ZFS modules and zpool.cache (if ZFS pools exist)
- btrfs modules (if btrfs mounts exist)
- LVM, mdraid, dm-crypt support
- Kernel network modules

## GRUB Configuration

Unified GRUB setup detects root filesystem:

```bash
/usr/bin/grub-setup.sh
```

Configures:
- ZFS: `root=ZFS=pool/ROOT/default` with zfs modules
- btrfs: `root=UUID=... rootflags=subvol=@` with btrfs modules
- Disables os-prober
- Installs to boot disk

## Configuration Files

### ZFS
- `/etc/zfs/snapshot.conf` - Snapshot retention policies
- `/etc/zfs/monitor.conf` - Monitoring thresholds
- `/etc/modprobe.d/zfs.conf` - Module parameters
- `/etc/sysctl.d/99-zfs.conf` - Sysctl tuning

### btrfs
- `/etc/btrfs/snapshot.conf` - Snapshot retention policies
- `/etc/btrfs/monitor.conf` - Monitoring thresholds
- `/etc/btrfs/scrub.conf` - Scrub daemon config
- `/etc/btrfs/balance.conf` - Balance daemon config
- `/etc/btrfs/defrag.conf` - Defrag daemon config

### Common
- `/etc/default/grub` - GRUB configuration (managed by grub-setup.sh)

## Requirements

- Kernel 6.x+ with ZFS/btrfs support
- xbps package manager
- runit init system
- GRUB 2.06+
- dracut or mkinitcpio
- cryptsetup (for LUKS)

## License

- ZFS components: CDDL-1.0
- btrfs components: GPL-2.0-only
- Scripts and integration: MIT