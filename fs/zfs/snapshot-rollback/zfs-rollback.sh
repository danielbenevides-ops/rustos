#!/bin/bash
# ZFS Rollback Script
# Safely rollback datasets to a previous snapshot

set -euo pipefail

# Configuration
CONFIG_FILE="/etc/zfs/rollback.conf"
LOG_FILE="/var/log/zfs-rollback.log"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Logging
log() {
    local level="$1"
    shift
    local msg="$*"
    local timestamp=$(date '+%Y-%m-%d %H:%M:%S')
    echo -e "[$timestamp] [$level] $msg" | tee -a "$LOG_FILE"
}

info() { log "INFO" "$@"; }
warn() { log "WARN" "${YELLOW}$*${NC}"; }
error() { log "ERROR" "${RED}$*${NC}"; }
success() { log "SUCCESS" "${GREEN}$*${NC}"; }

# Usage
usage() {
    cat <<EOF
Usage: $0 [OPTIONS] <dataset> [snapshot]

Rollback a ZFS dataset to a previous snapshot.

Options:
    -l, --list              List available snapshots for dataset
    -f, --force             Force rollback (destroy newer snapshots)
    -r, --recursive         Rollback recursively (all children)
    -n, --dry-run           Show what would be done without executing
    -v, --verbose           Verbose output
    -h, --help              Show this help

Arguments:
    dataset                 ZFS dataset name (e.g., rpool/ROOT/default)
    snapshot                Snapshot name (e.g., auto-daily-20240115-120000)
                            If not specified, shows interactive menu

Examples:
    $0 rpool/ROOT/default
    $0 -l rpool/ROOT/default
    $0 -f rpool/ROOT/default auto-daily-20240115-120000
    $0 -r -f rpool/ROOT/default auto-daily-20240115-120000

EOF
}

# List snapshots for a dataset
list_snapshots() {
    local dataset="$1"
    echo -e "${BLUE}Available snapshots for $dataset:${NC}"
    echo

    zfs list -H -t snapshot -o name,creation,used,refer -S creation -r "$dataset" 2>/dev/null | \
    while IFS=$'\t' read -r name creation used refer; do
        local short_name="${name#*@}"
        echo -e "  ${GREEN}$short_name${NC}  (created: $creation, used: $used, refer: $refer)"
    done

    if [[ ${PIPESTATUS[0]} -ne 0 ]]; then
        error "Dataset not found: $dataset"
        return 1
    fi
}

# Interactive snapshot selection
select_snapshot() {
    local dataset="$1"
    local snapshots=()

    # Get snapshot names
    while IFS= read -r line; do
        snapshots+=("$line")
    done < <(zfs list -H -t snapshot -o name -S creation -r "$dataset" 2>/dev/null | head -20)

    if [[ ${#snapshots[@]} -eq 0 ]]; then
        error "No snapshots found for $dataset"
        return 1
    fi

    echo -e "${BLUE}Select a snapshot to rollback to:${NC}"
    echo

    for i in "${!snapshots[@]}"; do
        local snap="${snapshots[$i]}"
        local short_name="${snap#*@}"
        local creation=$(zfs get -H -o value creation "$snap" 2>/dev/null)
        echo -e "  ${GREEN}$((i+1)))${NC} $short_name  (created: $creation)"
    done

    echo
    read -p "Enter number (1-${#snapshots[@]}) or 'q' to quit: " choice

    if [[ "$choice" == "q" ]] || [[ "$choice" == "Q" ]]; then
        info "Cancelled by user"
        return 1
    fi

    if [[ "$choice" =~ ^[0-9]+$ ]] && [[ "$choice" -ge 1 ]] && [[ "$choice" -le ${#snapshots[@]} ]]; then
        echo "${snapshots[$((choice-1))]}"
        return 0
    else
        error "Invalid selection"
        return 1
    fi
}

# Confirm rollback
confirm_rollback() {
    local dataset="$1"
    local snapshot="$2"
    local force="$3"
    local recursive="$4"

    echo
    warn "WARNING: This will destroy all data written after the snapshot!"
    echo -e "Dataset: ${BLUE}$dataset${NC}"
    echo -e "Snapshot: ${GREEN}$snapshot${NC}"
    echo -e "Force: ${force}"
    echo -e "Recursive: ${recursive}"
    echo

    if [[ "$force" == "true" ]]; then
        warn "Force mode: newer snapshots will be DESTROYED!"
    fi

    if [[ "$recursive" == "true" ]]; then
        warn "Recursive mode: ALL CHILD DATASETS will be rolled back!"
    fi

    read -p "Are you sure? Type 'YES' to confirm: " confirm

    if [[ "$confirm" != "YES" ]]; then
        info "Rollback cancelled"
        return 1
    fi

    return 0
}

# Perform rollback
do_rollback() {
    local dataset="$1"
    local snapshot="$2"
    local force="$3"
    local recursive="$4"
    local dry_run="$5"

    local snap_name="${snapshot#*@}"
    local full_snapshot="${dataset}@${snap_name}"

    # Verify snapshot exists
    if ! zfs list -H -t snapshot -o name "$full_snapshot" >/dev/null 2>&1; then
        error "Snapshot not found: $full_snapshot"
        return 1
    fi

    # Build zfs rollback command
    local cmd="zfs rollback"
    [[ "$force" == "true" ]] && cmd+=" -f"
    [[ "$recursive" == "true" ]] && cmd+=" -r"
    cmd+=" $full_snapshot"

    info "Executing: $cmd"

    if [[ "$dry_run" == "true" ]]; then
        success "[DRY RUN] Would execute: $cmd"
        return 0
    fi

    if eval "$cmd"; then
        success "Rollback completed successfully"
        return 0
    else
        error "Rollback failed"
        return 1
    fi
}

# Main function
main() {
    local list_only=false
    local force=false
    local recursive=false
    local dry_run=false
    local verbose=false
    local dataset=""
    local snapshot=""

    # Parse arguments
    while [[ $# -gt 0 ]]; do
        case $1 in
            -l|--list)
                list_only=true
                shift
                ;;
            -f|--force)
                force=true
                shift
                ;;
            -r|--recursive)
                recursive=true
                shift
                ;;
            -n|--dry-run)
                dry_run=true
                shift
                ;;
            -v|--verbose)
                verbose=true
                shift
                ;;
            -h|--help)
                usage
                exit 0
                ;;
            -*)
                error "Unknown option: $1"
                usage
                exit 1
                ;;
            *)
                if [[ -z "$dataset" ]]; then
                    dataset="$1"
                elif [[ -z "$snapshot" ]]; then
                    snapshot="$1"
                else
                    error "Too many arguments"
                    usage
                    exit 1
                fi
                shift
                ;;
        esac
    done

    # Validate dataset
    if [[ -z "$dataset" ]]; then
        error "Dataset is required"
        usage
        exit 1
    fi

    # Check if dataset exists
    if ! zfs list -H "$dataset" >/dev/null 2>&1; then
        error "Dataset not found: $dataset"
        exit 1
    fi

    # List snapshots if requested
    if [[ "$list_only" == "true" ]]; then
        list_snapshots "$dataset"
        exit $?
    fi

    # Select snapshot if not provided
    if [[ -z "$snapshot" ]]; then
        snapshot=$(select_snapshot "$dataset") || exit 1
    fi

    # Confirm rollback
    if [[ "$dry_run" != "true" ]]; then
        confirm_rollback "$dataset" "$snapshot" "$force" "$recursive" || exit 1
    fi

    # Perform rollback
    do_rollback "$dataset" "$snapshot" "$force" "$recursive" "$dry_run"
}

# Run main
main "$@"