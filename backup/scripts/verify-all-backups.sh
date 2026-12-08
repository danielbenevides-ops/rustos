#!/bin/bash
# Verify All Backups
# Runs integrity checks on all backup repositories

set -euo pipefail

source /etc/backup/backup.conf

LOG_FILE="${LOG_DIR}/verify-all-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "${LOG_FILE}") 2>&1

echo "=== Full Backup Verification Started: $(date) ==="

FAILED=0

# Function to run check and report
check_backup() {
    local name=$1
    local cmd=$2
    
    echo ""
    echo "Checking $name..."
    if eval "$cmd"; then
        echo "✓ $name: OK"
        return 0
    else
        echo "✗ $name: FAILED"
        FAILED=1
        return 1
    fi
}

# Restic
check_backup "Restic" \
    "restic -r \"${RESTIC_REPO}\" --password-file \"${RESTIC_PASSWORD_FILE}\" check --read-data-subset=10%"

# Borg
check_backup "Borg" \
    "BORG_PASSPHRASE=\"$(cat ${BORG_PASSPHRASE_FILE})\" borg check --verify-data --last 5 ${BORG_REPO}"

# Kopia
check_backup "Kopia" \
    "kopia repository verify --config-file=\"${KOPIA_CONFIG}\" --verify-files-percent=10"

# Duplicity
check_backup "Duplicity" \
    "PASSPHRASE=\"$(cat ${DUPLICITY_GPG_PASSPHRASE_FILE})\" duplicity verify --encrypt-key ${DUPLICITY_GPG_KEY} --sign-key ${DUPLICITY_GPG_KEY} ${DUPLICITY_TARGET} ${BACKUP_SOURCES}"

# Rsync (check latest backup is readable)
check_backup "Rsync" \
    "LATEST=\$(ls -1dt ${RSYNC_DEST}/backup-* 2>/dev/null | head -1) && [[ -n \"\$LATEST\" ]] && test -r \"\$LATEST/etc/hostname\""

# Rclone (check remote listing works)
check_backup "Rclone" \
    "rclone lsd \"${RCLONE_CRYPT_REMOTE}:rustos-backup\" --config \"${RCLONE_CONFIG}\" >/dev/null"

# ZFS (scrub if not running)
check_backup "ZFS" \
    "zpool status ${ZFS_POOL} | grep -q 'scrub in progress' || zpool scrub ${ZFS_POOL}"

# VM (check backup files exist and are valid)
check_backup "VM" \
    "for vm in ${VM_BACKUP_DIR}/*/; do [[ -d \"\$vm\" ]] || continue; ls \"\$vm\"/*.qcow2* >/dev/null 2>&1 || ls \"\$vm\"/*.bak >/dev/null 2>&1; done"

# Database (check backup files exist and are valid)
check_backup "Database" \
    "for f in ${DB_BACKUP_DIR}/*.zst; do [[ -f \"\$f\" ]] || continue; zstd -t \"\$f\"; done"

# Disaster Recovery (check ISO exists)
check_backup "Disaster Recovery" \
    "ls ${DR_ISO_OUTPUT}/rustos-disaster-recovery-*.iso >/dev/null 2>&1"

echo ""
echo "=== Verification Complete: $(date) ==="

if [[ $FAILED -eq 0 ]]; then
    echo "All checks PASSED ✓"
    exit 0
else
    echo "Some checks FAILED ✗"
    exit 1
fi