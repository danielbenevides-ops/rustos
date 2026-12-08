#!/bin/bash
# Btrfs Rollback Script
# Rollback btrfs subvolume to a previous snapshot

set -euo pipefail

LOG_FILE="/var/log/btrfs-rollback.log"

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
Usage: $0 [OPTIONS] <subvolume> [snapshot]

Rollback a btrfs subvolume to a previous snapshot.

Options:
    -l, --list              List available snapshots for subvolume
    -s, --snapshot-dir DIR  Snapshot directory (default: /.snapshots)
    -f, --force             Force rollback
    -n, --dry-run           Show what would be done
    -v, --verbose           Verbose output
    -h, --help              Show help

Arguments:
    subvolume               Btrfs subvolume path (e.g., / or /home)
    snapshot                Snapshot name (e.g., auto-daily-20240115-120000)

Examples:
    $0 /
    $0 -l /
    $0 / auto-daily-20240115-120000
EOF
}

list_snapshots() {
    local subvol="$1"
    local snap_dir="${2:-/.snapshots}"
    local full_path="${subvol}${snap_dir}"

    echo -e "${BLUE}Available snapshots for $subvol:${NC}"
    echo

    if [[ ! -d "$full_path" ]]; then
        warn "Snapshot directory not found: $full_path"
        return 1
    fi

    find "$full_path" -maxdepth 1 -name "auto-*" -type d 2>/dev/null | \
        sort -r | while read -r snap; do
        local name=$(basename "$snap")
        local ctime=$(stat -c '%y' "$snap" 2>/dev/null | cut -d'.' -f1)
        echo -e "  ${GREEN}$name${NC}  (created: $ctime)"
    done
}

select_snapshot() {
    local subvol="$1"
    local snap_dir="${2:-/.snapshots}"
    local full_path="${subvol}${snap_dir}"

    local snapshots=()
    while IFS= read -r line; do
        snapshots+=("$line")
    done < <(find "$full_path" -maxdepth 1 -name "auto-*" -type d 2>/dev/null | sort -r | head -20)

    if [[ ${#snapshots[@]} -eq 0 ]]; then
        error "No snapshots found for $subvol"
        return 1
    fi

    echo -e "${BLUE}Select a snapshot to rollback to:${NC}"
    echo

    for i in "${!snapshots[@]}"; do
        local snap="${snapshots[$i]}"
        local name=$(basename "$snap")
        local ctime=$(stat -c '%y' "$snap" 2>/dev/null | cut -d'.' -f1)
        echo -e "  ${GREEN}$((i+1)))${NC} $name  (created: $ctime)"
    done

    echo
    read -p "Enter number (1-${#snapshots[@]}) or 'q' to quit: " choice

    if [[ "$choice" == "q" ]] || [[ "$choice" == "Q" ]]; then
        info "Cancelled by user"
        return 1
    fi

    if [[ "$choice" =~ ^[0-9]+$ ]] && [[ "$choice" -ge 1 ]] && [[ "$choice" -le ${#snapshots[@]} ]]; then
        basename "${snapshots[$((choice-1))]}"
        return 0
    else
        error "Invalid selection"
        return 1
    fi
}

confirm_rollback() {
    local subvol="$1"
    local snapshot="$2"
    local snap_dir="${3:-/.snapshots}"

    echo
    warn "WARNING: This will replace the current subvolume with the snapshot!"
    echo -e "Subvolume: ${BLUE}$subvol${NC}"
    echo -e "Snapshot: ${GREEN}$snapshot${NC}"
    echo

    read -p "Are you sure? Type 'YES' to confirm: " confirm

    if [[ "$confirm" != "YES" ]]; then
        info "Rollback cancelled"
        return 1
    fi

    return 0
}

do_rollback() {
    local subvol="$1"
    local snapshot="$2"
    local snap_dir="${3:-/.snapshots}"
    local dry_run="$4"

    local snap_path="${subvol}${snap_dir}/${snapshot}"

    if [[ ! -d "$snap_path" ]]; then
        error "Snapshot not found: $snap_path"
        return 1
    fi

    # Create a backup of current subvolume before rollback
    local backup_name="pre-rollback-$(date '+%Y%m%d-%H%M%S')"
    local backup_path="${subvol}${snap_dir}/${backup_name}"

    info "Creating backup of current state: $backup_path"

    if [[ "$dry_run" == "true" ]]; then
        success "[DRY RUN] Would create backup: $backup_path"
        success "[DRY RUN] Would rollback $subvol to $snapshot"
        return 0
    fi

    # Rename current subvolume to backup
    if btrfs subvolume snapshot -r "$subvol" "$backup_path"; then
        info "Backup created: $backup_path"
    else
        error "Failed to create backup"
        return 1
    fi

    # Delete current subvolume contents (keep the subvolume itself)
    # Actually, we need to replace the subvolume
    # For root subvolume, this is more complex - typically done from initramfs
    warn "NOTE: Full subvolume replacement requires boot from another subvolume or live media"
    warn "For now, creating read-only snapshot for manual rollback"

    # Create a rollback snapshot that can be used to boot
    local rollback_snap="${subvol}${snap_dir}/rollback-$(date '+%Y%m%d-%H%M%S')"
    btrfs subvolume snapshot "$snap_path" "$rollback_snap"
    success "Rollback snapshot created: $rollback_snap"
    info "To complete rollback, set this as default subvolume or boot with rootflags=subvol=..."

    return 0
}

main() {
    local list_only=false
    local force=false
    local dry_run=false
    local verbose=false
    local snap_dir="/.snapshots"
    local subvol=""
    local snapshot=""

    while [[ $# -gt 0 ]]; do
        case $1 in
            -l|--list) list_only=true; shift ;;
            -s|--snapshot-dir) snap_dir="$2"; shift 2 ;;
            -f|--force) force=true; shift ;;
            -n|--dry-run) dry_run=true; shift ;;
            -v|--verbose) verbose=true; shift ;;
            -h|--help) usage; exit 0 ;;
            -*) error "Unknown option: $1"; usage; exit 1 ;;
            *)
                if [[ -z "$subvol" ]]; then subvol="$1"
                elif [[ -z "$snapshot" ]]; then snapshot="$1"
                else error "Too many arguments"; usage; exit 1; fi
                shift ;;
        esac
    done

    if [[ -z "$subvol" ]]; then
        error "Subvolume is required"
        usage
        exit 1
    fi

    if ! btrfs subvolume show "$subvol" >/dev/null 2>&1; then
        error "Not a btrfs subvolume: $subvol"
        exit 1
    fi

    if [[ "$list_only" == "true" ]]; then
        list_snapshots "$subvol" "$snap_dir"
        exit $?
    fi

    if [[ -z "$snapshot" ]]; then
        snapshot=$(select_snapshot "$subvol" "$snap_dir") || exit 1
    fi

    if [[ "$dry_run" != "true" ]]; then
        confirm_rollback "$subvol" "$snapshot" "$snap_dir" || exit 1
    fi

    do_rollback "$subvol" "$snapshot" "$snap_dir" "$dry_run"
}

main "$@"