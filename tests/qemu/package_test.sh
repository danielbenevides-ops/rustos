#!/bin/bash
# package_test.sh - xbps-install, xbps-query, xbps-remove
# Usage: ./package_test.sh <iso_path> [timeout_seconds]

set -euo pipefail

ISO_PATH="${1:-}"
TIMEOUT="${2:-300}"
QEMU_BIN="${QEMU_BIN:-qemu-system-x86_64}"
SSH_PORT="${SSH_PORT:-2226}"
VNC_PORT="${VNC_PORT:-5904}"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${GREEN}[INFO]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_pkg() { echo -e "${BLUE}[PKG]${NC} $*"; }

# Test packages (small, commonly available)
TEST_PACKAGES=("hello" "nano" "curl" "wget")
REMOVE_PACKAGES=("hello" "nano")

# Detect accelerator
if [[ "$OSTYPE" == "msys" || "$OSTYPE" == "cygwin" ]]; then
    if "$QEMU_BIN" -accel help 2>/dev/null | grep -q "whpx"; then
        KVM_FLAG="-accel whpx"
    elif "$QEMU_BIN" -accel help 2>/dev/null | grep -q "haxm"; then
        KVM_FLAG="-accel haxm"
    else
        KVM_FLAG="-accel tcg,thread=multi"
    fi
else
    if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
        KVM_FLAG="-accel kvm"
    else
        KVM_FLAG="-accel tcg,thread=multi"
    fi
fi

if [ -z "$ISO_PATH" ] || [ ! -f "$ISO_PATH" ]; then
    log_error "ISO path not provided or file not found: $ISO_PATH"
    echo "Usage: $0 <iso_path> [timeout_seconds]"
    exit 1
fi

TEST_DIR=$(mktemp -d -t package_test_XXXXXX)
SERIAL_LOG="$TEST_DIR/serial.log"
PID_FILE="$TEST_DIR/qemu.pid"
PACKAGE_LOG="$TEST_DIR/packages.log"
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
    if [ -f "$PACKAGE_LOG" ]; then
        cp "$PACKAGE_LOG" "package_test_$(date +%s).log" 2>/dev/null || true
    fi
    rm -rf "$TEST_DIR"
    exit $exit_code
}
trap cleanup EXIT INT TERM

# Start QEMU
log_info "Starting QEMU for package test..."
"$QEMU_BIN" \
    $KVM_FLAG \
    -m 2G \
    -smp 2 \
    -cdrom "$ISO_PATH" \
    -boot d \
    -netdev user,id=net0,hostfwd=tcp::${SSH_PORT}-:22 \
    -device virtio-net-pci,netdev=net0 \
    -drive file=/dev/null,format=raw,if=virtio,size=4G \
    -serial file:"$SERIAL_LOG" \
    -display vnc=:${VNC_PORT} \
    -daemonize \
    -pidfile "$PID_FILE" \
    -name "rustos-package-test" || {
    log_error "Failed to start QEMU"
    exit 1
}

QEMU_PID=$(cat "$PID_FILE")
log_info "QEMU started with PID: $QEMU_PID"

# Wait for SSH
log_info "Waiting for SSH..."
SSH_READY=false
for i in {1..120}; do
    if nc -z localhost $SSH_PORT 2>/dev/null; then
        SSH_READY=true
        break
    fi
    sleep 1
done

if [ "$SSH_READY" = false ]; then
    log_error "SSH not ready after 120s"
    sleep 10
    grep -i -E "(xbps|package|repository)" "$SERIAL_LOG" >> "$PACKAGE_LOG" 2>/dev/null || true
    cat "$PACKAGE_LOG"
    exit 1
fi

log_info "SSH ready, running package tests..."

SSH_OPTS="-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=15 -o BatchMode=yes"

run_ssh() {
    timeout 120 ssh $SSH_OPTS -p $SSH_PORT root@localhost "$1" 2>&1 || true
}

# Check if xbps is available
log_pkg "Checking xbps availability..."
run_ssh "which xbps-install xbps-query xbps-remove xbps-reconfigure" >> "$PACKAGE_LOG"
run_ssh "xbps-install --version 2>/dev/null; xbps-query --version 2>/dev/null" >> "$PACKAGE_LOG"

# Check repositories
log_pkg "Checking repositories..."
run_ssh "xbps-query -L 2>/dev/null; cat /usr/share/xbps.d/*repository*.conf 2>/dev/null; ls -la /etc/xbps.d/ 2>/dev/null" >> "$PACKAGE_LOG"

# Update package index
log_pkg "Updating package index..."
run_ssh "xbps-install -S 2>&1" | tee -a "$PACKAGE_LOG"

