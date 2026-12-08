#!/bin/bash
# Btrfs Balance Daemon
# Runs periodic balance on all mounted btrfs filesystems

set -euo pipefail

# Configuration
CONFIG_FILE="/etc/btrfs/balance.conf"
LOG_FILE="/var/log/btrfs-balance.log"
STATE_DIR="/var/lib/btrfs-balance"
USAGE_THRESHOLD=75  # Balance when usage > 75%

log() { echo -e "[$(date '+%Y-%m-%d %H:%M:%S')] [$1] $2"; }
info() { log "INFO" "$1"; }
warn() { log "WARN" "$1"; }
error() { log "ERROR" "$1"; }
success() { log "OK" "$1"; }

load_config() {
    if [[ -f "$CONFIG_FILE" ]]; then
        source "$CONFIG_FILE"
    fi
    mkdir -p "$STATE_DIR"
}

get_mounted_btrfs() {
    findmnt -t btrfs -n -o TARGET 2>/dev/null | sort -u
}

get_usage() {
    local mountpoint="$1"
    btrfs filesystem usage -b "$mountpoint" 2>/dev/null | \
        awk '/Device size:/ {size=$3} /Device allocated:/ {alloc=$3} END {if(size>0) printf "%.0f", (alloc/size)*100; else print 0}'
}

run_balance() {
    local mountpoint="$1"
    local usage="$2"

    info "Starting balance on $mountpoint (usage: ${usage}%)"

    # Run balance with usage filter
    btrfs balance start -dusage="$usage" -musage="$usage" "$mountpoint" >> "$LOG_FILE" 2>&1

    if [[ $? -eq 0 ]]; then
        success "Balance completed on $mountpoint"
    else
        error "Balance failed on $mountpoint"
    fi
}

daemon_loop() {
    info "Starting btrfs balance daemon"

    while true; do
        load_config
        local mountpoints=($(get_mounted_btrfs))

        for mp in "${mountpoints[@]}"; do
            local usage=$(get_usage "$mp")
            if [[ $usage -gt $USAGE_THRESHOLD ]]; then
                run_balance "$mp" "$usage"
            fi
        done

        sleep 86400  # Check daily
    done
}

main() {
    case "${1:-daemon}" in
        daemon) daemon_loop ;;
        *) echo "Usage: $0 [daemon]"; exit 1 ;;
    esac
}

main "$@"