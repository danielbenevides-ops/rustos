#!/bin/bash
# boot_test.sh - Boots ISO and waits for login prompt
# Usage: ./boot_test.sh <iso_path> [timeout_seconds]

set -euo pipefail

ISO_PATH="${1:-}"
TIMEOUT="${2:-120}"
QEMU_BIN="${QEMU_BIN:-qemu-system-x86_64}"
KVM_FLAG=""
SSH_PORT="${SSH_PORT:-2222}"
VNC_PORT="${VNC_PORT:-5900}"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

log_info() { echo -e "${GREEN}[INFO]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

# Detect KVM availability on Windows
if [[ "$OSTYPE" == "msys" || "$OSTYPE" == "cygwin" ]]; then
    # On Windows with QEMU, check for HAXM or WHPX
    if "$QEMU_BIN" -accel help 2>/dev/null | grep -q "whpx"; then
        KVM_FLAG="-accel whpx"
        log_info "Using WHPX accelerator"
    elif "$QEMU_BIN" -accel help 2>/dev/null | grep -q "haxm"; then
        KVM_FLAG="-accel haxm"
        log_info "Using HAXM accelerator"
    else
        KVM_FLAG="-accel tcg,thread=multi"
        log_warn "No hardware accelerator found, using TCG"
    fi
else
    # Linux/macOS - try KVM
    if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
        KVM_FLAG="-accel kvm"
        log_info "Using KVM accelerator"
    else
        KVM_FLAG="-accel tcg,thread=multi"
        log_warn "KVM not available, using TCG"
    fi
fi

# Validate ISO path
if [ -z "$ISO_PATH" ] || [ ! -f "$ISO_PATH" ]; then
    log_error "ISO path not provided or file not found: $ISO_PATH"
    echo "Usage: $0 <iso_path> [timeout_seconds]"
    exit 1
fi

log_info "Booting ISO: $ISO_PATH"
log_info "Timeout: ${TIMEOUT}s"
log_info "QEMU: $QEMU_BIN $KVM_FLAG"

# Create temporary directory for this test run
TEST_DIR=$(mktemp -d -t boot_test_XXXXXX)
SERIAL_LOG="$TEST_DIR/serial.log"
PID_FILE="$TEST_DIR/qemu.pid"
SCREENSHOT_DIR="$TEST_DIR/screenshots"
mkdir -p "$SCREENSHOT_DIR"

cleanup() {
    local exit_code=$?
    log_info "Cleaning up..."
    if [ -f "$PID_FILE" ]; then
        local pid=$(cat "$PID_FILE" 2>/dev/null || echo "")
        if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
            kill "$pid" 2>/dev/null || true
            sleep 2
            kill -9 "$pid" 2>/dev/null || true
        fi
    fi
    # Save logs for debugging
    if [ -f "$SERIAL_LOG" ]; then
        cp "$SERIAL_LOG" "boot_test_serial_$(date +%s).log" 2>/dev/null || true
    fi
    rm -rf "$TEST_DIR"
    exit $exit_code
}
trap cleanup EXIT INT TERM

# Start QEMU
log_info "Starting QEMU..."
"$QEMU_BIN" \
    $KVM_FLAG \
    -m 2G \
    -smp 2 \
    -cdrom "$ISO_PATH" \
    -boot d \
    -netdev user,id=net0,hostfwd=tcp::${SSH_PORT}-:22 \
    -device virtio-net-pci,netdev=net0 \
    -drive file=/dev/null,format=raw,if=virtio \
    -serial file:"$SERIAL_LOG" \
    -display vnc=:${VNC_PORT} \
    -daemonize \
    -pidfile "$PID_FILE" \
    -name "rustos-boot-test" || {
    log_error "Failed to start QEMU"
    exit 1
}

QEMU_PID=$(cat "$PID_FILE")
log_info "QEMU started with PID: $QEMU_PID"

# Wait for login prompt
log_info "Waiting for login prompt (timeout: ${TIMEOUT}s)..."
START_TIME=$(date +%s)
LOGIN_FOUND=false

while [ $(($(date +%s) - START_TIME)) -lt $TIMEOUT ]; do
    if grep -q "login:" "$SERIAL_LOG" 2>/dev/null; then
        LOGIN_FOUND=true
        break
    fi
    if grep -q "Welcome to" "$SERIAL_LOG" 2>/dev/null; then
        LOGIN_FOUND=true
        break
    fi
    if grep -q "rustos login:" "$SERIAL_LOG" 2>/dev/null; then
        LOGIN_FOUND=true
        break
    fi
    sleep 1
done

if [ "$LOGIN_FOUND" = true ]; then
    log_info "Login prompt detected successfully!"
    # Show last few lines of serial log
    tail -20 "$SERIAL_LOG"
    exit 0
else
    log_error "Login prompt not found within ${TIMEOUT}s"
    log_error "Serial log content:"
    cat "$SERIAL_LOG" || true
    
    # Try to capture screenshot on failure
    if command -v ffmpeg &> /dev/null; then
        log_info "Attempting to capture screenshot..."
        ffmpeg -y -vnc "localhost:${VNC_PORT}" -vframes 1 "$SCREENSHOT_DIR/failure_$(date +%s).png" 2>/dev/null || true
    fi
    exit 1
fi