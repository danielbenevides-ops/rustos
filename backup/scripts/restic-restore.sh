#!/bin/bash
# Restic Restore Script

set -euo pipefail

source /etc/backup/backup.conf

SNAPSHOT_ID="${1:-latest}"
TARGET_DIR="${2:-/mnt/restore}"

if [[ "${SNAPSHOT_ID}" == "latest" ]]; then
    SNAPSHOT_ID=$(restic -r "${RESTIC_REPO}" --password-file "${RESTIC_PASSWORD_FILE}" snapshots --json | jq -r '.[-1].short_id')
    echo "Using latest snapshot: ${SNAPSHOT_ID}"
fi

echo "Restoring snapshot ${SNAPSHOT_ID} to ${TARGET_DIR}..."
mkdir -p "${TARGET_DIR}"

restic -r "${RESTIC_REPO}" \
    --password-file "${RESTIC_PASSWORD_FILE}" \
    restore "${SNAPSHOT_ID}" \
    --target "${TARGET_DIR}" \
    --verbose

echo "Restore completed to ${TARGET_DIR}"