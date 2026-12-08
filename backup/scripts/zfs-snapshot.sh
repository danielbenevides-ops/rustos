#!/bin/bash
# ZFS/Btrfs Snapshot Script
# Send/receive for replication

set -euo pipefail

source /etc/backup/backup.conf

LOG_FILE="${LOG_DIR}/zfs-snapshot-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "${LOG_FILE}") 2>&1

echo "=== ZFS Snapshot Started: $(date) ==="

TIMESTAMP=$(date +"%Y%m%d-%H%M%S")
SNAPSHOT_NAME="${ZFS_SNAPSHOT_PREFIX}-${TIMESTAMP}"

# Create snapshots for each dataset
for DATASET in ${ZFS_DATASETS}; do
    FULL_SNAPSHOT="${DATASET}@${SNAPSHOT_NAME}"
    
    echo "Creating snapshot: ${FULL_SNAPSHOT}"
    zfs snapshot "${FULL_SNAPSHOT}"
    
    # Send to backup pool if remote
    if [[ -n "${ZFS_BACKUP_POOL:-}" ]]; then
        echo "Sending snapshot to backup pool..."
        if zfs list -H -o name "${ZFS_BACKUP_POOL}/${DATASET}" >/dev/null 2>&1; then
            # Incremental send
            LAST_SNAP=$(zfs list -H -t snapshot -o name -S creation -d 1 "${DATASET}" | head -2 | tail -1 | cut -d'@' -f2)
            if [[ -n "${LAST_SNAP}" ]]; then
                zfs send -i "${DATASET}@${LAST_SNAP}" "${FULL_SNAPSHOT}" | \
                    zfs receive ${ZFS_SEND_RECEIVE_OPTS} "${ZFS_BACKUP_POOL}/${DATASET}"
            else
                # Full send
                zfs send "${FULL_SNAPSHOT}" | \
                    zfs receive ${ZFS_SEND_RECEIVE_OPTS} "${ZFS_BACKUP_POOL}/${DATASET}"
            fi
        else
            # First send
            zfs send "${FULL_SNAPSHOT}" | \
                zfs receive ${ZFS_SEND_RECEIVE_OPTS} "${ZFS_BACKUP_POOL}/${DATASET}"
        fi
    fi
done

# Prune old snapshots
echo "Pruning old snapshots..."
for DATASET in ${ZFS_DATASETS}; do
    # Keep hourly
    zfs list -H -t snapshot -o name -S creation -d 1 "${DATASET}" | \
        grep "${ZFS_SNAPSHOT_PREFIX}-" | \
        tail -n +$((ZFS_KEEP_HOURLY + 1)) | \
        xargs -r -n1 zfs destroy
    
    # Keep daily (handled by zfs-auto-snapshot or similar)
done

# If using sanoid/syncoid for advanced policy
if command -v sanoid >/dev/null 2>&1; then
    echo "Running sanoid for advanced retention..."
    sanoid --config-file=/etc/sanoid/sanoid.conf
fi

echo "=== ZFS Snapshot Completed: $(date) ==="