#!/bin/bash
# Duplicity Backup Script
# GPG encryption, cloud support, incremental

set -euo pipefail

source /etc/backup/backup.conf

LOG_FILE="${LOG_DIR}/duplicity-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "${LOG_FILE}") 2>&1

echo "=== Duplicity Backup Started: $(date) ==="

export PASSPHRASE="$(cat "${DUPLICITY_GPG_PASSPHRASE_FILE}")"
export GPG_KEY="${DUPLICITY_GPG_KEY}"

# Check if full backup is needed
FULL_IF_OLDER_THAN="${DUPLICITY_FULL_IF_OLDER_THAN}"

echo "Running duplicity backup..."
duplicity \
    --full-if-older-than "${FULL_IF_OLDER_THAN}" \
    --volsize "${DUPLICITY_VOLUME_SIZE}" \
    --encrypt-key "${GPG_KEY}" \
    --sign-key "${GPG_KEY}" \
    --exclude-filelist "${EXCLUDE_FILE}" \
    --verbosity info \
    --log-file "${LOG_FILE}" \
    ${BACKUP_SOURCES} \
    "${DUPLICITY_TARGET}"

# Remove old backups (keep 6 months)
echo "Removing old backups..."
duplicity remove-older-than 6M \
    --force \
    --encrypt-key "${GPG_KEY}" \
    --sign-key "${GPG_KEY}" \
    "${DUPLICITY_TARGET}"

# Verify backup
echo "Verifying backup..."
duplicity verify \
    --encrypt-key "${GPG_KEY}" \
    --sign-key "${GPG_KEY}" \
    --verbosity info \
    "${DUPLICITY_TARGET}" \
    ${BACKUP_SOURCES}

# Collection status
echo "Backup collection status:"
duplicity collection-status "${DUPLICITY_TARGET}"

echo "=== Duplicity Backup Completed: $(date) ==="