# rustos Backup System

Comprehensive backup and disaster recovery solution with 10 backup methods, all supervised by runit and scheduled with runit-timer.

## Architecture

```
H:\rustos\backup\
├── config/                 # Configuration files
│   ├── backup.conf         # Main configuration
│   ├── excludes.txt        # Global exclude patterns
│   ├── rsync-excludes.txt  # Rsync-specific excludes
│   ├── kopia-config.json   # Kopia repository config
│   ├── rclone.conf.template # Rclone config template
│   └── sanoid.conf.template # Sanoid ZFS policy template
├── scripts/                # Backup/restore scripts
│   ├── deploy-backup-system.sh  # Installation script
│   ├── backup-manage.sh         # Management CLI
│   ├── backup-status.sh         # Monitoring status
│   ├── restic-backup.sh / restic-restore.sh
│   ├── borg-backup.sh / borg-restore.sh
│   ├── kopia-backup.sh / kopia-restore.sh
│   ├── duplicity-backup.sh / duplicity-restore.sh
│   ├── rsync-backup.sh / rsync-restore.sh
│   ├── rclone-backup.sh / rclone-restore.sh
│   ├── zfs-snapshot.sh / zfs-restore.sh
│   ├── vm-backup.sh / vm-restore.sh
│   ├── db-backup.sh / db-restore.sh
│   └── disaster-recovery.sh     # ISO/PXE/bare metal
├── runit-services/         # runit service definitions
│   ├── restic-backup/
│   ├── borg-backup/
│   ├── kopia-backup/
│   ├── duplicity-backup/
│   ├── rsync-backup/
│   ├── rclone-backup/
│   ├── zfs-snapshot/
│   ├── vm-backup/
│   ├── db-backup/
│   └── disaster-recovery/
├── runit-timers/           # runit-timer schedules
│   ├── restic-backup.timer     # Hourly
│   ├── borg-backup.timer       # Daily 2:30 AM
│   ├── kopia-backup.timer      # Daily 3:00 AM
│   ├── duplicity-backup.timer  # Daily 4:00 AM
│   ├── rsync-backup.timer      # Every 6 hours
│   ├── rclone-backup.timer     # Daily 5:00 AM
│   ├── zfs-snapshot.timer      # Hourly
│   ├── vm-backup.timer         # Daily 1:00 AM
│   ├── db-backup.timer         # Daily 3:30 AM
│   └── disaster-recovery.timer # Weekly Sunday 6:00 AM
└── logs/                   # Backup logs (created at runtime)
```

## Backup Methods

| Method | Features | Schedule | Retention |
|--------|----------|----------|-----------|
| **Restic** | Deduplication, encryption, snapshots | Hourly | 24h/30d/12w/12m/5y |
| **Borg** | Compression, encryption, append-only | Daily | 24h/30d/12w/12m/5y |
| **Kopia** | Dedup, compression, policy-based | Daily | 24h/30d/12w/12m/5y |
| **Duplicity** | GPG, cloud, incremental | Daily | 6 months |
| **Rsync** | Incremental, delta, checksum | 6 hours | 30 backups |
| **Rclone** | Cloud sync, crypt, mount | Daily | Remote retention |
| **ZFS** | Snapshots, send/receive | Hourly | 24h/30d/12w/12m/5y |
| **VM** | libvirt, snapshot/shutdown | Daily | 7 backups |
| **Database** | pg_dump, mysqldump, sqlite | Daily | 30 days |
| **Disaster Recovery** | Bare metal, PXE, ISO | Weekly | Latest ISO |

## Quick Start

### 1. Deploy the System

```bash
# Run as root
cd H:\rustos\backup
./scripts/deploy-backup-system.sh
```

### 2. Configure

Edit the following files with your settings:

```bash
# Main configuration
vim /etc/backup/backup.conf

# Encryption passwords (REQUIRED)
vim /etc/backup/restic.password
vim /etc/backup/borg.passphrase
vim /etc/backup/kopia.password
vim /etc/backup/duplicity.gpg-passphrase

# Cloud storage (for rclone/duplicity)
cp /etc/backup/rclone.conf.template /etc/rclone/rclone.conf
vim /etc/rclone/rclone.conf

# ZFS policy (optional)
cp /etc/backup/sanoid.conf.template /etc/sanoid/sanoid.conf
```

### 3. Start Services

#### Using runit:
```bash
# Enable services
ln -s /etc/sv/restic-backup /etc/runit/runsvdir/default/
ln -s /etc/sv/borg-backup /etc/runit/runsvdir/default/
# ... repeat for all services

# Start runit-timer
ln -s /etc/sv/runit-timer /etc/runit/runsvdir/default/
sv up runit-timer
```

#### Using systemd:
```bash
systemctl enable --now backup.target
# Or individual timers:
systemctl enable --now restic-backup.timer
systemctl enable --now borg-backup.timer
# ...
```

### 4. Verify

