#!/bin/bash
# USB Writer for RustOS Recovery ISO
# Safely writes ISO to USB drive

set -euo pipefail

ISO_FILE=""
USB_DEVICE=""
VERIFY=false
FORCE=false

usage() {
    cat <<EOF
Usage: usb-writer.sh [OPTIONS] ISO_FILE USB_DEVICE

Options:
  -v, --verify      Verify write after completion
  -f, --force       Skip confirmation prompt
  -h, --help        Show this help

Examples:
  usb-writer.sh rustos-recovery.iso /dev/sdX
  usb-writer.sh -v rustos-recovery.iso /dev/sdX
EOF
}

while [[ $# -gt 0 ]]; do
    case $1 in
        -v|--verify) VERIFY=true; shift ;;
        -f|--force) FORCE=true; shift ;;
        -h|--help) usage; exit 0 ;;
        *)
            if [[ -z "$ISO_FILE" ]]; then
                ISO_FILE="$1"
            elif [[ -z "$USB_DEVICE" ]]; then
                USB_DEVICE="$1"
            else
                echo "Too many arguments"
                usage
                exit 1
            fi
            shift
            ;;
    esac
done

[[ -z "$ISO_FILE" || -z "$USB_DEVICE" ]] && { usage; exit 1; }

[[ ! -f "$ISO_FILE" ]] && { echo "ISO file not found: $ISO_FILE"; exit 1; }
[[ ! -b "$USB_DEVICE" ]] && { echo "Device not found: $USB_DEVICE"; exit 1; }

# Check if device is mounted
if mount | grep -q "^$USB_DEVICE"; then
    echo "ERROR: $USB_DEVICE is mounted. Unmount first."
    exit 1
fi

# Check if any partition is mounted
for part in ${USB_DEVICE}*; do
    if mount | grep -q "^$part "; then
        echo "ERROR: Partition $part is mounted. Unmount first."
        exit 1
    fi
done

echo "=== USB Writer for RustOS Recovery ==="
echo "ISO:  $ISO_FILE"
echo "USB:  $USB_DEVICE"
echo ""
echo "WARNING: This will DESTROY all data on $USB_DEVICE"
echo ""

if [[ "$FORCE" != "true" ]]; then
    read -p "Continue? Type 'YES' to confirm: " confirm
    [[ "$confirm" != "YES" ]] && { echo "Aborted"; exit 1; }
fi

echo "Writing ISO to USB..."
dd if="$ISO_FILE" of="$USB_DEVICE" bs=4M status=progress conv=fsync
sync

echo "Write completed."

if [[ "$VERIFY" == "true" ]]; then
    echo "Verifying..."
    ISO_SIZE=$(stat -c%s "$ISO_FILE")
    dd if="$USB_DEVICE" bs=4M count=$((ISO_SIZE / 4194304 + 1)) 2>/dev/null | \
    cmp -n "$ISO_SIZE" - "$ISO_FILE" && echo "Verification PASSED" || echo "Verification FAILED"
fi

echo "Done. You can now boot from the USB drive."