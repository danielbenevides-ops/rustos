#!/bin/bash
# uefi_boot_iso_test.sh - Boots RustOS ISO with OVMF UEFI firmware and verifies boot to prompt
# Usage: ./uefi_boot_iso_test.sh <iso_path> [timeout_seconds]
# Runs without admin/root privileges using WHPX/KVM/TCG acceleration

set -euo pipefail

ISO_PATH="${1:-}"
TIMEOUT="${2:-180}"
QEMU_BIN="${QEMU_BIN:-qemu-system-x86_64}"
CONFIG_FILE="${CONFIG_FILE:-H:/rustos/tests/qemu/config/qemu-config.yaml}"
ARTIFACTS_DIR="${ARTIFACTS_DIR:-H:/rustos/tests/qemu/artifacts}"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${GREEN}[INFO]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_debug() { echo -e "${BLUE}[DEBUG]${NC} $*"; }

# OVMF firmware paths - try multiple common locations
OVMF_CODE_PATHS=(
    "/usr/share/OVMF/OVMF_CODE.fd"
    "/usr/share/edk2/ovmf/OVMF_CODE.fd"
    "/usr/share/edk2/x64/OVMF_CODE.fd"
    "/usr/share/qemu/OVMF_CODE.fd"
    "C:\\Program Files\\qemu\\share\\qemu\\OVMF_CODE.fd"
    "/mnt/c/Program Files/qemu/share/qemu/OVMF_CODE.fd"
    "${OVMF_CODE:-}"
)

OVMF_VARS_PATHS=(
    "/usr/share/OVMF/OVMF_VARS.fd"
    "/usr/share/edk2/ovmf/OVMF_VARS.fd"
    "/usr/share/edk2/x64/OVMF_VARS.fd"
    "/usr/share/qemu/OVMF_VARS.fd"
    "C:\\Program Files\\qemu\\share\\qemu\\OVMF_VARS.fd"
    "/mnt/c/Program Files/qemu/share/qemu/OVMF_VARS.fd"
    "${OVMF_VARS:-}"
)

# Find OVMF firmware files
find_ovmf() {
    local var_name="$1"
    shift
    local paths=("$@")
    
    for path in "${paths[@]}"; do
        if [ -n "$path" ] && [ -f "$path" ]; then
            echo "$path"
            return 0
        fi
    done
    return 1
}

OVMF_CODE=$(find_ovmf OVMF_CODE "${OVMF_CODE_PATHS[@]}") || {
    log_error "OVMF_CODE.fd not found. Tried paths:"
    for p in "${OVMF_CODE_PATHS[@]}"; do
        [ -n "$p" ] && echo "  $p"
    done
    log_error "Set OVMF_CODE env var or install edk2-ovmf package"
    exit 1
}

OVMF_VARS=$(find_ovmf OVMF_VARS "${OVMF_VARS_PATHS[@]}") || {
    log_error "OVMF_VARS.fd not found. Tried paths:"
    for p in "${OVMF_VARS_PATHS[@]}"; do
        [ -n "$p" ] && echo "  $p"
    done
    log_error "Set OVMF_VARS env var or install edk2-ovmf package"
    exit 1
}

log_info "Using OVMF_CODE: $OVMF_CODE"
log_info "Using OVMF_VARS: $OVMF_VARS"

# Detect accelerator (no root/admin required)
KVM_FLAG=""
if [[ "$OSTYPE" == "msys" || "$OSTYPE" == "cygwin" || "$OSTYPE" == "win32" ]]; then
    # Windows - use WHPX (Windows Hypervisor Platform) or HAXM or TCG
    if "$QEMU_BIN" -accel help 2>/dev/null | grep -q "whpx"; then
        KVM_FLAG="-accel whpx"
        log_info "Using WHPX accelerator (Windows Hypervisor Platform)"
    elif "$QEMU_BIN" -accel help 2>/dev/null | grep -q "haxm"; then
        KVM_FLAG="-accel haxm"
        log_info "Using HAXM accelerator"
    else
        KVM_FLAG="-accel tcg,thread=multi"
        log_warn "No hardware accelerator found, using TCG (software emulation)"
    fi
else
    # Linux/macOS - try KVM first, fallback to TCG
    if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
        KVM_FLAG="-accel kvm"
        log_info "Using KVM accelerator"
    else
        KVM_FLAG="-accel tcg,thread=multi"
        log_warn "KVM not available (no /dev/kvm access), using TCG"
    fi
fi

# Validate ISO path
if [ -z "$ISO_PATH" ] || [ ! -f "$ISO_PATH" ]; then
    log_error "ISO path not provided or file not found: $ISO_PATH"
    echo "Usage: $0 <iso_path> [timeout_seconds]"
    exit 1
fi

# Create temporary directory for this test run
TEST_DIR=$(mktemp -d -t uefi_boot_iso_XXXXXX)
SERIAL_LOG="$TEST_DIR/serial.log"
PID_FILE="$TEST_DIR/qemu.pid"
BOOT_LOG="$TEST_DIR/boot.log"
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
        cp "$SERIAL_LOG" "$ARTIFACTS_DIR/uefi_boot_iso_serial_$(date +%s).log" 2>/dev/null || true
    fi
    if [ -f "$BOOT_LOG" ]; then
        cp "$BOOT_LOG" "$ARTIFACTS_DIR/uefi_boot_iso_$(date +%s).log" 2>/dev/null || true
    fi
    rm -rf "$TEST_DIR"
    exit $exit_code
}
trap cleanup EXIT INT TERM

# Start QEMU with UEFI
log_info "Starting QEMU with UEFI firmware..."
log_info "ISO: $ISO_PATH"
log_info "Timeout: ${TIMEOUT}s"
log_info "QEMU: $QEMU_BIN $KVM_FLAG"