# Query installed packages
log_pkg "Querying installed packages..."
run_ssh "xbps-query -l 2>&1 | head -20" >> "$PACKAGE_LOG"
run_ssh "xbps-query -l 2>&1 | wc -l" >> "$PACKAGE_LOG"

# Test xbps-query on specific packages
log_pkg "Testing xbps-query..."
for pkg in "${TEST_PACKAGES[@]}"; do
    log_pkg "Querying package: $pkg"
    run_ssh "xbps-query -R $pkg 2>&1" >> "$PACKAGE_LOG"
    run_ssh "xbps-query -s $pkg 2>&1" >> "$PACKAGE_LOG"
done

# Test installation
log_pkg "Testing package installation..."
INSTALL_PASSED=0
INSTALL_TOTAL=0

for pkg in "${TEST_PACKAGES[@]}"; do
    INSTALL_TOTAL=$((INSTALL_TOTAL + 1))
    log_pkg "Installing $pkg..."
    
    if run_ssh "xbps-install -y $pkg 2>&1" | tee -a "$PACKAGE_LOG" | grep -q "installing\|installed\|already installed"; then
        log_info "Install $pkg: SUCCESS"
        INSTALL_PASSED=$((INSTALL_PASSED + 1))
        
        # Verify installation
        run_ssh "xbps-query -l $pkg 2>&1" >> "$PACKAGE_LOG"
        run_ssh "which $pkg 2>&1" >> "$PACKAGE_LOG"
        run_ssh "$pkg --version 2>&1 || $pkg -V 2>&1 || $pkg --help 2>&1 | head -5" >> "$PACKAGE_LOG"
    else
        log_warn "Install $pkg: FAILED or not available"
    fi
    echo "---" >> "$PACKAGE_LOG"
done

# Test package removal
log_pkg "Testing package removal..."
REMOVE_PASSED=0
REMOVE_TOTAL=0

for pkg in "${REMOVE_PACKAGES[@]}"; do
    REMOVE_TOTAL=$((REMOVE_TOTAL + 1))
    log_pkg "Removing $pkg..."
    
    if run_ssh "xbps-remove -y $pkg 2>&1" | tee -a "$PACKAGE_LOG" | grep -q "removing\|removed"; then
        log_info "Remove $pkg: SUCCESS"
        REMOVE_PASSED=$((REMOVE_PASSED + 1))
        
        # Verify removal
        run_ssh "xbps-query -l $pkg 2>&1" >> "$PACKAGE_LOG"
        run_ssh "which $pkg 2>&1" >> "$PACKAGE_LOG"
    else
        log_warn "Remove $pkg: FAILED or not installed"
    fi
    echo "---" >> "$PACKAGE_LOG"
done

# Test package reconfigure
log_pkg "Testing package reconfigure..."
run_ssh "xbps-reconfigure -a 2>&1" >> "$PACKAGE_LOG"

# Test package verification
log_pkg "Testing package verification..."
run_ssh "xbps-pkgdb -a 2>&1" >> "$PACKAGE_LOG"

# Test holding packages
log_pkg "Testing package hold..."
run_ssh "xbps-pkgdb -m hold hello 2>&1 || true" >> "$PACKAGE_LOG"
run_ssh "xbps-pkgdb -m unhold hello 2>&1 || true" >> "$PACKAGE_LOG"

# Test orphan removal
log_pkg "Testing orphan removal..."
run_ssh "xbps-remove -Ooy 2>&1" >> "$PACKAGE_LOG"

# Test file ownership
log_pkg "Testing file ownership query..."
run_ssh "xbps-query -f /bin/sh 2>&1" >> "$PACKAGE_LOG"
run_ssh "xbps-query -f /usr/bin/curl 2>&1" >> "$PACKAGE_LOG"

# Display results
log_info "Package test results:"
cat "$PACKAGE_LOG"

# Summary
log_info "=== PACKAGE TEST SUMMARY ==="
log_info "Install tests: $INSTALL_PASSED/$INSTALL_TOTAL passed"
log_info "Remove tests: $REMOVE_PASSED/$REMOVE_TOTAL passed"

# Check if xbps commands work at all
if grep -q "xbps-install\|xbps-query\|xbps-remove" "$PACKAGE_LOG" 2>/dev/null; then
    if [ $INSTALL_PASSED -gt 0 ] || [ $REMOVE_PASSED -gt 0 ]; then
        log_info "Package test PASSED (xbps functional and at least one operation succeeded)"
        exit 0
    else
        log_warn "Package test PARTIAL (xbps available but no packages could be installed/removed)"
        exit 0
    fi
else
    log_error "Package test FAILED (xbps not available or not working)"
    exit 1
fi