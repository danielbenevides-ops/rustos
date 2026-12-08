#!/bin/bash
# Kopia Backup Script
# Deduplication, compression, policy-based

set -euo pipefail

source /etc/backup/backup.conf

LOG_FILE="${LOG_DIR}/kopia-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "${LOG_FILE}") 2>&1

echo "=== Kopia Backup Started: $(date) ==="

# Initialize repository if needed
if ! kopia repository status --config-file="${KOPIA_CONFIG}" >/dev/null 2>&1; then
    echo "Initializing Kopia repository..."
    kopia repository create filesystem \
        --path="${KOPIA_REPO}" \
        --config-file="${KOPIA_CONFIG}" \
        --password-file="${KOPIA_PASSWORD_FILE}" \
        --enable-actions
fi

# Connect to repository
kopia repository connect filesystem \
    --path="${KOPIA_REPO}" \
    --config-file="${KOPIA_CONFIG}" \
    --password-file="${KOPIA_PASSWORD_FILE}"

# Create snapshot for each source
for SOURCE in ${BACKUP_SOURCES}; do
    if [[ -d "${SOURCE}" ]]; then
        SNAPSHOT_NAME="rustos-$(basename "${SOURCE}")"
        echo "Creating snapshot for ${SOURCE} as ${SNAPSHOT_NAME}..."
        
        kopia snapshot create \
            --config-file="${KOPIA_CONFIG}" \
            --file-mode=0644 \
            --dir-mode=0755 \
            --compression=zstd \
            --max-file-size=0 \
            "${SOURCE}"
    fi
done

# Apply maintenance (retention, compaction, etc.)
echo "Running maintenance..."
kopia maintenance run \
    --config-file="${KOPIA_CONFIG}" \
    --full=true

# Verify repository
echo "Verifying repository..."
kopia repository verify \
    --config-file="${KOPIA_CONFIG}" \
    --verify-files-percent=5

echo "=== Kopia Backup Completed: $(date) ==="