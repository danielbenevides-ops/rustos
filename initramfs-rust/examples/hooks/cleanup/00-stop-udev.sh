#!/bin/sh
# Stop udev daemon

set -e

echo "Stopping udev..."

if command -v udevadm >/dev/null 2>&1; then
    udevadm control --exit
    echo "  udevd stopped"
fi