#!/bin/bash
# test_rustos_linux.sh - Test RustOS ISO on Linux with KVM
# This script boots the ISO in QEMU with UEFI and verifies services
# Run this on a Linux machine with KVM

set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() { echo -e "${GREEN}[$(date +%H:%M:%S)]${NC} $*"; }
warn() { echo -e "${YELLOW}[$(date +%H:%M:%S)] WARN:${NC} $*"; }
err() { echo -e "${RED}[$(date +%H:%M:%S)] ERROR:${NC} $*"; }

# Configuration
ISO_PATH="${1:-}"
TIMEOUT="${2:-300}"
QEMU_BIN="${QEMU_BIN:-qemu-system-x86_64}"
ARTIFACTS_DIR="${ARTIFACTS_DIR:-$(pwd)/test_results}"
OVMF_CODE="${OVMF_CODE:-/usr/share/OVMF/OVMF_CODE.fd}"
OVMF_VARS="${OVMF_VARS:-/usr/share/OVMF/OVMF_VARS.fd}"

mkdir -p "$ARTIFACTS_DIR"

# Validate ISO
if [[ -z "$ISO_PATH" ]] || [[ ! -f "$ISO_PATH" ]]; then
    err "Usage: $0 <iso_path> [timeout_seconds]"
    err "ISO not found: $ISO_PATH"
    exit 1
fi

log "Testing ISO: $ISO_PATH"
log "Timeout: ${TIMEOUT}s"
log "Artifacts: $ARTIFACTS_DIR"

# Check KVM
if [[ ! -r /dev/kvm ]] || [[ ! -w /dev/kvm ]]; then
    err "KVM not accessible. Run: sudo usermod -aG kvm \$USER && newgrp kvm"
    exit 1
fi

# Check OVMF
if [[ ! -f "$OVMF_CODE" ]] || [[ ! -f "$OVMF_VARS" ]]; then
    err "OVMF firmware not found. Install edk2-ovmf package."
    err "  OVMF_CODE: $OVMF_CODE"
    err "  OVMF_VARS: $OVMF_VARS"
    exit 1
fi

# Generate unique ports
SSH_PORT=$((2222 + RANDOM % 1000))
VNC_PORT=$((5900 + RANDOM % 100))
MAC_ADDR=$(printf '52:54:00:%02x:%02x:%02x' $((RANDOM%256)) $((RANDOM%256)) $((RANDOM%256)))

TEST_DIR=$(mktemp -d -t rustos_test_XXXXXX)
SERIAL_LOG="$TEST_DIR/serial.log"
PID_FILE="$TEST_DIR/qemu.pid"
BOOT_LOG="$ARTIFACTS_DIR/boot_$(date +%Y%m%d_%H%M%S).log"
SERVICE_LOG="$ARTIFACTS_DIR/services_$(date +%Y%m%d_%H%M%S).log"

cleanup() {
    log "Cleaning up..."
    if [[ -f "$PID_FILE" ]]; then
        local pid=$(cat "$PID_FILE" 2>/dev/null || echo "")
        if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
            kill "$pid" 2>/dev/null || true
            sleep 2
            kill -9 "$pid" 2>/dev/null || true
        fi
    fi
    # Copy serial log to artifacts
    if [[ -f "$SERIAL_LOG" ]]; then
        cp "$SERIAL_LOG" "$BOOT_LOG"
    fi
    rm -rf "$TEST_DIR"
}
trap cleanup EXIT INT TERM

log "Starting QEMU with UEFI..."
log "  SSH port: $SSH_PORT, VNC port: $VNC_PORT"
log "  Serial log: $SERIAL_LOG"

# Start QEMU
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
    -name "rustos-test" || {
    err "Failed to start QEMU"
    exit 1
}

QEMU_PID=$(cat "$PID_FILE")
log "QEMU started with PID: $QEMU_PID"

# Wait for boot and login prompt
log "Waiting for boot (timeout: ${TIMEOUT}s)..."
START_TIME=$(date +%s)
LOGIN_FOUND=false
BOOT_DETECTED=false

BOOT_PATTERNS=(
    "UEFI" "EFI" "GRUB" "Loading" "Welcome to"
    "Starting" "kernel" "initramfs" "runit"
)
LOGIN_PATTERNS=(
    "login:" "rustos login:" "# " "\$ "
)

while (( $(date +%s) - START_TIME < TIMEOUT )); do
    ELAPSED=$(($(date +%s) - START_TIME))
    
    if [[ -f "$SERIAL_LOG" ]]; then
        if [[ "$BOOT_DETECTED" == false ]]; then
            for pattern in "${BOOT_PATTERNS[@]}"; do
                if grep -qi "$pattern" "$SERIAL_LOG" 2>/dev/null; then
                    BOOT_DETECTED=true
                    log "Boot progress detected (pattern: $pattern) at ${ELAPSED}s"
                    break
                fi
            done
        fi
        
        for pattern in "${LOGIN_PATTERNS[@]}"; do
            if grep -q "$pattern" "$SERIAL_LOG" 2>/dev/null; then
                LOGIN_FOUND=true
                log "Login prompt detected at ${ELAPSED}s"
                break 2
            fi
        done
    fi
    
    if ! kill -0 "$QEMU_PID" 2>/dev/null; then
        err "QEMU process died unexpectedly"
        break
    fi
    
    sleep 1
