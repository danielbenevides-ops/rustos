#!/bin/sh
# Stop RAID arrays

set -e

if ! command -v mdadm >/dev/null 2>&1; then
    exit 0
fi

echo "Stopping RAID arrays..."

# Stop all arrays
mdadm --stop --scan

echo "RAID arrays stopped."