#!/bin/bash
# network_test.sh - ping, DNS, HTTP download
# Usage: ./network_test.sh <iso_path> [timeout_seconds]

set -euo pipefail

ISO_PATH="${1:-}"
TIMEOUT="${2:-180}"
QEMU_BIN="${QEMU_BIN:-qemu-system-x86_64}"
SSH_PORT="${SSH_PORT:-2225}"
VNC_PORT="${VNC_PORT:-5903}"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${GREEN}[INFO]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_net() { echo -e "${BLUE}[NET]${NC} $*"; }

# Test targets
PING_HOSTS=("8.8.8.8" "1.1.1.1" "9.9.9.9")
DNS_HOSTS=("google.com" "github.com" "archive.org")
HTTP_URLS=(
    "http://httpbin.org/get"
    "http://example.com"
    "https://github.com"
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

TEST_DIR=$(mktemp -d -t network_test_XXXXXX)
SERIAL_LOG="$TEST_DIR/serial.log"
PID_FILE="$TEST_DIR/qemu.pid"
NETWORK_LOG="$TEST_DIR/network.log"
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
    if [ -f "$NETWORK_LOG" ]; then
        cp "$NETWORK_LOG" "network_test_$(date +%s).log" 2>/dev/null || true
    fi
    rm -rf "$TEST_DIR"
    exit $exit_code
}
trap cleanup EXIT INT TERM

# Start QEMU
log_info "Starting QEMU for network test..."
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
    -name "rustos-network-test" || {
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
    # Fallback: check serial log for network info
    sleep 10
    grep -i -E "(network|ip address|dhcp|eth0|ens)" "$SERIAL_LOG" >> "$NETWORK_LOG" 2>/dev/null || true
    cat "$NETWORK_LOG"
    exit 1
fi

log_info "SSH ready, running network tests..."

SSH_OPTS="-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=10 -o BatchMode=yes"

run_ssh() {
    timeout 60 ssh $SSH_OPTS -p $SSH_PORT root@localhost "$1" 2>&1 || true
}

# Basic network info
log_net "Getting network configuration..."
run_ssh "ip addr show" >> "$NETWORK_LOG"
run_ssh "ip route show" >> "$NETWORK_LOG"
run_ssh "cat /etc/resolv.conf" >> "$NETWORK_LOG"
run_ssh "cat /etc/hosts" >> "$NETWORK_LOG"

# Ping tests
log_net "Running ping tests..."
PING_PASSED=0
PING_TOTAL=0

for host in "${PING_HOSTS[@]}"; do
    PING_TOTAL=$((PING_TOTAL + 1))
    log_net "Pinging $host..."
    if run_ssh "ping -c 3 -W 5 $host" | tee -a "$NETWORK_LOG" | grep -q "3 received\|3 packets received"; then
        log_info "Ping to $host: SUCCESS"
        PING_PASSED=$((PING_PASSED + 1))
    else
        log_warn "Ping to $host: FAILED"
    fi
    echo "---" >> "$NETWORK_LOG"
done

# DNS resolution tests
log_net "Running DNS resolution tests..."
DNS_PASSED=0
DNS_TOTAL=0

for host in "${DNS_HOSTS[@]}"; do
    DNS_TOTAL=$((DNS_TOTAL + 1))
    log_net "Resolving $host..."
    if run_ssh "getent hosts $host" | tee -a "$NETWORK_LOG" | grep -q "."; then
        log_info "DNS resolution for $host: SUCCESS"
        DNS_PASSED=$((DNS_PASSED + 1))
    elif run_ssh "nslookup $host" | tee -a "$NETWORK_LOG" | grep -q "Address:"; then
        log_info "DNS resolution for $host (nslookup): SUCCESS"
        DNS_PASSED=$((DNS_PASSED + 1))
    elif run_ssh "dig +short $host" | tee -a "$NETWORK_LOG" | grep -q "."; then
        log_info "DNS resolution for $host (dig): SUCCESS"
        DNS_PASSED=$((DNS_PASSED + 1))
    else
        log_warn "DNS resolution for $host: FAILED"
    fi
    echo "---" >> "$NETWORK_LOG"
done

# HTTP download tests
log_net "Running HTTP download tests..."
HTTP_PASSED=0
HTTP_TOTAL=0

for url in "${HTTP_URLS[@]}"; do
    HTTP_TOTAL=$((HTTP_TOTAL + 1))
    log_net "Downloading $url..."
    
    # Try curl first
    if run_ssh "curl -s -f -L --max-time 30 -o /dev/null -w '%{http_code}' $url" | tee -a "$NETWORK_LOG" | grep -q "200\|301\|302"; then
        log_info "HTTP download from $url: SUCCESS"
        HTTP_PASSED=$((HTTP_PASSED + 1))
    # Try wget
    elif run_ssh "wget -q --timeout=30 --tries=1 -O /dev/null $url 2>&1" | tee -a "$NETWORK_LOG"; then
        if [ ${PIPESTATUS[0]} -eq 0 ]; then
            log_info "HTTP download from $url (wget): SUCCESS"
            HTTP_PASSED=$((HTTP_PASSED + 1))
        else
            log_warn "HTTP download from $url: FAILED"
        fi
    else
        log_warn "HTTP download from $url: FAILED"
    fi
    echo "---" >> "$NETWORK_LOG"
done

# Additional network diagnostics
log_net "Running additional network diagnostics..."
run_ssh "netstat -tuln 2>/dev/null || ss -tuln 2>/dev/null" >> "$NETWORK_LOG"
run_ssh "iptables -L -n 2>/dev/null || nft list ruleset 2>/dev/null" >> "$NETWORK_LOG"
run_ssh "cat /proc/net/dev" >> "$NETWORK_LOG"

# Display results
log_info "Network test results:"
cat "$NETWORK_LOG"

# Summary
log_info "=== NETWORK TEST SUMMARY ==="
log_info "Ping tests: $PING_PASSED/$PING_TOTAL passed"
log_info "DNS tests: $DNS_PASSED/$DNS_TOTAL passed"
log_info "HTTP tests: $HTTP_PASSED/$HTTP_TOTAL passed"

# Determine overall result
OVERALL_PASSED=0
if [ $PING_PASSED -gt 0 ]; then
    OVERALL_PASSED=1
fi
if [ $DNS_PASSED -gt 0 ]; then
    OVERALL_PASSED=1
fi
if [ $HTTP_PASSED -gt 0 ]; then
    OVERALL_PASSED=1
fi

if [ $OVERALL_PASSED -eq 1 ]; then
    log_info "Network test PASSED (at least one test category succeeded)"
    exit 0
else
    log_error "Network test FAILED (all test categories failed)"
    exit 1
fi