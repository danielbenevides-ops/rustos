#!/bin/bash
# ZFS/Btrfs Restore Script

set -euo pipefail

source /etc/backup/backup.conf

SNAPSHOT="${1}"
TARGET_DATASET="${2}"

if [[ -z "${SNAPSHOT}" ]] || [[ -z "${TARGET_DATASET}" ]]; then
    echo "Usage: $0 <snapshot> <target_dataset>"
    echo "Example: $0 backup/root@auto-20240115-020000 backup/root"
    exit 1
fi

echo "Restoring snapshot ${SNAPSHOT} to ${TARGET_DATASET}..."

# Check if target exists
if zfs list -H -o name "${TARGET_DATASET}" >/dev/null 2>&1; then
    echo "Target dataset exists. Rolling back..."
    zfs rollback -r "${SNAPSHOT}"
else
    echo "Target dataset doesn't exist. Receiving from backup..."
    zfs send "${SNAPSHOT}" | zfs receive ${ZFS_SEND_RECEIVE_OPTS} "${TARGET_DATASET}"
fi

echo "Restore completed."