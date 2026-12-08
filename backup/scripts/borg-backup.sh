#!/bin/bash
# Borg Backup Script
# Compression, encryption, append-only

set -euo pipefail

source /etc/backup/backup.conf

LOG_FILE="${LOG_DIR}/borg-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "${LOG_FILE}") 2>&1

echo "=== Borg Backup Started: $(date) ==="

# Export passphrase
export BORG_PASSPHRASE="$(cat "${BORG_PASSPHRASE_FILE}")"
export BORG_REPO="${BORG_REPO}"

# Initialize repository if needed
if ! borg list "${BORG_REPO}" >/dev/null 2>&1; then
    echo "Initializing Borg repository at ${BORG_REPO}..."
    borg init --encryption=repokey-blake2 "${BORG_REPO}"
fi

# Create archive name with timestamp
ARCHIVE_NAME="rustos-{now:%Y-%m-%d_%H:%M:%S}"

# Run backup
echo "Creating archive: ${ARCHIVE_NAME}"
borg create \
    --compression "${BORG_COMPRESSION}" \
    --chunker-params "${BORG_CHUNKER_PARAMS}" \
    --exclude-from "${EXCLUDE_FILE}" \
    --verbose \
    --stats \
    --show-rc \
    "${BORG_REPO}::${ARCHIVE_NAME}" \
    ${BACKUP_SOURCES}

# Prune old archives
echo "Applying retention policy..."
borg prune \
    --keep-hourly 24 \
    --keep-daily 30 \
    --keep-weekly 12 \
    --keep-monthly 12 \
    --keep-yearly 5 \
    --verbose \
    --stats \
    "${BORG_REPO}"

# Verify repository
echo "Verifying repository integrity..."
borg check --verify-data --last 5 "${BORG_REPO}"

# Compact repository (reclaim space)
echo "Compacting repository..."
borg compact "${BORG_REPO}"

echo "=== Borg Backup Completed: $(date) ==="