#!/bin/bash
# Config Backup/Restore Tool - etckeeper + timeshift integration
# Part of RustOS Recovery Toolkit

set -euo pipefail

VERSION="1.0.0"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log() { echo -e "${GREEN}[CONFIG-BACKUP]${NC} $*"; }
info() { echo -e "${BLUE}[INFO]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; }

usage() {
    cat <<EOF
Config Backup/Restore Tool v$VERSION
Manages /etc and system configuration backups using etckeeper and timeshift

Usage: config-backup [COMMAND] [OPTIONS]

Commands:
  backup [DEST]         Backup /etc and system configs
  restore SRC           Restore configs from backup
  list                  List available backups
  diff [BACKUP]         Show diff between current and backup
  etckeeper-init        Initialize etckeeper in /etc
  etckeeper-commit MSG  Commit /etc changes with message
  etckeeper-log         Show etckeeper commit log
  etckeeper-status      Show etckeeper status
  timeshift-create      Create timeshift snapshot
  timeshift-list        List timeshift snapshots
  timeshift-restore ID  Restore timeshift snapshot
  timeshift-delete ID   Delete timeshift snapshot

Options:
  -t, --target DIR      Target system root (default: /)
  -c, --compress        Compress backup (tar.gz)
  -e, --exclude PATTERN Exclude pattern (can be used multiple times)
  -h, --help            Show this help
  --version             Show version

Examples:
  config-backup backup                      # Backup to default location
  config-backup backup /mnt/backup/configs  # Backup to custom location
  config-backup backup -c                   # Compressed backup
  config-backup restore /mnt/backup/configs/config-20240101
  config-backup diff                        # Diff against latest backup
  config-backup etckeeper-init              # Initialize git repo in /etc
  config-backup etckeeper-commit "Fixed network config"
  config-backup timeshift-create            # Create system snapshot
  config-backup timeshift-list              # List snapshots
  config-backup timeshift-restore 2024-01-01_12-00-00

Notes:
  - Requires root privileges
  - etckeeper requires git/bzr/hg/darcs installed
  - timeshift requires timeshift package installed
  - Backups exclude: logs, caches, tmp files, runtime files
  - Timeshift creates full system snapshots (not just /etc)

EOF
}

check_root() {
    if [[ $EUID -ne 0 ]]; then
        error "This tool must be run as root"
        exit 1
    fi
}

TARGET="/"
COMPRESS=false
EXCLUDES=()

parse_global_opts() {
    while [[ $# -gt 0 ]]; do
        case $1 in
            -t|--target) TARGET="$2"; shift 2 ;;
            -c|--compress) COMPRESS=true; shift ;;
            -e|--exclude) EXCLUDES+=("$2"); shift 2 ;;
            *) break ;;
        esac
    done
}

ETC_DIR="$TARGET/etc"
BACKUP_DIR="/var/backups/config"

mkdir -p "$BACKUP_DIR"

# Default excludes
DEFAULT_EXCLUDES=(
    "*.log"
    "*.log.*"
    "*.cache"
    "*.tmp"
    "mtab"
    "resolv.conf"
    "adjtime"
    "ld.so.cache"
    "ssl/certs/*.pem"
    "ca-certificates/"
    "initramfs/"
    "kernel/"
    "modules/"
    "systemd/"
    "machine-id"
    "hostname"
    "hosts"
    "fstab"
    "crypttab"
    "shadow*"
    "gshadow*"
    "passwd*"
    "group*"
)

build_exclude_args() {
    local args=()
    for pattern in "${DEFAULT_EXCLUDES[@]}" "${EXCLUDES[@]}"; do
        args+=("--exclude=$pattern")
    done
    echo "${args[@]}"
}

cmd_backup() {
    local dest="${1:-$BACKUP_DIR/config-$(date +%Y%m%d-%H%M%S)}"
    local exclude_args=$(build_exclude_args)

    log "Creating config backup..."
    info "Source: $ETC_DIR"
    info "Destination: $dest"

    if [[ "$COMPRESS" == "true" ]]; then
        tar $exclude_args -czf "$dest.tar.gz" -C "$TARGET" etc
        log "Compressed backup created: $dest.tar.gz"
    else
        rsync -a $exclude_args "$ETC_DIR/" "$dest/"
        log "Backup created: $dest"
    fi

    # Also create etckeeper commit if initialized
    if [[ -d "$ETC_DIR/.git" ]]; then
        cd "$ETC_DIR"
        git add -A
        git commit -m "Automated backup $(date)" 2>/dev/null || true
        info "etckeeper commit created"
    fi
}

