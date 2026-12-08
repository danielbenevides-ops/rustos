#!/bin/bash
# ZFS RAID-Z Setup and Management Script
# Creates and manages ZFS pools with various RAID configurations

set -euo pipefail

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
success() { log "SUCCESS" "${GREEN}$1${NC}"; }

usage() {
    cat <<EOF
Usage: $0 [OPTIONS] <command> [args]

Commands:
    create <pool> <raid-type> <devices...>  Create new ZFS pool
    add <pool> <raid-type> <devices...>     Add vdev to existing pool
    replace <pool> <old-device> <new-device> Replace device in pool
    expand <pool> <device>                  Expand pool (replace all devices in vdev)
    status <pool>                           Show pool status
    scrub <pool>                            Start scrub
    scrub-stop <pool>                       Stop scrub
    list                                    List all pools
    destroy <pool>                          Destroy pool (DANGEROUS)

RAID Types:
    single          Single device (no redundancy)
    mirror          Mirror (RAID-1)
    raidz / raidz1  RAID-Z1 (single parity)
    raidz2          RAID-Z2 (double parity)
    raidz3          RAID-Z3 (triple parity)
    spare           Hot spare device
    log             SLOG (ZIL) device
    cache           L2ARC cache device
    special         Special allocation class

Options:
    -f, --force           Force operation
    -n, --dry-run         Show what would be done
    -o, --option KEY=VAL  Set ZFS property (can be repeated)
    -m, --mountpoint PATH Set mountpoint
    -a, --ashift N        Set ashift (default: 12 for 4K)
    -c, --compression ALG Set compression (default: zstd)
    -e, --encryption      Enable encryption
    -k, --key-file FILE   Encryption key file
    -v, --verbose         Verbose output
    -h, --help            Show help

Examples:
    $0 create rpool raidz1 /dev/sda /dev/sdb /dev/sdc
    $0 create rpool mirror /dev/sda /dev/sdb -o atime=off
    $0 add rpool raidz2 /dev/sdd /dev/sde /dev/sdf /dev/sdg
    $0 create rpool raidz1 /dev/nvme0n1 /dev/nvme1n1 /dev/nvme2n1 -a 13 -c lz4
    $0 status rpool
    $0 scrub rpool
EOF
}

# Validate devices
validate_devices() {
    local devices=("$@")
    for dev in "${devices[@]}"; do
        if [[ ! -b "$dev" ]]; then
            error "Not a block device: $dev"
            return 1
        fi
        # Check if device is already in use
        if zpool status 2>/dev/null | grep -q "$(basename "$dev")"; then
            warn "Device may be in use: $dev"
        fi
    done
    return 0
}

# Create pool
create_pool() {
    local pool="$1"
    local raid_type="$2"
    shift 2
    local devices=("$@")

    if [[ ${#devices[@]} -lt 1 ]]; then
        error "At least one device required"
        return 1
    fi

    validate_devices "${devices[@]}" || return 1

    # Check if pool exists
    if zpool list -H "$pool" >/dev/null 2>&1; then
        error "Pool already exists: $pool"
        return 1
    fi

    # Build zpool create command
    local cmd="zpool create"
    [[ "$FORCE" == "true" ]] && cmd+=" -f"
    [[ -n "$MOUNTPOINT" ]] && cmd+=" -m $MOUNTPOINT"
    [[ -n "$ASHIFT" ]] && cmd+=" -o ashift=$ASHIFT"
    cmd+=" -o compression=$COMPRESSION"

    for opt in "${ZFS_OPTIONS[@]}"; do
        cmd+=" -o $opt"
    done

    cmd+=" $pool"

    # Add RAID type and devices
    case "$raid_type" in
        single)
            for dev in "${devices[@]}"; do
                cmd+=" $dev"
            done
            ;;
        mirror|raidz|raidz1|raidz2|raidz3)
            cmd+=" $raid_type ${devices[*]}"
            ;;
        spare)
            cmd+=" spare ${devices[*]}"
            ;;
        log)
            cmd+=" log ${devices[*]}"
            ;;
        cache)
            cmd+=" cache ${devices[*]}"
            ;;
        special)
            cmd+=" special ${devices[*]}"
            ;;
        *)
            error "Unknown RAID type: $raid_type"
            return 1
            ;;
    esac

    info "Creating pool: $pool with $raid_type"
    debug "Command: $cmd"

    if [[ "$DRY_RUN" == "true" ]]; then
        success "[DRY RUN] Would execute: $cmd"
        return 0
    fi

    if eval "$cmd"; then
        success "Pool created: $pool"
        # Enable features
        zpool set feature@async_destroy=enabled "$pool"
        zpool set feature@empty_bpobj=enabled "$pool"
        zpool set feature@lz4_compress=enabled "$pool"
        zpool set feature@zstd_compress=enabled "$pool"
        return 0
    else
        error "Failed to create pool: $pool"
        return 1
    fi
}

