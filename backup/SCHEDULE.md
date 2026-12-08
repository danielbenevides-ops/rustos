# Backup Schedule Summary

## runit-timer Schedule

| Service | Schedule | Cron Expression | Description |
|---------|----------|-----------------|-------------|
| restic-backup | Hourly | `0 * * * *` | At minute 0 every hour |
| zfs-snapshot | Hourly | `0 * * * *` | At minute 0 every hour |
| rsync-backup | Every 6 hours | `0 */6 * * *` | At minute 0 every 6 hours |
| vm-backup | Daily 1:00 AM | `0 1 * * *` | Daily at 1:00 AM |
| borg-backup | Daily 2:30 AM | `30 2 * * *` | Daily at 2:30 AM |
| kopia-backup | Daily 3:00 AM | `0 3 * * *` | Daily at 3:00 AM |
| db-backup | Daily 3:30 AM | `30 3 * * *` | Daily at 3:30 AM |
| duplicity-backup | Daily 4:00 AM | `0 4 * * *` | Daily at 4:00 AM |
| rclone-backup | Daily 5:00 AM | `0 5 * * *` | Daily at 5:00 AM |
| disaster-recovery | Weekly Sunday 6:00 AM | `0 6 * * 0` | Weekly on Sunday at 6:00 AM |

## systemd Timer Equivalent

```ini
# restic-backup.timer
OnCalendar=hourly
Persistent=true

# zfs-snapshot.timer
OnCalendar=hourly
Persistent=true

# rsync-backup.timer
OnCalendar=*-*-* 0/6:00:00
Persistent=true

# vm-backup.timer
OnCalendar=daily
Persistent=true
RandomizedDelaySec=30m

# borg-backup.timer
OnCalendar=daily
Persistent=true
RandomizedDelaySec=30m

# kopia-backup.timer
OnCalendar=daily
Persistent=true
RandomizedDelaySec=30m

# db-backup.timer
OnCalendar=daily
Persistent=true
RandomizedDelaySec=30m

# duplicity-backup.timer
OnCalendar=daily
Persistent=true
RandomizedDelaySec=30m

# rclone-backup.timer
OnCalendar=daily
Persistent=true
RandomizedDelaySec=30m

# disaster-recovery.timer
OnCalendar=weekly
Persistent=true
RandomizedDelaySec=1h
```

## Retention Policies

| Method | Hourly | Daily | Weekly | Monthly | Yearly |
|--------|--------|-------|--------|---------|--------|
| Restic | 24 | 30 | 12 | 12 | 5 |
| Borg | 24 | 30 | 12 | 12 | 5 |
| Kopia | 24 | 30 | 12 | 12 | 5 |
| Duplicity | - | - | - | 6 months | - |
| Rsync | - | 30 backups | - | - | - |
| Rclone | Remote retention policy | | | | |
| ZFS | 24 | 30 | 12 | 12 | 5 |
| VM | - | 7 backups | - | - | - |
| Database | - | 30 days | - | - | - |

## Manual Override

Run any backup immediately:

```bash
# runit
sv once restic-backup
sv once borg-backup
# ...

# systemd
systemctl start restic-backup
systemctl start borg-backup
# ...

# Direct script
/usr/local/bin/restic-backup.sh
/usr/local/bin/borg-backup.sh
# ...
```

## Monitoring Schedule

| Check | Frequency | Command |
|-------|-----------|---------|
| Health check | Every 5 min | `backup-status.sh` (runit-timer) |
| Full verification | Daily | `verify-all-backups.sh` (manual/cron) |
| Prometheus metrics | On scrape | `backup-status.sh prometheus` |
| Alerting | On failure | Exit codes from health-check.sh |