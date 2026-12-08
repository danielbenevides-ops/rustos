#!/bin/bash
# Btrfs RAID Management Script
# Creates and manages btrfs filesystems with various RAID profiles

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
    create <fs> <profile> <devices...>  Create new btrfs filesystem
    add <mountpoint> <profile> <devices...>  Add devices to filesystem
    remove <mountpoint> <device>        Remove device from filesystem
    replace <mountpoint> <old> <new>    Replace device
    balance <mountpoint> [profile]      Balance filesystem
    convert <mountpoint> <profile>      Convert RAID profile
    status <mountpoint>                 Show filesystem status
    usage <mountpoint>                  Show space usage
    list                                List btrfs filesystems

RAID Profiles:
    single          Single copy (no redundancy)
    dup             Two copies on single device
    raid0           Striping (performance)
    raid1           Mirroring (2 copies)
    raid1c3         3 copies
    raid1c4         4 copies
    raid5           Striping with parity (1 drive failure)
    raid6           Striping with double parity (2 drive failures)
    raid10          Striped mirrors

Options:
    -f, --force           Force operation
    -n, --dry-run         Show what would be done
    -l, --label LABEL     Filesystem label
    -m, --metadata PROFILE Metadata profile (default: same as data)
    -d, --data PROFILE    Data profile (default: same as metadata)
    -s, --subvol PATH     Create subvolume
    -c, --compression ALG Compression (zstd, lzo, zlib, no)
    -v, --verbose         Verbose output
    -h, --help            Show help

Examples:
    $0 create /dev/sda /dev/sdb raid1 -l mydata
    $0 create /dev/nvme0n1 single -c zstd
    $0 add /mnt/data raid1 /dev/sdc /dev/sdd
    $0 convert /mnt/data raid5
    $0 balance /mnt/data
    $0 status /mnt/data
EOF
}

validate_devices() {
    local devices=("$@")
    for dev in "${devices[@]}"; do
        if [[ ! -b "$dev" ]]; then
            error "Not a block device: $dev"
            return 1
        fi
        # Check if device has filesystem
        if blkid "$dev" >/dev/null 2>&1; then
            warn "Device has existing filesystem: $dev"
        fi
    done
    return 0
}

