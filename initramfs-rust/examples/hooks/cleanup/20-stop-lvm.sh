#!/bin/sh
# Deactivate LVM volume groups

set -e

if ! command -v vgchange >/dev/null 2>&1; then
    exit 0
fi

echo "Deactivating LVM volume groups..."

# Deactivate all volume groups
vgchange -an

echo "LVM volume groups deactivated."