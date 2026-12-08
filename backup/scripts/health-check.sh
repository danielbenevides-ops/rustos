#!/bin/bash
# Health Check for Backup System
# Returns 0 if healthy, non-zero if issues found

set -euo pipefail

source /etc/backup/backup.conf

ISSUES=0

check() {
    local desc=$1
    local cmd=$2
    local warn=${3:-}
    
    if eval "$cmd" >/dev/null 2>&1; then
        echo "✓ $desc"
        return 0
    else
        if [[ -n "$warn" ]]; then
            echo "⚠ $desc (warning)"
        else
            echo "✗ $desc"
            ISSUES=1
        fi
        return 1
    fi
}

echo "=== Backup System Health Check ==="

# Storage
check "Backup mount point" "mountpoint -q /mnt/backup"
check "Backup disk space (>10% free)" "df /mnt/backup | awk 'NR==2 {exit (\$5+0 > 90)}'"

# Restic
check "Restic repository accessible" "restic -r \"${RESTIC_REPO}\" --password-file \"${RESTIC_PASSWORD_FILE}\" snapshots >/dev/null 2>&1"
check "Restic recent backup (<25h)" "restic -r \"${RESTIC_REPO}\" --password-file \"${RESTIC_PASSWORD_FILE}\" snapshots --json | jq -r '.[-1].time' | xargs -I{} date -d {} +%s | xargs -I{} test \$(($(date +%s) - {})) -lt 90000" "warning"

# Borg
check "Borg repository accessible" "BORG_PASSPHRASE=\"$(cat ${BORG_PASSPHRASE_FILE})\" borg list ${BORG_REPO} >/dev/null 2>&1"
check "Borg recent backup (<25h)" "BORG_PASSPHRASE=\"$(cat ${BORG_PASSPHRASE_FILE})\" borg list ${BORG_REPO} --json | jq -r '.archives[-1].timestamp' | xargs -I{} date -d {} +%s | xargs -I{} test \$(($(date +%s) - {})) -lt 90000" "warning"

# Kopia
check "Kopia repository accessible" "kopia repository status --config-file=\"${KOPIA_CONFIG}\" >/dev/null 2>&1"
check "Kopia recent backup (<25h)" "kopia snapshot list --json --config-file=\"${KOPIA_CONFIG}\" | jq -r '.[-1].startTime' | xargs -I{} date -d {} +%s | xargs -I{} test \$(($(date +%s) - {})) -lt 90000" "warning"

# Duplicity
check "Duplicity target accessible" "PASSPHRASE=\"$(cat ${DUPLICITY_GPG_PASSPHRASE_FILE})\" duplicity collection-status ${DUPLICITY_TARGET} >/dev/null 2>&1"

# Rsync
check "Rsync backup directory exists" "ls -1dt ${RSYNC_DEST}/backup-* >/dev/null 2>&1"
check "Rsync recent backup (<25h)" "LATEST=\$(ls -1dt ${RSYNC_DEST}/backup-* 2>/dev/null | head -1) && test \$(($(date +%s) - \$(stat -c %Y \"\$LATEST\"))) -lt 90000" "warning"

# Rclone
check "Rclone config exists" "test -f ${RCLONE_CONFIG}"
check "Rclone remote accessible" "rclone lsd \"${RCLONE_CRYPT_REMOTE}:rustos-backup\" --config \"${RCLONE_CONFIG}\" >/dev/null 2>&1"

# ZFS
check "ZFS pool healthy" "zpool status ${ZFS_POOL} | grep -q 'state: ONLINE'"
check "ZFS recent snapshot (<25h)" "zfs list -t snapshot -H -o creation -S creation | head -1 | xargs -I{} date -d {} +%s | xargs -I{} test \$(($(date +%s) - {})) -lt 90000" "warning"

# VM
check "VM backup directory exists" "test -d ${VM_BACKUP_DIR} && ls ${VM_BACKUP_DIR}/*/ >/dev/null 2>&1"

# Database
check "Database backup directory exists" "test -d ${DB_BACKUP_DIR} && ls ${DB_BACKUP_DIR}/*.zst >/dev/null 2>&1"

# Disaster Recovery
check "DR ISO exists" "ls ${DR_ISO_OUTPUT}/rustos-disaster-recovery-*.iso >/dev/null 2>&1"

# Password files
check "Restic password file" "test -f /etc/backup/restic.password && test -s /etc/backup/restic.password"
check "Borg passphrase file" "test -f /etc/backup/borg.passphrase && test -s /etc/backup/borg.passphrase"
check "Kopia password file" "test -f /etc/backup/kopia.password && test -s /etc/backup/kopia.password"
check "Duplicity GPG passphrase file" "test -f /etc/backup/duplicity.gpg-passphrase && test -s /etc/backup/duplicity.gpg-passphrase"

# Services (runit)
if command -v sv >/dev/null 2>&1; then
    for SVC in restic-backup borg-backup kopia-backup duplicity-backup rsync-backup rclone-backup zfs-snapshot vm-backup db-backup disaster-recovery; do
        check "Service $SVC supervised" "sv status $SVC 2>/dev/null | grep -q 'run:'"
    done
    check "runit-timer running" "sv status runit-timer 2>/dev/null | grep -q 'run:'"
fi

# Services (systemd)
if command -v systemctl >/dev/null 2>&1; then
    for SVC in restic-backup borg-backup kopia-backup duplicity-backup rsync-backup rclone-backup zfs-snapshot vm-backup db-backup disaster-recovery; do
        check "Timer $SVC.timer active" "systemctl is-active --quiet ${SVC}.timer"
    done
fi

echo ""
if [[ $ISSUES -eq 0 ]]; then
    echo "Health check PASSED - All systems operational"
    exit 0
else
    echo "Health check FAILED - $ISSUES critical issue(s) found"
    exit 1
fi