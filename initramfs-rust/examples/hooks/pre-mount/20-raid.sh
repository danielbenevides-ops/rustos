#!/bin/sh
# Assemble RAID arrays

set -e

if ! command -v mdadm >/dev/null 2>&1; then
    echo "mdadm not available, skipping RAID assembly"
    exit 0
fi

echo "Assembling RAID arrays..."

# Assemble all arrays from config
mdadm --assemble --scan --run

# Also try to auto-detect
mdadm --assemble --scan --auto=yes

echo "RAID assembly complete."