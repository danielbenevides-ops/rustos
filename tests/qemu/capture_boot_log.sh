#!/bin/bash
# capture_boot_log.sh - Boot RustOS ISO and capture serial log to file
# Usage: ./capture_boot_log.sh <iso_path> [output_log_file] [timeout]
# Run on Linux with KVM

set -euo pipefail

ISO_PATH="${1:-}"
OUTPUT_LOG="${2:-rustos_boot_$(date +%Y%m%d_%H%M%S).log}"
TIMEOUT="${3:-300}"

QEMU_BIN="${QEMU_BIN:-qemu-system-x86_64}"
OVMF_CODE="${OVMF_CODE:-/usr/share/OVMF/OVMF_CODE.fd}"
OVMF_VARS="${OVMF_VARS:-/usr/share/OVMF/OVMF_VARS.fd}"

if [[ -z "$ISO_PATH" ]] || [[ ! -f "$ISO_PATH" ]]; then
    echo "Usage: $0 <iso_path> [output_log_file] [timeout_seconds]"
    echo "ISO not found: $ISO_PATH"
    exit 1
fi

# Check prerequisites
if [[ ! -r /dev/kvm ]] || [[ ! -w /dev/kvm ]]; then
    echo "ERROR: KVM not accessible. Run: sudo usermod -aG kvm \$USER"
    exit 1
fi

if [[ ! -f "$OVMF_CODE" ]] || [[ ! -f "$OVMF_VARS" ]]; then
    echo "ERROR: OVMF firmware not found. Install edk2-ovmf package."
    exit 1
fi

SSH_PORT=$((2222 + RANDOM % 1000))
VNC_PORT=$((5900 + RANDOM % 100))
MAC_ADDR=$(printf '52:54:00:%02x:%02x:%02x' $((RANDOM%256)) $((RANDOM%256)) $((RANDOM%256)))

TEST_DIR=$(mktemp -d -t rustos_boot_XXXXXX)
SERIAL_LOG="$TEST_DIR/serial.log"
PID_FILE="$TEST_DIR/qemu.pid"

cleanup() {
    if [[ -f "$PID_FILE" ]]; then
        local pid=$(cat "$PID_FILE" 2>/dev/null || echo "")
        if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
            kill "$pid" 2>/dev/null || true
            sleep 2
            kill -9 "$pid" 2>/dev/null || true
        fi
    fi
    # Save log on exit
    if [[ -f "$SERIAL_LOG" ]]; then
        cp "$SERIAL_LOG" "$OUTPUT_LOG"
        echo "Boot log saved to: $OUTPUT_LOG"
    fi
    rm -rf "$TEST_DIR"
}
trap cleanup EXIT INT TERM

echo "Starting QEMU with UEFI..."
echo "  ISO: $ISO_PATH"
echo "  Serial log: $SERIAL_LOG"
echo "  SSH port: $SSH_PORT"

"$QEMU_BIN" \
    -accel kvm \
    -m 2G \
    -smp 2 \
    -machine q35 \
    -cpu host \
    -bios "$OVMF_CODE" \
    -drive if=pflash,format=raw,file="$OVMF_VARS" \
    -cdrom "$ISO_PATH" \
    -boot d \
    -netdev user,id=net0,hostfwd=tcp::${SSH_PORT}-:22 \
    -device virtio-net-pci,netdev=net0,mac="$MAC_ADDR" \
    -serial file:"$SERIAL_LOG" \
    -display vnc=:${VNC_PORT} \
    -daemonize \
    -pidfile "$PID_FILE" \
    -name "rustos-boot-capture" || {
    echo "Failed to start QEMU"
    exit 1
}

QEMU_PID=$(cat "$PID_FILE")
echo "QEMU started with PID: $QEMU_PID"

# Wait for boot
START_TIME=$(date +%s)
LOGIN_FOUND=false

while (( $(date +%s) - START_TIME < TIMEOUT )); do
    ELAPSED=$(($(date +%s) - START_TIME))
    
    if [[ -f "$SERIAL_LOG" ]]; then
        if grep -q "login:" "$SERIAL_LOG" 2>/dev/null || \
           grep -q "rustos login:" "$SERIAL_LOG" 2>/dev/null || \
           grep -q "# " "$SERIAL_LOG" 2>/dev/null || \
           grep -q "\$ " "$SERIAL_LOG" 2>/dev/null; then
            LOGIN_FOUND=true
            echo "Login prompt detected at ${ELAPSED}s"
            break
        fi
    fi
    
    if ! kill -0 "$QEMU_PID" 2>/dev/null; then
        echo "QEMU process died"
        break
    fi
    
    sleep 1
done

BOOT_TIME=$(($(date +%s) - START_TIME))

if [[ "$LOGIN_FOUND" == true ]]; then
    echo "SUCCESS: Booted to login prompt in ${BOOT_TIME}s"
else
    echo "TIMEOUT: No login prompt after ${BOOT_TIME}s"
fi

# Wait a bit more for services to start
echo "Waiting 10s for services to stabilize..."
sleep 10

# Copy final log
cp "$SERIAL_LOG" "$OUTPUT_LOG"
echo "Boot log saved to: $OUTPUT_LOG"

# Show summary
echo ""
echo "=== Boot Log Summary ==="
echo "Total boot time: ${BOOT_TIME}s"
echo "Login reached: $LOGIN_FOUND"
echo ""

# Check for services in log
for svc in runit udevd dhcpcd; do
    if grep -qi "$svc" "$OUTPUT_LOG"; then
        echo "Service $svc: MENTIONED IN LOG"
    else
        echo "Service $svc: NOT FOUND IN LOG"
    fi
done

exit 0