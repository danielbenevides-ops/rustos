#!/bin/bash
# Unified Filesystem Monitor
# Runs both ZFS and btrfs monitoring

set -euo pipefail

LOG_FILE="/var/log/fs-monitor.log"

log() { echo -e "[$(date '+%Y-%m-%d %H:%M:%S')] $*"; }
info() { log "INFO: $*"; }
warn() { log "WARN: $*"; }
error() { log "ERROR: $*"; }

# Run ZFS monitor if available
if command -v zfs-monitor.sh >/dev/null 2>&1; then
    info "Running ZFS health check"
    zfs-monitor.sh check >> "$LOG_FILE" 2>&1 || warn "ZFS monitor returned non-zero"
fi

# Run btrfs monitor if available
if command -v btrfs-monitor.sh >/dev/null 2>&1; then
    info "Running btrfs health check"
    btrfs-monitor.sh check >> "$LOG_FILE" 2>&1 || warn "btrfs monitor returned non-zero"
fi

info "Filesystem monitoring complete"