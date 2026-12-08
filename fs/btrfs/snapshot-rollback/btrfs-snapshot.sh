#!/bin/bash
# Btrfs Automated Snapshot Script
# Creates periodic snapshots and manages retention policies

set -euo pipefail

# Configuration
CONFIG_FILE="/etc/btrfs/snapshot.conf"
LOG_FILE="/var/log/btrfs-snapshot.log"
LOCK_FILE="/var/lock/btrfs-snapshot.lock"

# Default retention policies
DEFAULT_RETENTION=(
    "frequent:15min:4"      # Every 15 minutes, keep 4 (1 hour)
    "hourly:1h:24"          # Hourly, keep 24 (1 day)
    "daily:1d:31"           # Daily, keep 31 (1 month)
    "weekly:1w:8"           # Weekly, keep 8 (2 months)
    "monthly:1M:12"         # Monthly, keep 12 (1 year)
    "yearly:1y:10"          # Yearly, keep 10 (10 years)
)

load_config() {
    if [[ -f "$CONFIG_FILE" ]]; then
        source "$CONFIG_FILE"
    fi

    SUBVOLUMES="${SUBVOLUMES:-/}"
    EXCLUDE_SUBVOLUMES="${EXCLUDE_SUBVOLUMES:-}"
    RETENTION_POLICIES="${RETENTION_POLICIES:-${DEFAULT_RETENTION[*]}}"
    SNAPSHOT_PREFIX="${SNAPSHOT_PREFIX:-auto}"
    SNAPSHOT_DIR="${SNAPSHOT_DIR:-/.snapshots}"
    DRY_RUN="${DRY_RUN:-false}"
    VERBOSE="${VERBOSE:-false}"
}

log() {
    local level="$1"; shift
    local msg="$*"
    local timestamp=$(date '+%Y-%m-%d %H:%M:%S')
    echo "[$timestamp] [$level] $msg" | tee -a "$LOG_FILE"
}
info() { log "INFO" "$@"; }
warn() { log "WARN" "$@"; }
error() { log "ERROR" "$@"; }
debug() { [[ "$VERBOSE" == "true" ]] && log "DEBUG" "$@"; }

acquire_lock() {
    exec 200>"$LOCK_FILE"
    if ! flock -n 200; then
        error "Another snapshot process is running"
        exit 1
    fi
}

release_lock() {
    flock -u 200
    exec 200>&-
}

is_excluded() {
    local subvol="$1"
    for excluded in $EXCLUDE_SUBVOLUMES; do
        if [[ "$subvol" == "$excluded"* ]]; then
            return 0
        fi
    done
    return 1
}

create_snapshot() {
    local subvol="$1"
    local label="$2"
    local timestamp=$(date '+%Y%m%d-%H%M%S')
    local snap_name="${SNAPSHOT_PREFIX}-${label}-${timestamp}"
    local snap_path="${subvol}${SNAPSHOT_DIR}/${snap_name}"

    debug "Creating snapshot: $snap_path"

    if [[ "$DRY_RUN" == "true" ]]; then
        info "[DRY RUN] Would create: $snap_path"
        return 0
    fi

    # Ensure snapshot directory exists
    mkdir -p "${subvol}${SNAPSHOT_DIR}"

    if btrfs subvolume snapshot -r "$subvol" "$snap_path"; then
        info "Created snapshot: $snap_path"
        return 0
    else
        error "Failed to create snapshot: $snap_path"
        return 1
    fi
}

parse_retention() {
    local policy="$1"
    local label="${policy%%:*}"
    local rest="${policy#*:}"
    local interval="${rest%%:*}"
    local count="${rest#*:}"
    echo "$label $interval $count"
}

interval_to_seconds() {
    local interval="$1"
    local num="${interval%[smhdwMy]}"
    local unit="${interval#$num}"

    case "$unit" in
        s) echo $((num)) ;;
        m) echo $((num * 60)) ;;
        h) echo $((num * 3600)) ;;
        d) echo $((num * 86400)) ;;
        w) echo $((num * 604800)) ;;
        M) echo $((num * 2592000)) ;;
        y) echo $((num * 31536000)) ;;
        *) echo 0 ;;
    esac
}

get_existing_snapshots() {
    local subvol="$1"
    local label="$2"
    find "${subvol}${SNAPSHOT_DIR}" -maxdepth 1 -name "${SNAPSHOT_PREFIX}-${label}-*" -type d 2>/dev/null | \
        xargs -r ls -dt | sort -r
}

prune_snapshots() {
    local subvol="$1"
    local label="$2"
    local keep_count="$3"

    local snapshots=($(get_existing_snapshots "$subvol" "$label"))
    local count=${#snapshots[@]}

    if [[ $count -le $keep_count ]]; then
        debug "No pruning needed for $subvol ($label): $count <= $keep_count"
        return 0
    fi

    local to_delete=("${snapshots[@]:$keep_count}")

    for snap in "${to_delete[@]}"; do
        debug "Pruning snapshot: $snap"
        if [[ "$DRY_RUN" == "true" ]]; then
            info "[DRY RUN] Would delete: $snap"
        else
            if btrfs subvolume delete "$snap"; then
                info "Deleted snapshot: $snap"
            else
                error "Failed to delete snapshot: $snap"
            fi
        fi
    done
}

process_subvolume() {
    local subvol="$1"

    if is_excluded "$subvol"; then
        debug "Skipping excluded subvolume: $subvol"
        return 0
    fi

    # Verify it's a btrfs subvolume
    if ! btrfs subvolume show "$subvol" >/dev/null 2>&1; then
        debug "Not a btrfs subvolume: $subvol"
        return 0
    fi

    debug "Processing subvolume: $subvol"

    for policy in $RETENTION_POLICIES; do
        local label interval count
        read -r label interval count <<< "$(parse_retention "$policy")"

        local last_snap=$(get_existing_snapshots "$subvol" "$label" | head -1)
        local should_create=false

        if [[ -z "$last_snap" ]]; then
            should_create=true
        else
            local last_time=$(stat -c %Y "$last_snap" 2>/dev/null || echo 0)
            local now_epoch=$(date +%s)
            local interval_sec=$(interval_to_seconds "$interval")
            if [[ $((now_epoch - last_time)) -ge $interval_sec ]]; then
                should_create=true
            fi
        fi

        if [[ "$should_create" == "true" ]]; then
            create_snapshot "$subvol" "$label"
        fi

        prune_snapshots "$subvol" "$label" "$count"
    done
}

main() {
    load_config
    acquire_lock
    trap release_lock EXIT

    info "Starting btrfs automated snapshot"

    for subvol in $SUBVOLUMES; do
        process_subvolume "$subvol"
    done

    info "Btrfs automated snapshot completed"
}

trap 'error "Interrupted"; exit 1' INT TERM
main "$@"