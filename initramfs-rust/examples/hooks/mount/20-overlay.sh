#!/bin/sh
# Setup overlay filesystem for live boot

set -e

# Only run if overlay is requested
if [ "$OVERLAY" != "1" ] && [ "$LIVE" != "1" ]; then
    exit 0
fi

if ! command -v mount >/dev/null 2>&1; then
    echo "mount not available, skipping overlay"
    exit 0
fi

echo "Setting up overlay filesystem..."

# Overlay directories
LOWERDIR="${LOWERDIR:-/sysroot/ro}"
UPPERDIR="${UPPERDIR:-/sysroot/rw/upper}"
WORKDIR="${WORKDIR:-/sysroot/rw/work}"
MOUNTPOINT="${MOUNTPOINT:-/sysroot}"

# Create directories
mkdir -p "$LOWERDIR" "$UPPERDIR" "$WORKDIR"

# Move current root to lowerdir
mount --move /sysroot "$LOWERDIR"

# Mount overlay
mount -t overlay overlay -o lowerdir="$LOWERDIR",upperdir="$UPPERDIR",workdir="$WORKDIR" "$MOUNTPOINT"

echo "Overlay filesystem mounted at $MOUNTPOINT"
echo "  Lower: $LOWERDIR"
echo "  Upper: $UPPERDIR"
echo "  Work:  $WORKDIR"