# Add vdev to pool
add_vdev() {
    local pool="$1"
    local raid_type="$2"
    shift 2
    local devices=("$@")

    if [[ ${#devices[@]} -lt 1 ]]; then
        error "At least one device required"
        return 1
    fi

    validate_devices "${devices[@]}" || return 1

    if ! zpool list -H "$pool" >/dev/null 2>&1; then
        error "Pool not found: $pool"
        return 1
    fi

    local cmd="zpool add"
    [[ "$FORCE" == "true" ]] && cmd+=" -f"
    cmd+=" $pool"

    case "$raid_type" in
        mirror|raidz|raidz1|raidz2|raidz3)
            cmd+=" $raid_type ${devices[*]}"
            ;;
        spare)
            cmd+=" spare ${devices[*]}"
            ;;
        log)
            cmd+=" log ${devices[*]}"
            ;;
        cache)
            cmd+=" cache ${devices[*]}"
            ;;
        special)
            cmd+=" special ${devices[*]}"
            ;;
        *)
            error "Invalid RAID type for add: $raid_type"
            return 1
            ;;
    esac

    info "Adding $raid_type vdev to pool: $pool"
    debug "Command: $cmd"

    if [[ "$DRY_RUN" == "true" ]]; then
        success "[DRY RUN] Would execute: $cmd"
        return 0
    fi

    eval "$cmd" && success "VDEV added to $pool"
}

# Replace device
replace_device() {
    local pool="$1"
    local old_dev="$2"
    local new_dev="$3"

    validate_devices "$new_dev" || return 1

    if ! zpool list -H "$pool" >/dev/null 2>&1; then
        error "Pool not found: $pool"
        return 1
    fi

    info "Replacing $old_dev with $new_dev in pool $pool"

    if [[ "$DRY_RUN" == "true" ]]; then
        success "[DRY RUN] Would execute: zpool replace $pool $old_dev $new_dev"
        return 0
    fi

    zpool replace "$pool" "$old_dev" "$new_dev" && success "Device replaced"
}

# Show pool status
show_status() {
    local pool="$1"

    if [[ -z "$pool" ]]; then
        zpool list
        echo
        zpool status
    else
        if ! zpool list -H "$pool" >/dev/null 2>&1; then
            error "Pool not found: $pool"
            return 1
        fi
        zpool status -v "$pool"
    fi
}

# Scrub pool
scrub_pool() {
    local pool="$1"
    local action="$2"  # start or stop

    if ! zpool list -H "$pool" >/dev/null 2>&1; then
        error "Pool not found: $pool"
        return 1
    fi

    if [[ "$action" == "stop" ]]; then
        info "Stopping scrub on: $pool"
        zpool scrub -s "$pool"
    else
        info "Starting scrub on: $pool"
        zpool scrub "$pool"
    fi
    success "Scrub $action completed for $pool"
}

# Destroy pool
destroy_pool() {
    local pool="$1"

    if ! zpool list -H "$pool" >/dev/null 2>&1; then
        error "Pool not found: $pool"
        return 1
    fi

    warn "DANGER: This will DESTROY pool $pool and ALL DATA!"
    read -p "Type 'DESTROY' to confirm: " confirm

    if [[ "$confirm" != "DESTROY" ]]; then
        info "Cancelled"
        return 1
    fi

    info "Destroying pool: $pool"
    zpool destroy "$pool" && success "Pool destroyed: $pool"
}

# Main
main() {
    local force=false
    local dry_run=false
    local mountpoint=""
    local ashift=12
    local compression="zstd"
    local encryption=false
    local key_file=""
    local verbose=false
    local zfs_options=()

    while [[ $# -gt 0 ]]; do
        case $1 in
            -f|--force) force=true; shift ;;
            -n|--dry-run) dry_run=true; shift ;;
            -m|--mountpoint) mountpoint="$2"; shift 2 ;;
            -a|--ashift) ashift="$2"; shift 2 ;;
            -c|--compression) compression="$2"; shift 2 ;;
            -e|--encryption) encryption=true; shift ;;
            -k|--key-file) key_file="$2"; shift 2 ;;
            -o|--option) zfs_options+=("$2"); shift 2 ;;
            -v|--verbose) verbose=true; shift ;;
            -h|--help) usage; exit 0 ;;
            create|add|replace|expand|status|scrub|scrub-stop|list|destroy)
                COMMAND="$1"; shift; break ;;
            *) error "Unknown option: $1"; usage; exit 1 ;;
        esac
    done

    FORCE="$force"
    DRY_RUN="$dry_run"
    MOUNTPOINT="$mountpoint"
    ASHIFT="$ashift"
    COMPRESSION="$compression"
    ZFS_OPTIONS=("${zfs_options[@]}")

    if [[ "$verbose" == "true" ]]; then
        debug() { log "DEBUG" "$1"; }
    else
        debug() { :; }
    fi

    case "$COMMAND" in
        create)
            [[ $# -ge 3 ]] || { error "Usage: $0 create <pool> <raid-type> <devices...>"; exit 1; }
            create_pool "$1" "$2" "${@:3}"
            ;;
        add)
            [[ $# -ge 3 ]] || { error "Usage: $0 add <pool> <raid-type> <devices...>"; exit 1; }
            add_vdev "$1" "$2" "${@:3}"
            ;;
        replace)
            [[ $# -eq 3 ]] || { error "Usage: $0 replace <pool> <old-device> <new-device>"; exit 1; }
            replace_device "$1" "$2" "$3"
            ;;
        status)
            show_status "${1:-}"
            ;;
        scrub)
            [[ $# -eq 1 ]] || { error "Usage: $0 scrub <pool>"; exit 1; }
            scrub_pool "$1" "start"
            ;;
        scrub-stop)
            [[ $# -eq 1 ]] || { error "Usage: $0 scrub-stop <pool>"; exit 1; }
            scrub_pool "$1" "stop"
            ;;
        list)
            zpool list
            ;;
        destroy)
            [[ $# -eq 1 ]] || { error "Usage: $0 destroy <pool>"; exit 1; }
            destroy_pool "$1"
            ;;
        *)
            error "Unknown command: $COMMAND"
            usage
            exit 1
            ;;
    esac
}

main "$@"