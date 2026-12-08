#!/bin/bash
# Btrfs Defrag Daemon
# Runs periodic defragmentation on all mounted btrfs filesystems

set -euo pipefail

# Configuration
CONFIG_FILE="/etc/btrfs/defrag.conf"
LOG_FILE="/var/log/btrfs-defrag.log"
STATE_DIR="/var/lib/btrfs-defrag"
MAX_EXTENTS=100  # Defrag files with more than this many extents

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

defrag_filesystem() {
    local mountpoint="$1"

    info "Starting defrag on $mountpoint"

    # Find and defragment files with many extents
    find "$mountpoint" -type f -size +1M 2>/dev/null | while read -r file; do
        local extents=$(filefrag -v "$file" 2>/dev/null | grep -c "ext:" || echo 0)
        if [[ $extents -gt $MAX_EXTENTS ]]; then
            btrfs filesystem defrag "$file" >> "$LOG_FILE" 2>&1 &
            # Limit concurrent defrag processes
            while [[ $(jobs -r | wc -l) -ge 4 ]]; do
                sleep 1
            done
        fi
    done

    wait
    success "Defrag completed on $mountpoint"
}

daemon_loop() {
    info "Starting btrfs defrag daemon"

    while true; do
        load_config
        local mountpoints=($(get_mounted_btrfs))

        for mp in "${mountpoints[@]}"; do
            defrag_filesystem "$mp"
        done

        sleep 604800  # Weekly
    done
}

main() {
    case "${1:-daemon}" in
        daemon) daemon_loop ;;
        *) echo "Usage: $0 [daemon]"; exit 1 ;;
    esac
}

main "$@"