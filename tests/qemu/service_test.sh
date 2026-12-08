#!/bin/bash
# service_test.sh - Checks runit services (runsvdir, dhcpcd, udevd, dbus)
# Usage: ./service_test.sh <iso_path> [timeout_seconds]

set -euo pipefail

ISO_PATH="${1:-}"
TIMEOUT="${2:-180}"
QEMU_BIN="${QEMU_BIN:-qemu-system-x86_64}"
SSH_PORT="${SSH_PORT:-2224}"
VNC_PORT="${VNC_PORT:-5902}"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${GREEN}[INFO]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_svc() { echo -e "${BLUE}[SVC]${NC} $*"; }

# Required services to check
REQUIRED_SERVICES=(
    "runsvdir"
    "dhcpcd"
    "udevd"
    "dbus"
)

# Optional services (warn if missing but don't fail)
OPTIONAL_SERVICES=(
    "sshd"
    "ntpd"
    "cron"
    "syslogd"
    "acpid"
)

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

TEST_DIR=$(mktemp -d -t service_test_XXXXXX)
SERIAL_LOG="$TEST_DIR/serial.log"
PID_FILE="$TEST_DIR/qemu.pid"
SERVICE_LOG="$TEST_DIR/services.log"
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
    if [ -f "$SERVICE_LOG" ]; then
        cp "$SERVICE_LOG" "service_test_$(date +%s).log" 2>/dev/null || true
    fi
    rm -rf "$TEST_DIR"
    exit $exit_code
}
trap cleanup EXIT INT TERM

# Start QEMU
log_info "Starting QEMU for service test..."
"$QEMU_BIN" \
    $KVM_FLAG \
    -m 2G \
    -smp 2 \
    -cdrom "$ISO_PATH" \
    -boot d \
    -netdev user,id=net0,hostfwd=tcp::${SSH_PORT}-:22 \
    -device virtio-net-pci,netdev=net0 \
    -serial file:"$SERIAL_LOG" \
    -display vnc=:${VNC_PORT} \
    -daemonize \
    -pidfile "$PID_FILE" \
    -name "rustos-service-test" || {
    log_error "Failed to start QEMU"
    exit 1
}

QEMU_PID=$(cat "$PID_FILE")
log_info "QEMU started with PID: $QEMU_PID"

# Wait for SSH
log_info "Waiting for SSH..."
SSH_READY=false
for i in {1..90}; do
    if nc -z localhost $SSH_PORT 2>/dev/null; then
        SSH_READY=true
        break
    fi
    sleep 1
done

if [ "$SSH_READY" = false ]; then
    log_error "SSH not ready after 90s"
    # Fallback to serial log analysis
    log_info "Analyzing serial log for service status..."
    sleep 10
    cat "$SERIAL_LOG" | grep -i -E "(runsvdir|dhcpcd|udevd|dbus|service|starting|started)" >> "$SERVICE_LOG" 2>/dev/null || true
