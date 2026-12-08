#!/bin/bash
# Btrfs Scrub Daemon
# Runs periodic scrub on all mounted btrfs filesystems

set -euo pipefail

# Configuration
CONFIG_FILE="/etc/btrfs/scrub.conf"
LOG_FILE="/var/log/btrfs-scrub.log"
STATE_DIR="/var/lib/btrfs-scrub"
INTERVAL_DAYS=7  # Scrub weekly by default

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() { echo -e "[$(date '+%Y-%m-%d %H:%M:%S')] [$1] $2"; }
info() { log "INFO" "$1"; }
warn() { log "WARN" "${YELLOW}$1${NC}"; }
error() { log "ERROR" "${RED}$1${NC}"; }
success() { log "OK" "${GREEN}$1${NC}"; }

# Load configuration
load_config() {
    if [[ -f "$CONFIG_FILE" ]]; then
        source "$CONFIG_FILE"
    fi
    mkdir -p "$STATE_DIR"
}

# Get mounted btrfs filesystems
get_mounted_btrfs() {
    findmnt -t btrfs -n -o TARGET 2>/dev/null | sort -u
}

# Check if scrub is needed
needs_scrub() {
    local mountpoint="$1"
    local state_file="$STATE_DIR/$(echo "$mountpoint" | sed 's|/|_|g').last_scrub"

    if [[ ! -f "$state_file" ]]; then
        return 0  # Never scrubbed, needs scrub
    fi

    local last_scrub=$(cat "$state_file")
    local now=$(date +%s)
    local interval_seconds=$((INTERVAL_DAYS * 86400))

    if [[ $((now - last_scrub)) -ge $interval_seconds ]]; then
        return 0
    fi

    return 1
}

# Run scrub on filesystem
run_scrub() {
    local mountpoint="$1"
    local state_file="$STATE_DIR/$(echo "$mountpoint" | sed 's|/|_|g').last_scrub"

    info "Starting scrub on $mountpoint"

    # Start scrub in background
    btrfs scrub start -B "$mountpoint" >> "$LOG_FILE" 2>&1 &
    local scrub_pid=$!

    # Wait for completion with timeout
    local timeout=86400  # 24 hours max
    local start_time=$(date +%s)

    while kill -0 $scrub_pid 2>/dev/null; do
        sleep 60
        local now=$(date +%s)
        if [[ $((now - start_time)) -gt $timeout ]]; then
            warn "Scrub timeout on $mountpoint, killing process"
            kill $scrub_pid 2>/dev/null
            return 1
        fi
    done

    local exit_code=$?
    wait $scrub_pid 2>/dev/null || true

    if [[ $exit_code -eq 0 ]]; then
        success "Scrub completed on $mountpoint"
        date +%s > "$state_file"
        return 0
    else
        error "Scrub failed on $mountpoint (exit code: $exit_code)"
        return 1
    fi
}

# Check scrub status
check_scrub_status() {
    local mountpoint="$1"
    btrfs scrub status "$mountpoint" 2>/dev/null || true
}

# Main daemon loop
daemon_loop() {
    info "Starting btrfs scrub daemon (interval: ${INTERVAL_DAYS} days)"

    while true; do
        load_config

        local mountpoints=($(get_mounted_btrfs))

        if [[ ${#mountpoints[@]} -eq 0 ]]; then
            info "No btrfs filesystems mounted"
        else
            for mp in "${mountpoints[@]}"; do
                if needs_scrub "$mp"; then
                    info "Scrub needed for $mp"
                    run_scrub "$mp" || true
                else
                    debug "Scrub not needed for $mp"
                fi
            done
        fi

        # Sleep for 1 hour before checking again
        sleep 3600
    done
}

# One-shot check mode
check_mode() {
    load_config
    local mountpoints=($(get_mounted_btrfs))

    for mp in "${mountpoints[@]}"; do
        echo "=== $mp ==="
        check_scrub_status "$mp"
        echo
    done
}

# Main
main() {
    case "${1:-daemon}" in
        daemon)
            daemon_loop
            ;;
        check)
            check_mode
            ;;
        *)
            echo "Usage: $0 [daemon|check]"
            exit 1
            ;;
    esac
}

main "$@"