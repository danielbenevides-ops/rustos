#!/bin/bash
# Rsync Backup Script
# Incremental, delta, checksum

set -euo pipefail

source /etc/backup/backup.conf

LOG_FILE="${LOG_DIR}/rsync-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "${LOG_FILE}") 2>&1

echo "=== Rsync Backup Started: $(date) ==="

# Create destination directory
mkdir -p "${RSYNC_DEST}"

# Create a dated directory for this backup
BACKUP_DIR="${RSYNC_DEST}/backup-$(date +%Y%m%d-%H%M%S)"
LATEST_LINK="${RSYNC_DEST}/latest"

echo "Backing up to: ${BACKUP_DIR}"

# Build rsync command
RSYNC_CMD="rsync ${RSYNC_OPTS} \
    --exclude-from=${RSYNC_EXCLUDE_FILE} \
    --link-dest=${LATEST_LINK} \
    ${BACKUP_SOURCES} \
    ${BACKUP_DIR}/"

echo "Running: ${RSYNC_CMD}"
eval "${RSYNC_CMD}"

RSYNC_EXIT=$?

if [[ ${RSYNC_EXIT} -eq 0 ]] || [[ ${RSYNC_EXIT} -eq 24 ]]; then
    # Update latest symlink
    ln -sfn "$(basename "${BACKUP_DIR}")" "${LATEST_LINK}"
    echo "Backup completed successfully. Latest link updated."
else
    echo "Rsync failed with exit code ${RSYNC_EXIT}"
    # Clean up failed backup
    rm -rf "${BACKUP_DIR}"
    exit ${RSYNC_EXIT}
fi

# Clean up old backups (keep last 30)
echo "Cleaning up old backups..."
cd "${RSYNC_DEST}"
ls -1dt backup-* | tail -n +31 | xargs -r rm -rf

echo "=== Rsync Backup Completed: $(date) ==="