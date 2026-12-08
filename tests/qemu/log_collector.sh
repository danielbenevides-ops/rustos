#!/bin/bash
# log_collector.sh - Collect dmesg, journalctl, /var/log/*
# Usage: ./log_collector.sh <iso_path> [output_dir] [timeout_seconds]

set -euo pipefail

ISO_PATH="${1:-}"
OUTPUT_DIR="${2:-./logs}"
TIMEOUT="${3:-180}"
QEMU_BIN="${QEMU_BIN:-qemu-system-x86_64}"
SSH_PORT="${SSH_PORT:-2227}"
VNC_PORT="${VNC_PORT:-5905}"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${GREEN}[INFO]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_log() { echo -e "${BLUE}[LOG]${NC} $*"; }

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
    echo "Usage: $0 <iso_path> [output_dir] [timeout_seconds]"
    exit 1
fi

# Create output directory with timestamp
TIMESTAMP=$(date +%Y%m%d_%H%M%S)
FULL_OUTPUT_DIR="${OUTPUT_DIR}/log_collection_${TIMESTAMP}"
mkdir -p "$FULL_OUTPUT_DIR"

TEST_DIR=$(mktemp -d -t log_collector_XXXXXX)
SERIAL_LOG="$TEST_DIR/serial.log"
PID_FILE="$TEST_DIR/qemu.pid"

cleanup() {
    local exit_code=$?
    log_info "Cleaning up QEMU..."
    if [ -f "$PID_FILE" ]; then
        local pid=$(cat "$PID_FILE" 2>/dev/null || echo "")
        if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
            kill "$pid" 2>/dev/null || true
            sleep 2
            kill -9 "$pid" 2>/dev/null || true
        fi
    fi
    
    # Copy serial log to output
    if [ -f "$SERIAL_LOG" ]; then
        cp "$SERIAL_LOG" "$FULL_OUTPUT_DIR/serial.log"
    fi
    
    rm -rf "$TEST_DIR"
    log_info "Logs collected in: $FULL_OUTPUT_DIR"
    exit $exit_code
}
trap cleanup EXIT INT TERM

