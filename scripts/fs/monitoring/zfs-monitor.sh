#!/bin/bash
# ZFS Pool Monitor Daemon
# Continuous monitoring of ZFS pool health

set -euo pipefail

LOG_FILE="/var/log/zfs/monitor.log"
INTERVAL=300
ALERT_EMAIL=""
WEBHOOK_URL=""

usage() {
    cat <<EOF
Usage: $0 [OPTIONS]

ZFS Pool Monitor Daemon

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
    [ -n "$ALERT_EMAIL" ] && echo "$msg" | mail -s "ZFS Alert" "$ALERT_EMAIL" 2>/dev/null || true
    [ -n "$WEBHOOK_URL" ] && curl -s -X POST -H "Content-Type: application/json" -d "{\"text\":\"$msg\"}" "$WEBHOOK_URL" 2>/dev/null || true
    logger -t zfs-monitor -p daemon.err "$msg"
}

check_pool() {
    local pool="$1"
    local issues=0

    # Get pool status
    local status_output
    status_output=$(zpool status "$pool" 2>/dev/null) || return 1

    # Check state
    local state
    state=$(echo "$status_output" | grep -E '^state:' | awk '{print $2}')
    if [ "$state" != "ONLINE" ]; then
        alert "Pool $pool state is $state (expected ONLINE)"
        issues=$((issues + 1))
    fi

    # Check for errors
    local cksum_errors read_errors write_errors
    cksum_errors=$(echo "$status_output" | grep -E 'CKSUM' | awk '{sum+=$2} END {print sum+0}')
    read_errors=$(echo "$status_output" | grep -E 'READ' | awk '{sum+=$2} END {print sum+0}')
    write_errors=$(echo "$status_output" | grep -E 'WRITE' | awk '{sum+=$2} END {print sum+0}')

    if [ "${cksum_errors:-0}" -gt 0 ]; then
        alert "Pool $pool has ${cksum_errors} checksum errors"
        issues=$((issues + 1))
    fi
    if [ "${read_errors:-0}" -gt 0 ]; then
        alert "Pool $pool has ${read_errors} read errors"
        issues=$((issues + 1))
    fi
    if [ "${write_errors:-0}" -gt 0 ]; then
        alert "Pool $pool has ${write_errors} write errors"
        issues=$((issues + 1))
    fi

    # Check capacity
    local capacity
    capacity=$(zpool list -H -o capacity "$pool" 2>/dev/null | sed 's/%//')
    if [ -n "$capacity" ]; then
        if [ "$capacity" -ge 95 ]; then
            alert "Pool $pool is at ${capacity}% capacity (critical)"
            issues=$((issues + 1))
        elif [ "$capacity" -ge 90 ]; then
            alert "Pool $pool is at ${capacity}% capacity (warning)"
            issues=$((issues + 1))
        elif [ "$capacity" -ge 80 ]; then
            log "Pool $pool is at ${capacity}% capacity"
        fi
    fi

    # Check scrub status
    local scrub_line
    scrub_line=$(echo "$status_output" | grep -E '^ *scan:' | head -1)
    if echo "$scrub_line" | grep -q "in progress"; then
        log "Pool $pool: scrub in progress - $scrub_line"
    elif echo "$scrub_line" | grep -q "repaired"; then
        alert "Pool $pool: scrub repaired errors - $scrub_line"
        issues=$((issues + 1))
    elif echo "$scrub_line" | grep -q "error"; then
        alert "Pool $pool: scrub found uncorrectable errors - $scrub_line"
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

log "Starting ZFS monitor (interval: ${INTERVAL}s)"

while true; do
    for pool in $(zpool list -H -o name 2>/dev/null); do
        check_pool "$pool" || true
    done

    [ "$ONCE" = true ] && break
    sleep "$INTERVAL"
done

log "ZFS monitor stopped"