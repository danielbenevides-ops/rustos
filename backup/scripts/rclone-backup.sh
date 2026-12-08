#!/bin/bash
# Rclone Backup Script
# Cloud sync, crypt, mount

set -euo pipefail

source /etc/backup/backup.conf

LOG_FILE="${LOG_DIR}/rclone-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "${LOG_FILE}") 2>&1

echo "=== Rclone Backup Started: $(date) ==="

# Ensure config exists
if [[ ! -f "${RCLONE_CONFIG}" ]]; then
    echo "Error: Rclone config not found at ${RCLONE_CONFIG}"
    exit 1
fi

# Sync to cloud (encrypted)
echo "Syncing to cloud remote: ${RCLONE_CRYPT_REMOTE}..."
rclone sync \
    --config "${RCLONE_CONFIG}" \
    --verbose \
    --stats 30s \
    --stats-one-line \
    --transfers 4 \
    --checkers 8 \
    --retries 3 \
    --low-level-retries 10 \
    --exclude-from "${EXCLUDE_FILE}" \
    ${BACKUP_SOURCES} \
    "${RCLONE_CRYPT_REMOTE}:rustos-backup/"

# Also sync to local backup for fast recovery
echo "Syncing to local backup..."
mkdir -p "${BACKUP_ROOT}/rclone"
rclone sync \
    --config "${RCLONE_CONFIG}" \
    --verbose \
    --exclude-from "${EXCLUDE_FILE}" \
    ${BACKUP_SOURCES} \
    "${BACKUP_ROOT}/rclone/"

# Verify cloud backup
echo "Verifying cloud backup..."
rclone check \
    --config "${RCLONE_CONFIG}" \
    --one-way \
    ${BACKUP_SOURCES} \
    "${RCLONE_CRYPT_REMOTE}:rustos-backup/"

echo "=== Rclone Backup Completed: $(date) ==="