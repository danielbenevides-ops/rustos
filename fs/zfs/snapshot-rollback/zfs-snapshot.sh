#!/bin/bash
# ZFS Automated Snapshot Script
# Creates periodic snapshots and manages retention policies

set -euo pipefail

# Configuration
CONFIG_FILE="/etc/zfs/snapshot.conf"
LOG_FILE="/var/log/zfs-snapshot.log"
LOCK_FILE="/var/lock/zfs-snapshot.lock"

# Default retention policies (can be overridden in config)
DEFAULT_RETENTION=(
    "frequent:15min:4"      # Every 15 minutes, keep 4 (1 hour)
    "hourly:1h:24"          # Hourly, keep 24 (1 day)
    "daily:1d:31"           # Daily, keep 31 (1 month)
    "weekly:1w:8"           # Weekly, keep 8 (2 months)
    "monthly:1M:12"         # Monthly, keep 12 (1 year)
    "yearly:1y:10"          # Yearly, keep 10 (10 years)
)

# Load configuration
load_config() {
    if [[ -f "$CONFIG_FILE" ]]; then
        source "$CONFIG_FILE"
    fi

    # Set defaults if not in config
    POOLS="${POOLS:-}"
    EXCLUDE_DATASETS="${EXCLUDE_DATASETS:-}"
    RETENTION_POLICIES="${RETENTION_POLICIES:-${DEFAULT_RETENTION[*]}}"
    SNAPSHOT_PREFIX="${SNAPSHOT_PREFIX:-auto}"
    DRY_RUN="${DRY_RUN:-false}"
    VERBOSE="${VERBOSE:-false}"
}

# Logging
log() {
    local level="$1"
    shift
    local msg="$*"
    local timestamp=$(date '+%Y-%m-%d %H:%M:%S')
    echo "[$timestamp] [$level] $msg" | tee -a "$LOG_FILE"
}

info() { log "INFO" "$@"; }
warn() { log "WARN" "$@"; }
error() { log "ERROR" "$@"; }
debug() { [[ "$VERBOSE" == "true" ]] && log "DEBUG" "$@"; }

# Locking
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

# Get list of pools to snapshot
get_pools() {
    if [[ -n "$POOLS" ]]; then
        echo "$POOLS"
    else
        zpool list -H -o name
    fi
}

# Check if dataset should be excluded
is_excluded() {
    local dataset="$1"
    for excluded in $EXCLUDE_DATASETS; do
        if [[ "$dataset" == "$excluded"* ]]; then
            return 0
        fi
    done
    return 1
}

# Create snapshot
create_snapshot() {
    local dataset="$1"
    local label="$2"
    local timestamp=$(date '+%Y%m%d-%H%M%S')
    local snapshot="${dataset}@${SNAPSHOT_PREFIX}-${label}-${timestamp}"

    debug "Creating snapshot: $snapshot"

    if [[ "$DRY_RUN" == "true" ]]; then
        info "[DRY RUN] Would create: $snapshot"
        return 0
    fi

    if zfs snapshot "$snapshot"; then
        info "Created snapshot: $snapshot"
        return 0
    else
        error "Failed to create snapshot: $snapshot"
        return 1
    fi
}

# Parse retention policy
parse_retention() {
    local policy="$1"
    local label="${policy%%:*}"
    local rest="${policy#*:}"
    local interval="${rest%%:*}"
    local count="${rest#*:}"
    echo "$label $interval $count"
}

# Convert interval to seconds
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

# Get existing snapshots for a dataset matching prefix and label
get_existing_snapshots() {
    local dataset="$1"
    local label="$2"
    zfs list -H -t snapshot -o name -S creation \
        | grep "^${dataset}@${SNAPSHOT_PREFIX}-${label}-" \
        | sort -r
}

# Prune old snapshots
prune_snapshots() {
    local dataset="$1"
    local label="$2"
    local keep_count="$3"

    local snapshots=($(get_existing_snapshots "$dataset" "$label"))
    local count=${#snapshots[@]}

    if [[ $count -le $keep_count ]]; then
        debug "No pruning needed for $dataset ($label): $count <= $keep_count"
        return 0
    fi

    local to_delete=("${snapshots[@]:$keep_count}")

    for snap in "${to_delete[@]}"; do
        debug "Pruning snapshot: $snap"
        if [[ "$DRY_RUN" == "true" ]]; then
            info "[DRY RUN] Would delete: $snap"
        else
            if zfs destroy "$snap"; then
                info "Deleted snapshot: $snap"
            else
                error "Failed to delete snapshot: $snap"
            fi
        fi
    done
}

# Process a single dataset
process_dataset() {
    local dataset="$1"

    if is_excluded "$dataset"; then
        debug "Skipping excluded dataset: $dataset"
        return 0
    fi

    debug "Processing dataset: $dataset"

    # Create snapshots for each retention policy
    for policy in $RETENTION_POLICIES; do
        local label interval count
        read -r label interval count <<< "$(parse_retention "$policy")"

        # Check if it's time to create this type of snapshot
        local last_snap=$(get_existing_snapshots "$dataset" "$label" | head -1)
        local should_create=false

        if [[ -z "$last_snap" ]]; then
            should_create=true
        else
            local last_time=$(zfs get -H -o value creation "$last_snap" 2>/dev/null | head -1)
            if [[ -n "$last_time" ]]; then
                local last_epoch=$(date -d "$last_time" +%s 2>/dev/null || echo 0)
                local now_epoch=$(date +%s)
                local interval_sec=$(interval_to_seconds "$interval")
                if [[ $((now_epoch - last_epoch)) -ge $interval_sec ]]; then
                    should_create=true
                fi
            else
                should_create=true
            fi
        fi

        if [[ "$should_create" == "true" ]]; then
            create_snapshot "$dataset" "$label"
        fi

        # Prune old snapshots
        prune_snapshots "$dataset" "$label" "$count"
    done
}

# Main function
main() {
    load_config
    acquire_lock
    trap release_lock EXIT

    info "Starting ZFS automated snapshot"

    local pools=($(get_pools))
    if [[ ${#pools[@]} -eq 0 ]]; then
        warn "No ZFS pools found"
        exit 0
    fi

    for pool in "${pools[@]}"; do
        # Get all datasets in pool
        local datasets=($(zfs list -H -o name -r "$pool" 2>/dev/null | sort))
        for dataset in "${datasets[@]}"; do
            process_dataset "$dataset"
        done
    done

    info "ZFS automated snapshot completed"
}

# Handle signals
trap 'error "Interrupted"; exit 1' INT TERM

# Run main
main "$@"