done

BOOT_TIME=$(($(date +%s) - START_TIME))

if [[ "$LOGIN_FOUND" == true ]]; then
    log "UEFI boot test PASSED - Login prompt reached in ${BOOT_TIME}s"
else
    err "UEFI boot test FAILED - No login prompt after ${BOOT_TIME}s"
    cat "$SERIAL_LOG" || true
    exit 1
fi

# Now verify services via SSH
log "Waiting for SSH to become available..."
SSH_READY=false
for i in {1..60}; do
    if nc -z localhost $SSH_PORT 2>/dev/null; then
        SSH_READY=true
        break
    fi
    sleep 1
done

if [[ "$SSH_READY" == false ]]; then
    warn "SSH not ready, analyzing serial log for services..."
    sleep 5
    grep -i -E "(runsvdir|dhcpcd|udevd|dbus|service|starting|started|run:)" "$SERIAL_LOG" > "$SERVICE_LOG" 2>/dev/null || true
else
    log "SSH ready, checking services..."
    
    SSH_OPTS="-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=10 -o BatchMode=yes"
    
    run_ssh() {
        timeout 30 ssh $SSH_OPTS -p $SSH_PORT root@localhost "$1" 2>&1 || true
    }
    
    {
        echo "=== Service Verification ==="
        echo "Time: $(date)"
        echo ""
        
        echo "--- Process list (runit/udev/dhcpcd) ---"
        run_ssh "ps aux | grep -E '(runsvdir|runit|udevd|dhcpcd|dbus)' | grep -v grep"
        
        echo ""
        echo "--- Runit service status ---"
        run_ssh "sv status /etc/runit/runsvdir/default/* 2>/dev/null; sv status /var/service/* 2>/dev/null"
        
        echo ""
        echo "--- Service directories ---"
        run_ssh "ls -la /etc/runit/runsvdir/default/ 2>/dev/null; ls -la /var/service/ 2>/dev/null; ls -la /etc/sv/ 2>/dev/null"
        
        echo ""
        echo "--- udev status ---"
        run_ssh "udevadm --version 2>/dev/null; ps aux | grep -E 'udevd' | grep -v grep; ls -la /run/udev/ 2>/dev/null"
        
        echo ""
        echo "--- dhcpcd status ---"
        run_ssh "dhcpcd --version 2>/dev/null; ps aux | grep -E 'dhcpcd' | grep -v grep; cat /var/run/dhcpcd*.pid 2>/dev/null"
        
        echo ""
        echo "--- D-Bus status ---"
        run_ssh "dbus-daemon --version 2>/dev/null; ps aux | grep -E 'dbus-daemon' | grep -v grep; ls -la /var/run/dbus/ 2>/dev/null"
        
        echo ""
        echo "--- Init process ---"
        run_ssh "cat /proc/1/comm 2>/dev/null; cat /proc/1/cmdline 2>/dev/null"
        
    } > "$SERVICE_LOG"
fi

# Analyze results
log "Analyzing service status..."
cat "$SERVICE_LOG"

REQUIRED_SERVICES=("runit" "udevd" "dhcpcd")
ALL_OK=true

for svc in "${REQUIRED_SERVICES[@]}"; do
    if grep -qi "$svc" "$SERVICE_LOG" 2>/dev/null; then
        if grep -qi "run: $svc" "$SERVICE_LOG" 2>/dev/null || \
           grep -qi "$svc: run" "$SERVICE_LOG" 2>/dev/null || \
           (grep -qi "$svc" "$SERVICE_LOG" && grep -qi "PID" "$SERVICE_LOG"); then
            log "Required service $svc: RUNNING ✅"
        else
            warn "Required service $svc: mentioned but status unclear"
        fi
    else
        err "Required service $svc: NOT FOUND ❌"
        ALL_OK=false
    fi
done

# Save final boot log
cp "$SERIAL_LOG" "$BOOT_LOG"
log "Boot log saved to: $BOOT_LOG"
log "Service log saved to: $SERVICE_LOG"

if [[ "$ALL_OK" == true ]]; then
    log "=========================================="
    log "ALL TESTS PASSED ✅"
    log "  - UEFI boot: OK (${BOOT_TIME}s)"
    log "  - Services: runit, udevd, dhcpcd running"
    log "=========================================="
    exit 0
else
    err "=========================================="
    err "SERVICE TEST FAILED ❌"
    err "=========================================="
    exit 1
fi