# Generate a random MAC address for consistent network
MAC_ADDR=$(printf '52:54:00:%02x:%02x:%02x' $((RANDOM%256)) $((RANDOM%256)) $((RANDOM%256)))
SSH_PORT=$((2222 + RANDOM % 1000))
VNC_PORT=$((5900 + RANDOM % 100))

"$QEMU_BIN" \
    $KVM_FLAG \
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
    -name "rustos-uefi-iso-boot-test" || {
    log_error "Failed to start QEMU"
    exit 1
}

QEMU_PID=$(cat "$PID_FILE")
log_info "QEMU started with PID: $QEMU_PID"
log_info "SSH port: $SSH_PORT, VNC port: $VNC_PORT"
log_info "Serial log: $SERIAL_LOG"

# Wait for boot and login prompt
log_info "Waiting for UEFI boot and login prompt (timeout: ${TIMEOUT}s)..."
START_TIME=$(date +%s)
LOGIN_FOUND=false
BOOT_DETECTED=false

# Patterns to detect boot progress
UEFI_PATTERNS=(
    "UEFI"
    "EFI"
    "GRUB"
    "Loading"
    "Welcome to"
    "Starting"
    "kernel"
    "initramfs"
    "systemd"
    "runit"
    "login:"
    "rustos login:"
    "# "
    "\$ "
)

while [ $(($(date +%s) - START_TIME)) -lt $TIMEOUT ]; do
    ELAPSED=$(($(date +%s) - START_TIME))
    
    if [ -f "$SERIAL_LOG" ]; then
        # Check for boot progress
        if [ "$BOOT_DETECTED" = false ]; then
            for pattern in "${UEFI_PATTERNS[@]}"; do
                if grep -qi "$pattern" "$SERIAL_LOG" 2>/dev/null; then
                    BOOT_DETECTED=true
                    log_info "Boot progress detected (pattern: $pattern) at ${ELAPSED}s"
                    break
                fi
            done
        fi
        
        # Check for login prompt
        if grep -q "login:" "$SERIAL_LOG" 2>/dev/null; then
            LOGIN_FOUND=true
            log_info "Login prompt detected at ${ELAPSED}s"
            break
        fi
        if grep -q "Welcome to" "$SERIAL_LOG" 2>/dev/null; then
            LOGIN_FOUND=true
            log_info "Welcome message detected at ${ELAPSED}s"
            break
        fi
        if grep -q "rustos login:" "$SERIAL_LOG" 2>/dev/null; then
            LOGIN_FOUND=true
            log_info "RustOS login prompt detected at ${ELAPSED}s"
            break
        fi
        if grep -q "# " "$SERIAL_LOG" 2>/dev/null; then
            LOGIN_FOUND=true
            log_info "Root shell prompt detected at ${ELAPSED}s"
            break
        fi
        if grep -q "\$ " "$SERIAL_LOG" 2>/dev/null; then
            LOGIN_FOUND=true
            log_info "User shell prompt detected at ${ELAPSED}s"
            break
        fi
    fi
    
    # Check if QEMU process died
    if ! kill -0 "$QEMU_PID" 2>/dev/null; then
        log_error "QEMU process died unexpectedly"
        break
    fi
    
    sleep 1
done

# Save boot log
if [ -f "$SERIAL_LOG" ]; then
    cp "$SERIAL_LOG" "$BOOT_LOG"
    log_info "Boot log saved to: $BOOT_LOG"
fi

TIMESTAMP=$(date +%Y%m%d_%H%M%S)
mkdir -p "$ARTIFACTS_DIR"

if [ "$LOGIN_FOUND" = true ]; then
    log_info "UEFI Boot ISO Test PASSED - Login prompt reached!"
    log_info "Boot time: ${ELAPSED}s"
    
    # Show last 30 lines of serial log
    echo ""
    echo "=== Last 30 lines of boot log ==="
    tail -30 "$SERIAL_LOG"
    echo "=== End of boot log ==="
    
    # Save final log to artifacts directory
    cp "$SERIAL_LOG" "$ARTIFACTS_DIR/uefi_boot_iso_serial_${TIMESTAMP}.log"
    cp "$BOOT_LOG" "$ARTIFACTS_DIR/uefi_boot_iso_${TIMESTAMP}.log"
    log_info "Logs copied to $ARTIFACTS_DIR"
    
    exit 0
else
    log_error "UEFI Boot ISO Test FAILED - Login prompt not found within ${TIMEOUT}s"
    log_error "Serial log content:"
    cat "$SERIAL_LOG" || true
    
    # Try to capture screenshot on failure
    if command -v ffmpeg &> /dev/null; then
        log_info "Attempting to capture screenshot..."
        ffmpeg -y -vnc "localhost:${VNC_PORT}" -vframes 1 "$SCREENSHOT_DIR/failure_$(date +%s).png" 2>/dev/null || true
        # Copy screenshot if created
        if [ -f "$SCREENSHOT_DIR/failure_$(date +%s).png" ]; then
            cp "$SCREENSHOT_DIR/failure_$(date +%s).png" "$ARTIFACTS_DIR/uefi_boot_iso_failure_${TIMESTAMP}.png" 2>/dev/null || true
        fi
    fi
    
    # Save failure logs
    cp "$SERIAL_LOG" "$ARTIFACTS_DIR/uefi_boot_iso_serial_FAILED_${TIMESTAMP}.log" 2>/dev/null || true
    cp "$BOOT_LOG" "$ARTIFACTS_DIR/uefi_boot_iso_FAILED_${TIMESTAMP}.log" 2>/dev/null || true
    
    exit 1
fi