#!/bin/bash
# Borg Restore Script

set -euo pipefail

source /etc/backup/backup.conf

ARCHIVE="${1:-latest}"
TARGET_DIR="${2:-/mnt/restore}"

export BORG_PASSPHRASE="$(cat "${BORG_PASSPHRASE_FILE}")"
export BORG_REPO="${BORG_REPO}"

if [[ "${ARCHIVE}" == "latest" ]]; then
    ARCHIVE=$(borg list "${BORG_REPO}" --json | jq -r '.archives[-1].name')
    echo "Using latest archive: ${ARCHIVE}"
fi

echo "Restoring archive ${ARCHIVE} to ${TARGET_DIR}..."
mkdir -p "${TARGET_DIR}"

borg extract \
    --verbose \
    --progress \
    "${BORG_REPO}::${ARCHIVE}" \
    --destination "${TARGET_DIR}"

echo "Restore completed to ${TARGET_DIR}"