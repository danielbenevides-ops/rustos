#!/bin/bash
# Duplicity Restore Script

set -euo pipefail

source /etc/backup/backup.conf

TARGET_DIR="${1:-/mnt/restore}"
TIME="${2:-now}"
FILE_PATH="${3:-}"

export PASSPHRASE="$(cat "${DUPLICITY_GPG_PASSPHRASE_FILE}")"
export GPG_KEY="${DUPLICITY_GPG_KEY}"

echo "Restoring from ${DUPLICITY_TARGET} at time ${TIME} to ${TARGET_DIR}..."

mkdir -p "${TARGET_DIR}"

if [[ -n "${FILE_PATH}" ]]; then
    echo "Restoring specific file/path: ${FILE_PATH}"
    duplicity restore \
        --encrypt-key "${GPG_KEY}" \
        --sign-key "${GPG_KEY}" \
        --file-to-restore "${FILE_PATH}" \
        --time "${TIME}" \
        --verbosity info \
        "${DUPLICITY_TARGET}" \
        "${TARGET_DIR}"
else
    echo "Restoring full backup..."
    duplicity restore \
        --encrypt-key "${GPG_KEY}" \
        --sign-key "${GPG_KEY}" \
        --time "${TIME}" \
        --verbosity info \
        "${DUPLICITY_TARGET}" \
        "${TARGET_DIR}"
fi

echo "Restore completed to ${TARGET_DIR}"