create_fs() {
    local devices=("$@")
    local profile="$PROFILE"
    local label="$LABEL"
    local metadata_profile="${METADATA_PROFILE:-$profile}"
    local data_profile="${DATA_PROFILE:-$profile}"
    local compression="${COMPRESSION:-zstd}"

    if [[ ${#devices[@]} -lt 1 ]]; then
        error "At least one device required"
        return 1
    fi

    validate_devices "${devices[@]}" || return 1

    # Check minimum devices for profile
    case "$profile" in
        raid1|raid1c3|raid1c4|raid10) min_devs=2 ;;
        raid5) min_devs=2 ;;
        raid6) min_devs=3 ;;
        raid0) min_devs=2 ;;
        *) min_devs=1 ;;
    esac

    if [[ ${#devices[@]} -lt $min_devs ]]; then
        error "Profile $profile requires at least $min_devs devices (got ${#devices[@]})"
        return 1
    fi

    local cmd="mkfs.btrfs"
    [[ "$FORCE" == "true" ]] && cmd+=" -f"
    [[ -n "$label" ]] && cmd+=" -L $label"
    cmd+=" -d $data_profile -m $metadata_profile"
    cmd+=" -c $compression"
    cmd+=" ${devices[*]}"

    info "Creating btrfs filesystem with profile: $profile"
    debug "Command: $cmd"

    if [[ "$DRY_RUN" == "true" ]]; then
        success "[DRY RUN] Would execute: $cmd"
        return 0
    fi

    eval "$cmd" && success "Filesystem created"
}

add_devices() {
    local mountpoint="$1"
    shift
    local profile="$1"
    shift
    local devices=("$@")

    if [[ ! -d "$mountpoint" ]]; then
        error "Mountpoint not found: $mountpoint"
        return 1
    fi

    validate_devices "${devices[@]}" || return 1

    local cmd="btrfs device add"
    [[ "$FORCE" == "true" ]] && cmd+=" -f"
    cmd+=" ${devices[*]} $mountpoint"

    info "Adding devices to $mountpoint"
    debug "Command: $cmd"

    if [[ "$DRY_RUN" == "true" ]]; then
        success "[DRY RUN] Would execute: $cmd"
        return 0
    fi

    eval "$cmd"

    # Rebalance to new profile
    info "Rebalancing to profile: $profile"
    btrfs balance start -dconvert="$profile" -mconvert="$profile" "$mountpoint"
    success "Devices added and balanced"
}

remove_device() {
    local mountpoint="$1"
    local device="$2"

    if [[ ! -d "$mountpoint" ]]; then
        error "Mountpoint not found: $mountpoint"
        return 1
    fi

    info "Removing device $device from $mountpoint"

    if [[ "$DRY_RUN" == "true" ]]; then
        success "[DRY RUN] Would execute: btrfs device remove $device $mountpoint"
        return 0
    fi

    btrfs device remove "$device" "$mountpoint" && success "Device removed"
}

replace_device() {
    local mountpoint="$1"
    local old_dev="$2"
    local new_dev="$3"

    validate_devices "$new_dev" || return 1

    if [[ ! -d "$mountpoint" ]]; then
        error "Mountpoint not found: $mountpoint"
        return 1
    fi

    info "Replacing $old_dev with $new_dev in $mountpoint"

    if [[ "$DRY_RUN" == "true" ]]; then
        success "[DRY RUN] Would execute: btrfs replace start $old_dev $new_dev $mountpoint"
        return 0
    fi

    btrfs replace start "$old_dev" "$new_dev" "$mountpoint" && success "Replace started"
}

balance_fs() {
    local mountpoint="$1"
    local profile="${2:-}"

    if [[ ! -d "$mountpoint" ]]; then
        error "Mountpoint not found: $mountpoint"
        return 1
    fi

    local cmd="btrfs balance start"
    [[ -n "$profile" ]] && cmd+=" -dconvert=$profile -mconvert=$profile"
    cmd+=" $mountpoint"

    info "Starting balance on $mountpoint"

    if [[ "$DRY_RUN" == "true" ]]; then
        success "[DRY RUN] Would execute: $cmd"
        return 0
    fi

    eval "$cmd" && success "Balance completed"
}

convert_profile() {
    local mountpoint="$1"
    local profile="$2"

    balance_fs "$mountpoint" "$profile"
}

show_status() {
    local mountpoint="$1"

    if [[ ! -d "$mountpoint" ]]; then
        error "Mountpoint not found: $mountpoint"
        return 1
    fi

    echo -e "${BLUE}=== Filesystem Info ===${NC}"
    btrfs filesystem show "$mountpoint"

    echo
    echo -e "${BLUE}=== Space Usage ===${NC}"
    btrfs filesystem usage "$mountpoint"

    echo
    echo -e "${BLUE}=== Device Stats ===${NC}"
    btrfs device stats "$mountpoint"
}

show_usage() {
    local mountpoint="$1"

    if [[ ! -d "$mountpoint" ]]; then
        error "Mountpoint not found: $mountpoint"
        return 1
    fi

    btrfs filesystem usage -h "$mountpoint"
}

list_fs() {
    findmnt -t btrfs -o TARGET,SOURCE,FSTYPE,OPTIONS 2>/dev/null || true
}

main() {
    local force=false
    local dry_run=false
    local label=""
    local profile=""
    local metadata_profile=""
    local data_profile=""
    local compression=""
    local verbose=false

    while [[ $# -gt 0 ]]; do
        case $1 in
            -f|--force) force=true; shift ;;
            -n|--dry-run) dry_run=true; shift ;;
            -l|--label) label="$2"; shift 2 ;;
            -m|--metadata) metadata_profile="$2"; shift 2 ;;
            -d|--data) data_profile="$2"; shift 2 ;;
            -c|--compression) compression="$2"; shift 2 ;;
            -v|--verbose) verbose=true; shift ;;
            -h|--help) usage; exit 0 ;;
            create|add|remove|replace|balance|convert|status|usage|list)
                COMMAND="$1"; shift; break ;;
            *) error "Unknown option: $1"; usage; exit 1 ;;
        esac
    done

    FORCE="$force"
    DRY_RUN="$dry_run"
    LABEL="$label"
    PROFILE="$profile"
    METADATA_PROFILE="$metadata_profile"
    DATA_PROFILE="$data_profile"
    COMPRESSION="$compression"

    if [[ "$verbose" == "true" ]]; then
        debug() { log "DEBUG" "$1"; }
    else
        debug() { :; }
    fi

    case "$COMMAND" in
        create)
            [[ $# -ge 2 ]] || { error "Usage: $0 create <profile> <devices...>"; exit 1; }
            PROFILE="$1"; shift
            create_fs "$@"
            ;;
        add)
            [[ $# -ge 3 ]] || { error "Usage: $0 add <mountpoint> <profile> <devices...>"; exit 1; }
            add_devices "$1" "$2" "${@:3}"
            ;;
        remove)
            [[ $# -eq 2 ]] || { error "Usage: $0 remove <mountpoint> <device>"; exit 1; }
            remove_device "$1" "$2"
            ;;
        replace)
            [[ $# -eq 3 ]] || { error "Usage: $0 replace <mountpoint> <old> <new>"; exit 1; }
            replace_device "$1" "$2" "$3"
            ;;
        balance)
            [[ $# -ge 1 ]] || { error "Usage: $0 balance <mountpoint> [profile]"; exit 1; }
            balance_fs "$1" "${2:-}"
            ;;
        convert)
            [[ $# -eq 2 ]] || { error "Usage: $0 convert <mountpoint> <profile>"; exit 1; }
            convert_profile "$1" "$2"
            ;;
        status)
            [[ $# -eq 1 ]] || { error "Usage: $0 status <mountpoint>"; exit 1; }
            show_status "$1"
            ;;
        usage)
            [[ $# -eq 1 ]] || { error "Usage: $0 usage <mountpoint>"; exit 1; }
            show_usage "$1"
            ;;
        list)
            list_fs
            ;;
        *)
            error "Unknown command: $COMMAND"
            usage
            exit 1
            ;;
    esac
}

main "$@"