```bash
# Check status
backup-manage status

# Test a backup
backup-manage run restic

# Test restore
backup-manage test-restore
```

## Management Commands

```bash
# Status of all backups
backup-manage status

# Run specific backup now
backup-manage run restic
backup-manage run borg
# ...

# List snapshots/backups
backup-manage list restic
backup-manage list borg
# ...

# Restore (interactive)
backup-manage restore restic latest /mnt/restore
backup-manage restore borg rustos-20240115 /mnt/restore
# ...

# Verify integrity
backup-manage verify restic
backup-manage verify borg
# ...

# View logs
backup-manage logs restic
backup-manage logs

# Cleanup old backups per policy
backup-manage cleanup

# Test restore to temp location
backup-manage test-restore
```

## Monitoring

### Prometheus Metrics
```bash
backup-status.sh prometheus
```
Outputs:
```
backup_restic_status 0
backup_restic_age_hours 2
backup_borg_status 0
backup_borg_age_hours 20
...
backup_overall_status 0
```

### Nagios/NRPE
```bash
backup-status.sh
```
Returns exit code 0 (OK), 1 (WARNING), 2 (CRITICAL)

## Disaster Recovery

### Create Recovery Media
```bash
# Create ISO (runs weekly automatically)
./scripts/disaster-recovery.sh

# Write to USB
/var/backup/disaster-recovery/iso/create-recovery-usb.sh \
    /var/backup/disaster-recovery/iso/rustos-disaster-recovery-20240115.iso \
    /dev/sdX
```

### Bare Metal Restore
Boot from recovery ISO/USB, then:
```bash
# Automatic restore (interactive)
/baremetal-restore.sh /mnt/backup /dev/nvme0n1 myhostname

# Or manual:
# 1. Partition disk
# 2. Mount filesystems
# 3. Restore from restic/borg/kopia
# 4. Install bootloader
# 5. Reboot
```

### PXE Boot
The disaster recovery script creates PXE files in `/srv/tftp/disaster-recovery/`
Configure your DHCP/TFTP server to serve these files.

## Security

- All encryption passwords stored in `/etc/backup/*.password` (chmod 600)
- Restic/Borg/Kopia/Duplicity use AES-256 encryption
- Rclone crypt uses file-name encryption
- GPG keys for duplicity should be stored securely
- Backup storage should be on separate physical media

## Maintenance

### Monthly
- Verify all backups: `backup-manage verify all`
- Test restore of critical data
- Check backup storage capacity
- Update passwords/keys if rotated

### Quarterly
- Full disaster recovery test
- Verify offsite/cloud backups accessible
- Review and update exclusion lists
- Update backup software versions

## Troubleshooting

### Backup Fails
```bash
# Check logs
backup-manage logs restic

# Run manually for debugging
/usr/local/bin/restic-backup.sh

# Check repository
restic -r /mnt/backup/restic check
```

### Restore Fails
```bash
# Verify snapshot exists
backup-manage list restic

# Try different snapshot
backup-manage restore restic <snapshot-id> /mnt/test
```

### Timer Not Running
```bash
# runit
sv status runit-timer
sv log runit-timer

# systemd
systemctl status restic-backup.timer
journalctl -u restic-backup.timer
```

## File Locations Summary

| Component | Config | Scripts | Logs | Data |
|-----------|--------|---------|------|------|
| Restic | /etc/backup/backup.conf | /usr/local/bin/restic-*.sh | /var/log/backup/restic-*.log | /mnt/backup/restic |
| Borg | /etc/backup/backup.conf | /usr/local/bin/borg-*.sh | /var/log/backup/borg-*.log | /mnt/backup/borg |
| Kopia | /etc/kopia/config.json | /usr/local/bin/kopia-*.sh | /var/log/backup/kopia-*.log | /mnt/backup/kopia |
| Duplicity | /etc/backup/backup.conf | /usr/local/bin/duplicity-*.sh | /var/log/backup/duplicity-*.log | /mnt/backup/duplicity |
| Rsync | /etc/backup/backup.conf | /usr/local/bin/rsync-*.sh | /var/log/backup/rsync-*.log | /mnt/backup/rsync |
| Rclone | /etc/rclone/rclone.conf | /usr/local/bin/rclone-*.sh | /var/log/backup/rclone-*.log | /mnt/backup/rclone + cloud |
| ZFS | /etc/backup/backup.conf | /usr/local/bin/zfs-*.sh | /var/log/backup/zfs-*.log | ZFS pool + snapshots |
| VM | /etc/backup/backup.conf | /usr/local/bin/vm-*.sh | /var/log/backup/vm-*.log | /mnt/backup/vm |
| DB | /etc/backup/backup.conf | /usr/local/bin/db-*.sh | /var/log/backup/db-*.log | /mnt/backup/db |
| DR | /etc/backup/backup.conf | /usr/local/bin/disaster-recovery.sh | /var/log/backup/dr-*.log | /mnt/backup/disaster-recovery |

## License

Part of rustos project.