# Start QEMU
log_info "Starting QEMU for log collection..."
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
    -name "rustos-log-collector" || {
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
    log_error "SSH not ready after 120s, collecting from serial log only"
    sleep 10
    cp "$SERIAL_LOG" "$FULL_OUTPUT_DIR/serial.log"
    exit 0
fi

log_info "SSH ready, collecting logs..."

SSH_OPTS="-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=15 -o BatchMode=yes"

run_ssh() {
    timeout 60 ssh $SSH_OPTS -p $SSH_PORT root@localhost "$1" 2>&1 || true
}

# Function to save command output
save_log() {
    local cmd="$1"
    local filename="$2"
    log_log "Collecting: $filename"
    run_ssh "$cmd" > "$FULL_OUTPUT_DIR/$filename" 2>&1
}

# ===== Kernel Logs =====
log_log "=== Collecting Kernel Logs ==="
save_log "dmesg -T 2>/dev/null || dmesg" "dmesg.log"
save_log "dmesg -T -l err,warn 2>/dev/null || dmesg -l err,warn" "dmesg_errors_warnings.log"
save_log "cat /proc/kmsg 2>/dev/null | head -100" "kmsg.log"

# ===== Systemd/Journal Logs =====
log_log "=== Collecting Journal Logs ==="
save_log "journalctl --no-pager -b 2>/dev/null || journalctl --no-pager -n 500" "journalctl_boot.log"
save_log "journalctl --no-pager -p err..crit 2>/dev/null" "journalctl_errors.log"
save_log "journalctl --no-pager -u dhcpcd 2>/dev/null" "journalctl_dhcpcd.log"
save_log "journalctl --no-pager -u udevd 2>/dev/null" "journalctl_udevd.log"
save_log "journalctl --no-pager -u dbus 2>/dev/null" "journalctl_dbus.log"
save_log "journalctl --no-pager -u sshd 2>/dev/null" "journalctl_sshd.log"
save_log "journalctl --no-pager --list-boots 2>/dev/null" "journalctl_boots.log"

# ===== Runit Logs =====
log_log "=== Collecting Runit Logs ==="
save_log "ls -la /var/log/runit/ 2>/dev/null; cat /var/log/runit/*/current 2>/dev/null | head -200" "runit_logs.log"
save_log "sv status /etc/runit/runsvdir/default/* 2>/dev/null; sv status /var/service/* 2>/dev/null" "runit_status.log"

# ===== /var/log/* =====
log_log "=== Collecting /var/log/* ==="
save_log "find /var/log -type f -name '*.log' -o -name 'messages*' -o -name 'syslog*' -o -name 'debug*' -o -name 'auth*' 2>/dev/null | head -30 | xargs -I{} sh -c 'echo \"=== {} ===\" ; cat {} 2>/dev/null | tail -100'" "var_log_files.log"
save_log "ls -la /var/log/" "var_log_listing.log"

# Specific log files
for logfile in messages syslog debug auth.log kern.log daemon.log user.log; do
    save_log "cat /var/log/$logfile 2>/dev/null | tail -200" "var_log_${logfile}.log"
done

# ===== System Information =====
log_log "=== Collecting System Information ==="
save_log "uname -a" "uname.log"
save_log "cat /etc/os-release" "os_release.log"
save_log "cat /proc/version" "proc_version.log"
save_log "cat /proc/cmdline" "proc_cmdline.log"
save_log "lsmod" "lsmod.log"
save_log "lspci -nn 2>/dev/null" "lspci.log"
save_log "lsusb 2>/dev/null" "lsusb.log"
save_log "cat /proc/meminfo" "meminfo.log"
save_log "cat /proc/cpuinfo" "cpuinfo.log"
save_log "df -h" "df.log"
save_log "mount" "mount.log"
save_log "lsblk" "lsblk.log"
save_log "blkid 2>/dev/null" "blkid.log"

# ===== Network Information =====
log_log "=== Collecting Network Information ==="
save_log "ip addr show" "ip_addr.log"
save_log "ip route show" "ip_route.log"
save_log "ip link show" "ip_link.log"
save_log "cat /etc/resolv.conf" "resolv_conf.log"
save_log "cat /etc/hosts" "hosts.log"
save_log "netstat -tuln 2>/dev/null || ss -tuln 2>/dev/null" "netstat.log"
save_log "iptables -L -n -v 2>/dev/null || nft list ruleset 2>/dev/null" "firewall.log"

# ===== Process Information =====
log_log "=== Collecting Process Information ==="
save_log "ps aux --forest" "ps_aux.log"
save_log "pstree -p 2>/dev/null" "pstree.log"
save_log "top -b -n 1 | head -30" "top.log"

# ===== Service Status =====
log_log "=== Collecting Service Status ==="
save_log "systemctl list-units --type=service --state=running 2>/dev/null || rc-status 2>/dev/null || sv status /etc/runit/runsvdir/default/* 2>/dev/null || sv status /var/service/* 2>/dev/null" "services_running.log"
save_log "systemctl list-units --type=service --state=failed 2>/dev/null" "services_failed.log"

# ===== XBPS/Package Logs =====
log_log "=== Collecting Package Logs ==="
save_log "xbps-query -l 2>/dev/null | head -50" "xbps_installed.log"
save_log "xbps-query -L 2>/dev/null" "xbps_repos.log"
save_log "cat /var/log/xbps.log 2>/dev/null | tail -100" "xbps_log.log"

# ===== Hardware/Drivers =====
log_log "=== Collecting Hardware Information ==="
save_log "dmesg -T | grep -i -E '(usb|pci|ata|scsi|net|eth|wlan|gpu|drm|video)' 2>/dev/null" "dmesg_hardware.log"
save_log "cat /sys/class/dmi/id/* 2>/dev/null" "dmi_info.log"
save_log "lscpu 2>/dev/null" "lscpu.log"

# ===== Boot Configuration =====
log_log "=== Collecting Boot Configuration ==="
save_log "cat /boot/grub/grub.cfg 2>/dev/null; cat /boot/loader/entries/*.conf 2>/dev/null; cat /etc/default/grub 2>/dev/null" "boot_config.log"
save_log "efibootmgr -v 2>/dev/null" "efibootmgr.log"

# ===== Crash/Dump Information =====
log_log "=== Checking for Crashes/Dumps ==="
save_log "ls -la /var/crash/ 2>/dev/null; ls -la /var/lib/systemd/coredump/ 2>/dev/null" "crash_dumps.log"
save_log "coredumpctl list 2>/dev/null" "coredumpctl.log"

# ===== Audit/Security =====
log_log "=== Collecting Audit/Security Logs ==="
save_log "cat /var/log/audit/audit.log 2>/dev/null | tail -100" "audit.log"
save_log "ausearch -m AVC,USER_AVC 2>/dev/null | head -50" "selinux_avc.log"

# Copy serial log
cp "$SERIAL_LOG" "$FULL_OUTPUT_DIR/serial.log"

# Create summary
log_info "Creating log collection summary..."
cat > "$FULL_OUTPUT_DIR/SUMMARY.txt" << EOF
Log Collection Summary
======================
Date: $(date)
ISO: $ISO_PATH
QEMU PID: $QEMU_PID
Collection Duration: ${TIMEOUT}s max

Files Collected:
EOF

find "$FULL_OUTPUT_DIR" -type f -name "*.log" | sort | while read f; do
    size=$(stat -c%s "$f" 2>/dev/null || stat -f%z "$f" 2>/dev/null)
    echo "  $(basename "$f") ($(numfmt --to=iec $size 2>/dev/null || echo "${size}B"))" >> "$FULL_OUTPUT_DIR/SUMMARY.txt"
done

# Create compressed archive
log_info "Creating compressed archive..."
cd "$OUTPUT_DIR"
tar -czf "log_collection_${TIMESTAMP}.tar.gz" "log_collection_${TIMESTAMP}/"
log_info "Archive created: ${OUTPUT_DIR}/log_collection_${TIMESTAMP}.tar.gz"

log_info "Log collection complete!"
log_info "Output directory: $FULL_OUTPUT_DIR"
ls -la "$FULL_OUTPUT_DIR"

exit 0