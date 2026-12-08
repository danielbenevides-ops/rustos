#!/bin/bash
# Kopia Restore Script

set -euo pipefail

source /etc/backup/backup.conf

SNAPSHOT="${1:-latest}"
TARGET_DIR="${2:-/mnt/restore}"
SOURCE_NAME="${3:-}"

kopia repository connect filesystem \
    --path="${KOPIA_REPO}" \
    --config-file="${KOPIA_CONFIG}" \
    --password-file="${KOPIA_PASSWORD_FILE}"

if [[ "${SNAPSHOT}" == "latest" ]]; then
    if [[ -n "${SOURCE_NAME}" ]]; then
        SNAPSHOT=$(kopia snapshot list "${SOURCE_NAME}" --json | jq -r '.[-1].id')
    else
        SNAPSHOT=$(kopia snapshot list --json | jq -r '.[-1].id')
    fi
    echo "Using latest snapshot: ${SNAPSHOT}"
fi

echo "Restoring snapshot ${SNAPSHOT} to ${TARGET_DIR}..."
mkdir -p "${TARGET_DIR}"

kopia snapshot restore \
    --config-file="${KOPIA_CONFIG}" \
    --overwrite-files=false \
    --parallel=4 \
    "${SNAPSHOT}" \
    "${TARGET_DIR}"

echo "Restore completed to ${TARGET_DIR}"