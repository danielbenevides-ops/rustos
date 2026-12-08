#!/bin/bash
# Rsync Restore Script

set -euo pipefail

source /etc/backup/backup.conf

BACKUP_NAME="${1:-latest}"
TARGET_DIR="${2:-/mnt/restore}"

if [[ "${BACKUP_NAME}" == "latest" ]]; then
    BACKUP_NAME=$(ls -1dt "${RSYNC_DEST}"/backup-* 2>/dev/null | head -1 | xargs basename)
    echo "Using latest backup: ${BACKUP_NAME}"
fi

BACKUP_PATH="${RSYNC_DEST}/${BACKUP_NAME}"

if [[ ! -d "${BACKUP_PATH}" ]]; then
    echo "Error: Backup ${BACKUP_NAME} not found at ${BACKUP_PATH}"
    exit 1
fi

echo "Restoring from ${BACKUP_PATH} to ${TARGET_DIR}..."
mkdir -p "${TARGET_DIR}"

rsync -avh --progress "${BACKUP_PATH}/" "${TARGET_DIR}/"

echo "Restore completed to ${TARGET_DIR}"