#!/bin/bash
# Restic Backup Script
# Deduplication, encryption, snapshots

set -euo pipefail

# Load configuration
source /etc/backup/backup.conf

LOG_FILE="${LOG_DIR}/restic-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "${LOG_FILE}") 2>&1

echo "=== Restic Backup Started: $(date) ==="

# Check if repository exists, initialize if not
if ! restic -r "${RESTIC_REPO}" snapshots >/dev/null 2>&1; then
    echo "Initializing restic repository at ${RESTIC_REPO}..."
    restic -r "${RESTIC_REPO}" init
fi

# Run backup
echo "Starting backup of sources: ${BACKUP_SOURCES}"
restic -r "${RESTIC_REPO}" \
    --password-file "${RESTIC_PASSWORD_FILE}" \
    --compression "${RESTIC_COMPRESSION}" \
    --pack-size "${RESTIC_PACK_SIZE}" \
    --cache-dir "${RESTIC_CACHE_DIR}" \
    --exclude-file "${EXCLUDE_FILE}" \
    --verbose \
    backup ${BACKUP_SOURCES}

# Forget old snapshots according to policy
echo "Applying retention policy..."
restic -r "${RESTIC_REPO}" \
    --password-file "${RESTIC_PASSWORD_FILE}" \
    forget \
    --keep-hourly 24 \
    --keep-daily 30 \
    --keep-weekly 12 \
    --keep-monthly 12 \
    --keep-yearly 5 \
    --prune

# Check repository integrity
echo "Checking repository integrity..."
restic -r "${RESTIC_REPO}" \
    --password-file "${RESTIC_PASSWORD_FILE}" \
    check --read-data-subset=5%

echo "=== Restic Backup Completed: $(date) ==="