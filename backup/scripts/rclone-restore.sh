#!/bin/bash
# Rclone Restore Script

set -euo pipefail

source /etc/backup/backup.conf

SOURCE_REMOTE="${1:-${RCLONE_CRYPT_REMOTE}:rustos-backup}"
TARGET_DIR="${2:-/mnt/restore}"
FILE_PATH="${3:-}"

echo "Restoring from ${SOURCE_REMOTE} to ${TARGET_DIR}..."

mkdir -p "${TARGET_DIR}"

if [[ -n "${FILE_PATH}" ]]; then
    echo "Restoring specific file/path: ${FILE_PATH}"
    rclone copy \
        --config "${RCLONE_CONFIG}" \
        --verbose \
        --progress \
        "${SOURCE_REMOTE}/${FILE_PATH}" \
        "${TARGET_DIR}/"
else
    echo "Restoring full backup..."
    rclone sync \
        --config "${RCLONE_CONFIG}" \
        --verbose \
        --progress \
        "${SOURCE_REMOTE}/" \
        "${TARGET_DIR}/"
fi

echo "Restore completed to ${TARGET_DIR}"