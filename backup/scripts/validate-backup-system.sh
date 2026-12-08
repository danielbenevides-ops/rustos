#!/bin/bash
# Validate Backup System Installation
# Checks all components are properly deployed

set -euo pipefail

echo "=== Validating rustos Backup System ==="

ERRORS=0
WARNINGS=0

check_file() {
    local path=$1
    local desc=$2
    local required=${3:-true}
    
    if [[ -f "$path" ]]; then
        echo "✓ $desc: $path"
        return 0
    else
        if [[ "$required" == "true" ]]; then
            echo "✗ $desc: $path (MISSING)"
            ERRORS=$((ERRORS + 1))
        else
            echo "⚠ $desc: $path (optional, not found)"
            WARNINGS=$((WARNINGS + 1))
        fi
        return 1
    fi
}

check_dir() {
    local path=$1
    local desc=$2
    local required=${3:-true}
    
    if [[ -d "$path" ]]; then
        echo "✓ $desc: $path"
        return 0
    else
        if [[ "$required" == "true" ]]; then
            echo "✗ $desc: $path (MISSING)"
            ERRORS=$((ERRORS + 1))
        else
            echo "⚠ $desc: $path (optional, not found)"
            WARNINGS=$((WARNINGS + 1))
        fi
        return 1
    fi
}

check_executable() {
    local path=$1
    local desc=$2
    
    if [[ -x "$path" ]]; then
        echo "✓ $desc: $path (executable)"
        return 0
    elif [[ -f "$path" ]]; then
        echo "⚠ $desc: $path (not executable)"
        WARNINGS=$((WARNINGS + 1))
        return 1
    else
        echo "✗ $desc: $path (MISSING)"
        ERRORS=$((ERRORS + 1))
        return 1
    fi
}

# Configuration files
echo ""
echo "--- Configuration Files ---"
check_file "/etc/backup/backup.conf" "Main config"
check_file "/etc/backup/excludes.txt" "Global excludes"
check_file "/etc/backup/rsync-excludes.txt" "Rsync excludes"
check_file "/etc/kopia/config.json" "Kopia config"
check_file "/etc/rclone/rclone.conf" "Rclone config" false
check_file "/etc/sanoid/sanoid.conf" "Sanoid config" false

# Password files
echo ""
echo "--- Password Files ---"
check_file "/etc/backup/restic.password" "Restic password"
check_file "/etc/backup/borg.passphrase" "Borg passphrase"
check_file "/etc/backup/kopia.password" "Kopia password"
check_file "/etc/backup/duplicity.gpg-passphrase" "Duplicity GPG passphrase"

# Scripts
echo ""
echo "--- Backup Scripts ---"
for script in restic-backup.sh restic-restore.sh \
              borg-backup.sh borg-restore.sh \
              kopia-backup.sh kopia-restore.sh \
              duplicity-backup.sh duplicity-restore.sh \
              rsync-backup.sh rsync-restore.sh \
              rclone-backup.sh rclone-restore.sh \
              zfs-snapshot.sh zfs-restore.sh \
              vm-backup.sh vm-restore.sh \
              db-backup.sh db-restore.sh \
              disaster-recovery.sh \
              deploy-backup-system.sh \
              backup-manage.sh \
              backup-status.sh \
              verify-all-backups.sh \
              health-check.sh \
              generate-passwords.sh \
              generate-gpg-key.sh \
              runit-timer-daemon.sh; do
    check_executable "/usr/local/bin/$script" "Script: $script"
done

# Runit services
echo ""
echo "--- Runit Services ---"
for svc in restic-backup borg-backup kopia-backup duplicity-backup \
           rsync-backup rclone-backup zfs-snapshot vm-backup \
           db-backup disaster-recovery backup-supervisor runit-timer; do
    check_dir "/etc/sv/$svc" "Service: $svc"
    check_file "/etc/sv/$svc/run" "Service run script: $svc"
    check_executable "/etc/sv/$svc/run" "Service run executable: $svc"
done

# Runit timers
echo ""
echo "--- Runit Timers ---"
for timer in restic-backup.timer borg-backup.timer kopia-backup.timer \
             duplicity-backup.timer rsync-backup.timer rclone-backup.timer \
             zfs-snapshot.timer vm-backup.timer db-backup.timer \
             disaster-recovery.timer; do
    check_file "/etc/runit-timers/$timer" "Timer: $timer"
done

# Directories
echo ""
echo "--- Runtime Directories ---"
check_dir "/mnt/backup" "Backup mount point"
check_dir "/var/log/backup" "Backup logs"
check_dir "/var/lock/backup" "Backup locks"
check_dir "/var/cache/restic" "Restic cache"
check_dir "/var/cache/kopia" "Kopia cache"

# Systemd (optional)
echo ""
echo "--- Systemd Units (Optional) ---"
for unit in restic-backup.service restic-backup.timer \
            borg-backup.service borg-backup.timer \
            kopia-backup.service kopia-backup.timer \
            duplicity-backup.service duplicity-backup.timer \
            rsync-backup.service rsync-backup.timer \
            rclone-backup.service rclone-backup.timer \
            zfs-snapshot.service zfs-snapshot.timer \
            vm-backup.service vm-backup.timer \
            db-backup.service db-backup.timer \
            disaster-recovery.service disaster-recovery.timer \
            mnt-backup.mount backup.target; do
    check_file "/etc/systemd/system/$unit" "Systemd: $unit" false
done

# Binaries
echo ""
echo "--- Required Binaries ---"
for bin in restic borg kopia duplicity rsync rclone zfs virsh \
           pg_dump mysqldump sqlite3 grub-mkrescue xorriso \
           sv runit-timer systemctl; do
    if command -v "$bin" >/dev/null 2>&1; then
        echo "✓ Binary: $bin"
    else
        echo "⚠ Binary: $bin (not in PATH)"
        WARNINGS=$((WARNINGS + 1))
    fi
done

# Summary
echo ""
echo "=== Validation Summary ==="
echo "Errors:   $ERRORS"
echo "Warnings: $WARNINGS"

if [[ $ERRORS -eq 0 ]]; then
    echo "✓ System validation PASSED"
    exit 0
else
    echo "✗ System validation FAILED - $ERRORS critical errors"
    exit 1
fi