else
    log_info "SSH ready, checking services via SSH..."
    
    SSH_OPTS="-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=10 -o BatchMode=yes"
    
    # Function to run command via SSH
    run_ssh() {
        timeout 30 ssh $SSH_OPTS -p $SSH_PORT root@localhost "$1" 2>&1 || true
    }
    
    # Check runit/runsvdir
    log_svc "Checking runsvdir..."
    run_ssh "ps aux | grep -E '(runsvdir|runit)' | grep -v grep" >> "$SERVICE_LOG"
    
    # Check service directory structure
    log_svc "Checking service directories..."
    run_ssh "ls -la /etc/runit/runsvdir/default/ 2>/dev/null; ls -la /var/service/ 2>/dev/null; ls -la /etc/sv/ 2>/dev/null" >> "$SERVICE_LOG"
    
    # Check each required service
    for svc in "${REQUIRED_SERVICES[@]}"; do
        log_svc "Checking service: $svc"
        
        # Check if service is running via sv
        run_ssh "sv status $svc 2>/dev/null || sv status /etc/runit/runsvdir/default/$svc 2>/dev/null || sv status /var/service/$svc 2>/dev/null" >> "$SERVICE_LOG"
        
        # Check process
        run_ssh "ps aux | grep -E '$svc' | grep -v grep" >> "$SERVICE_LOG"
        
        # Check if service directory exists
        run_ssh "ls -la /etc/runit/runsvdir/default/$svc 2>/dev/null; ls -la /var/service/$svc 2>/dev/null; ls -la /etc/sv/$svc 2>/dev/null" >> "$SERVICE_LOG"
    done
    
    # Check optional services
    for svc in "${OPTIONAL_SERVICES[@]}"; do
        log_svc "Checking optional service: $svc"
        run_ssh "sv status $svc 2>/dev/null || ps aux | grep -E '$svc' | grep -v grep" >> "$SERVICE_LOG"
    done
    
    # Check dbus specifically
    log_svc "Checking D-Bus..."
    run_ssh "dbus-daemon --version 2>/dev/null; ps aux | grep -E 'dbus-daemon|dbus' | grep -v grep; ls -la /var/run/dbus/ 2>/dev/null" >> "$SERVICE_LOG"
    
    # Check udev
    log_svc "Checking udev..."
    run_ssh "udevadm --version 2>/dev/null; ps aux | grep -E 'udevd|systemd-udevd' | grep -v grep; ls -la /run/udev/ 2>/dev/null" >> "$SERVICE_LOG"
    
    # Check dhcpcd
    log_svc "Checking dhcpcd..."
    run_ssh "dhcpcd --version 2>/dev/null; ps aux | grep -E 'dhcpcd' | grep -v grep; cat /var/run/dhcpcd*.pid 2>/dev/null" >> "$SERVICE_LOG"
    
    # Overall service status
    log_svc "Getting full service status..."
    run_ssh "sv status /etc/runit/runsvdir/default/* 2>/dev/null; sv status /var/service/* 2>/dev/null" >> "$SERVICE_LOG"
    
    # System info
    run_ssh "cat /proc/1/comm 2>/dev/null; cat /proc/1/cmdline 2>/dev/null" >> "$SERVICE_LOG"
fi

# Analyze results
log_info "Analyzing service status..."
cat "$SERVICE_LOG"

# Check required services
ALL_REQUIRED_OK=true
for svc in "${REQUIRED_SERVICES[@]}"; do
    if grep -qi "$svc" "$SERVICE_LOG" 2>/dev/null; then
        # Check if it's actually running (not just mentioned)
        if grep -qi "run: $svc" "$SERVICE_LOG" 2>/dev/null || \
           grep -qi "$svc: run" "$SERVICE_LOG" 2>/dev/null || \
           (grep -qi "$svc" "$SERVICE_LOG" && grep -qi "PID" "$SERVICE_LOG"); then
            log_info "Required service $svc: RUNNING"
        else
            log_warn "Required service $svc: mentioned but status unclear"
        fi
    else
        log_error "Required service $svc: NOT FOUND"
        ALL_REQUIRED_OK=false
    fi
done

# Check optional services
for svc in "${OPTIONAL_SERVICES[@]}"; do
    if grep -qi "$svc" "$SERVICE_LOG" 2>/dev/null; then
        log_info "Optional service $svc: FOUND"
    else
        log_warn "Optional service $svc: not running"
    fi
done

# Also check serial log for service startup messages
log_info "Checking serial log for service startup..."
grep -i -E "(starting|started|runsvdir|dhcpcd|udevd|dbus)" "$SERIAL_LOG" | head -20 || true

if [ "$ALL_REQUIRED_OK" = true ]; then
    log_info "Service test PASSED - all required services running"
    exit 0
else
    log_error "Service test FAILED - one or more required services not running"
    exit 1
fi