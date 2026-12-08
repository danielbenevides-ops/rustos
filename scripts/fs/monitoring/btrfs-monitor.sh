#!/bin/bash
# btrfs Filesystem Monitor Daemon
# Continuous monitoring of btrfs filesystem health

set -euo pipefail

LOG_FILE="/var/log/btrfs/monitor.log"
INTERVAL=300
ALERT_EMAIL=""
WEBHOOK_URL=""

usage() {
    cat <<EOF
Usage: $0 [OPTIONS]

btrfs Filesystem Monitor Daemon

Options:
    -i, --interval SECONDS  Check interval (default: $INTERVAL)
    -l, --log FILE          Log file (default: $LOG_FILE)
    -e, --email EMAIL       Alert email address
    -w, --webhook URL       Webhook URL for alerts
    -o, --once              Run once and exit
    -h, --help              Show this help
EOF
}

log() { echo "[$(date '+%Y-%m-%d %H:%M:%S')] $*" | tee -a "$LOG_FILE"; }
alert() { log "ALERT: $*"; send_alert "$*"; }

send_alert() {
    local msg="$1"
    [ -n "$ALERT_EMAIL" ] && echo "$msg" | mail -s "btrfs Alert" "$ALERT_EMAIL" 2>/dev/null || true
    [ -n "$WEBHOOK_URL" ] && curl -s -X POST -H "Content-Type: application/json" -d "{\"text\":\"$msg\"}" "$WEBHOOK_URL" 2>/dev/null || true
    logger -t btrfs-monitor -p daemon.err "$msg"
}

check_filesystem() {
    local mountpoint="$1"
    local issues=0

    # Check if mounted
    if ! findmnt "$mountpoint" >/dev/null 2>&1; then
        alert "Filesystem $mountpoint is not mounted"
        return 1
    fi

    # Check filesystem usage
    local usage_output
    usage_output=$(btrfs filesystem usage "$mountpoint" 2>/dev/null) || return 1

    # Parse usage
    local total used unallocated
    total=$(echo "$usage_output" | grep -E 'Device size:' | head -1 | awk '{print $3}')
    used=$(echo "$usage_output" | grep -E 'Device allocated:' | head -1 | awk '{print $3}')
    unallocated=$(echo "$usage_output" | grep -E 'Device unallocated:' | head -1 | awk '{print $3}')

    if [ -n "$total" ] && [ -n "$used" ] && [ "$total" -gt 0 ]; then
        local pct=$((used * 100 / total))
        if [ "$pct" -ge 95 ]; then
            alert "btrfs $mountpoint is at ${pct}% used (critical)"
            issues=$((issues + 1))
        elif [ "$pct" -ge 90 ]; then
            alert "btrfs $mountpoint is at ${pct}% used (warning)"
            issues=$((issues + 1))
        elif [ "$pct" -ge 80 ]; then
            log "btrfs $mountpoint is at ${pct}% used"
        fi
    fi

    # Check device stats for errors
    local stats_output
    stats_output=$(btrfs device stats "$mountpoint" 2>/dev/null) || true

    if echo "$stats_output" | grep -qE '[0-9]+$' && ! echo "$stats_output" | grep -qE '^\s*0\s*$'; then
        # Has non-zero errors
        alert "btrfs $mountpoint has device errors:\n$stats_output"
        issues=$((issues + 1))
    fi

    # Check scrub status
    local scrub_output
    scrub_output=$(btrfs scrub status "$mountpoint" 2>/dev/null) || true

    if echo "$scrub_output" | grep -q "running"; then
        log "btrfs $mountpoint: scrub running - $scrub_output"
    elif echo "$scrub_output" | grep -q "finished"; then
        if echo "$scrub_output" | grep -q "error"; then
            alert "btrfs $mountpoint: scrub found errors - $scrub_output"
            issues=$((issues + 1))
        else
            log "btrfs $mountpoint: scrub completed - $scrub_output"
        fi
    fi

    # Check balance status
    local balance_output
    balance_output=$(btrfs balance status "$mountpoint" 2>/dev/null) || true

    if echo "$balance_output" | grep -q "running"; then
        log "btrfs $mountpoint: balance running - $balance_output"
    fi

    # Check kernel logs for btrfs errors
    if dmesg -T -l err,crit,alert,emerg 2>/dev/null | grep -qi "btrfs.*$mountpoint"; then
        alert "btrfs $mountpoint: kernel errors detected in dmesg"
        issues=$((issues + 1))
    fi

    return $issues
}

# Parse arguments
ONCE=false

while [ $# -gt 0 ]; do
    case "$1" in
        -i|--interval)
            INTERVAL="$2"
            shift 2
            ;;
        -l|--log)
            LOG_FILE="$2"
            shift 2
            ;;
        -e|--email)
            ALERT_EMAIL="$2"
            shift 2
            ;;
        -w|--webhook)
            WEBHOOK_URL="$2"
            shift 2
            ;;
        -o|--once)
            ONCE=true
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "Unknown option: $1"
            usage
            exit 1
            ;;
    esac
done

# Ensure log directory exists
mkdir -p "$(dirname "$LOG_FILE")"

log "Starting btrfs monitor (interval: ${INTERVAL}s)"

while true; do
    for mountpoint in $(findmnt -t btrfs -o TARGET -n 2>/dev/null); do
        check_filesystem "$mountpoint" || true
    done

    [ "$ONCE" = true ] && break
    sleep "$INTERVAL"
done

log "btrfs monitor stopped"