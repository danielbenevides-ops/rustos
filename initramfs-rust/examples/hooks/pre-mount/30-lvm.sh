#!/bin/sh
# Activate LVM volume groups

set -e

if ! command -v vgscan >/dev/null 2>&1; then
    echo "LVM tools not available, skipping LVM activation"
    exit 0
fi

echo "Activating LVM volume groups..."

# Scan for volume groups
vgscan --mknodes

# Activate all volume groups
vgchange -ay

echo "LVM activation complete."