cmd_restore() {
    local src="${1:-}"
    [[ -z "$src" ]] && { error "Source required"; usage; exit 1; }

    log "Restoring configs from $src"

    if [[ -f "$src.tar.gz" ]] || [[ -f "$src.tgz" ]]; then
        local archive="$src.tar.gz"
        [[ -f "$src.tgz" ]] && archive="$src.tgz"
        tar -xzf "$archive" -C "$TARGET"
    elif [[ -d "$src" ]]; then
        rsync -a "$src/" "$ETC_DIR/"
    else
        error "Backup not found: $src"
        exit 1
    fi

    log "Configs restored from $src"

    # Create etckeeper commit
    if [[ -d "$ETC_DIR/.git" ]]; then
        cd "$ETC_DIR"
        git add -A
        git commit -m "Restored from backup $(basename "$src")" 2>/dev/null || true
    fi
}

cmd_list() {
    log "Available backups in $BACKUP_DIR:"
    ls -la "$BACKUP_DIR" 2>/dev/null || echo "No backups found"
}

cmd_diff() {
    local backup="${1:-$(ls -t $BACKUP_DIR/config-* 2>/dev/null | head -1)}"
    [[ -z "$backup" ]] && { error "No backup found"; exit 1; }

    log "Diffing current /etc against $backup"

    if [[ -f "$backup.tar.gz" ]]; then
        local tmpdir=$(mktemp -d)
        tar -xzf "$backup.tar.gz" -C "$tmpdir"
        diff -ur "$tmpdir/etc" "$ETC_DIR" | head -200
        rm -rf "$tmpdir"
    elif [[ -d "$backup" ]]; then
        diff -ur "$backup" "$ETC_DIR" | head -200
    else
        error "Backup not found: $backup"
        exit 1
    fi
}

cmd_etckeeper_init() {
    log "Initializing etckeeper in $ETC_DIR"
    cd "$ETC_DIR"
    etckeeper init
    etckeeper commit "Initial commit"
    log "etckeeper initialized"
}

cmd_etckeeper_commit() {
    local msg="${1:-"Automated commit $(date)"}"
    log "Committing /etc changes: $msg"
    cd "$ETC_DIR"
    etckeeper commit "$msg"
    log "Commit created"
}

cmd_etckeeper_log() {
    log "etckeeper commit log:"
    cd "$ETC_DIR"
    etckeeper vcs log --oneline -20
}

cmd_etckeeper_status() {
    log "etckeeper status:"
    cd "$ETC_DIR"
    etckeeper vcs status
}

cmd_timeshift_create() {
    log "Creating timeshift snapshot..."
    timeshift --create --comments "Recovery ISO snapshot $(date)" --tags D
    log "Timeshift snapshot created"
}

cmd_timeshift_list() {
    log "Timeshift snapshots:"
    timeshift --list
}

cmd_timeshift_restore() {
    local id="${1:-}"
    [[ -z "$id" ]] && { error "Snapshot ID required"; usage; exit 1; }

    warn "This will restore the ENTIRE SYSTEM to snapshot $id"
    warn "All changes since the snapshot will be LOST!"
    read -p "Type 'YES' to confirm: " confirm
    [[ "$confirm" != "YES" ]] && { log "Aborted"; exit 1; }

    log "Restoring timeshift snapshot: $id"
    timeshift --restore --snapshot "$id"
    log "Restore initiated (system will reboot)"
}

cmd_timeshift_delete() {
    local id="${1:-}"
    [[ -z "$id" ]] && { error "Snapshot ID required"; usage; exit 1; }

    log "Deleting timeshift snapshot: $id"
    timeshift --delete --snapshot "$id"
    log "Snapshot deleted"
}

# Main
main() {
    CMD="${1:-}"
    shift || true

    parse_global_opts "$@"

    case "$CMD" in
        backup) cmd_backup "$1" ;;
        restore) cmd_restore "$1" ;;
        list) cmd_list ;;
        diff) cmd_diff "$1" ;;
        etckeeper-init) cmd_etckeeper_init ;;
        etckeeper-commit) cmd_etckeeper_commit "$1" ;;
        etckeeper-log) cmd_etckeeper_log ;;
        etckeeper-status) cmd_etckeeper_status ;;
        timeshift-create) cmd_timeshift_create ;;
        timeshift-list) cmd_timeshift_list ;;
        timeshift-restore) cmd_timeshift_restore "$1" ;;
        timeshift-delete) cmd_timeshift_delete "$1" ;;
        *)
            usage
            exit 1
            ;;
    esac
}

main "$@"