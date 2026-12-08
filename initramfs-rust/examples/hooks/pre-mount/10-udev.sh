#!/bin/sh
# Initialize udev and trigger device detection

set -e

echo "Starting udev..."

# Start udevd daemon
if command -v udevd >/dev/null 2>&1; then
    udevd --daemon
    echo "  udevd started"
fi

# Trigger udev for existing devices
if command -v udevadm >/dev/null 2>&1; then
    udevadm trigger --action=add --type=subsystems
    udevadm trigger --action=add --type=devices
    echo "  udev trigger completed"
    
    # Wait for udev to settle
    udevadm settle --timeout=10
    echo "  udev settled"
fi

echo "udev initialization complete."