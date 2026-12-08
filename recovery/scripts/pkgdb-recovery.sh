#!/bin/bash
# Package Database Recovery Tool - xbps-pkgdb recovery
# Part of RustOS Recovery Toolkit

set -euo pipefail

VERSION="1.0.0"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log() { echo -e "${GREEN}[PKGDB-RECOVERY]${NC} $*"; }
info() { echo -e "${BLUE}[INFO]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; }

usage() {
    cat <<EOF
Package Database Recovery Tool v$VERSION
Recovers and repairs xbps package database

Usage: pkgdb-recovery [COMMAND] [OPTIONS]

Commands:
  check                 Check package database integrity
  repair                Repair package database (fix inconsistencies)
  rebuild               Rebuild package database from installed packages
  verify                Verify all installed packages
  backup [DIR]          Backup package database to directory
  restore DIR           Restore package database from backup
  list-broken           List packages with missing/corrupted files
  fix-permissions       Fix package file permissions
  list-orphans          List orphaned packages (no dependencies)
  list-manual           List manually installed packages
  clean-cache           Clean package cache

Options:
  -r, --root DIR        Target root directory (default: /)
  -f, --force           Force operations (skip confirmations)
  -v, --verbose         Verbose output
  -h, --help            Show this help
  --version             Show version

Examples:
  pkgdb-recovery check                    # Check database integrity
  pkgdb-recovery repair                   # Repair database
  pkgdb-recovery rebuild                  # Full rebuild
  pkgdb-recovery verify                   # Verify all packages
  pkgdb-recovery backup /mnt/backup       # Backup to directory
  pkgdb-recovery restore /mnt/backup/xbps # Restore from backup
  pkgdb-recovery -r /mnt/target check     # Check target system

Notes:
  - Requires root privileges for most operations
  - Works on live system or chroot target (-r option)
  - Backup creates timestamped copy of /var/db/xbps
  - Rebuild scans all installed packages and reconstructs database
  - Verify checks file checksums against database

EOF
}

check_root() {
    if [[ $EUID -ne 0 ]]; then
        error "This tool must be run as root"
        exit 1
    fi
}

# Parse global options
ROOT="/"
FORCE=false
VERBOSE=false

parse_global_opts() {
    while [[ $# -gt 0 ]]; do
        case $1 in
            -r|--root) ROOT="$2"; shift 2 ;;
            -f|--force) FORCE=true; shift ;;
            -v|--verbose) VERBOSE=true; shift ;;
            *) break ;;
        esac
    done
}

XBPS_PKGDB="xbps-pkgdb"
XBPS_VERIFY="xbps-verify"
XBPS_INSTALL="xbps-install"
XBPS_REMOVE="xbps-remove"
XBPS_QUERY="xbps-query"

[[ "$ROOT" != "/" ]] && {
    XBPS_PKGDB="$XBPS_PKGDB -r $ROOT"
    XBPS_VERIFY="$XBPS_VERIFY -r $ROOT"
    XBPS_INSTALL="$XBPS_INSTALL -r $ROOT"
    XBPS_REMOVE="$XBPS_REMOVE -r $ROOT"
    XBPS_QUERY="$XBPS_QUERY -r $ROOT"
}

[[ "$FORCE" == "true" ]] && {
    XBPS_PKGDB="$XBPS_PKGDB -f"
    XBPS_VERIFY="$XBPS_VERIFY -f"
}

[[ "$VERBOSE" == "true" ]] && {
    XBPS_PKGDB="$XBPS_PKGDB -v"
    XBPS_VERIFY="$XBPS_VERIFY -v"
}

cmd_check() {
    log "Checking package database integrity..."
    eval $XBPS_PKGDB -a
}

cmd_repair() {
    log "Repairing package database..."
    eval $XBPS_PKGDB -f
}

cmd_rebuild() {
    log "Rebuilding package database from installed packages..."
    warn "This will scan all installed packages and reconstruct the database"
    if [[ "$FORCE" != "true" ]]; then
        read -p "Continue? (y/N): " -n 1 -r
        echo
        [[ ! $REPLY =~ ^[Yy]$ ]] && { log "Aborted"; exit 1; }
    fi
    eval $XBPS_PKGDB -F
}

cmd_verify() {
    log "Verifying installed packages..."
    eval $XBPS_VERIFY
}

cmd_backup() {
    local dest="${1:-/var/backups/xbps}"
    local timestamp=$(date +%Y%m%d-%H%M%S)
    local backup_dir="$dest/xbps-$timestamp"

    log "Backing up package database to $backup_dir"

    mkdir -p "$backup_dir"
    cp -a "$ROOT/var/db/xbps" "$backup_dir/"

    # Also backup configuration
    cp -a "$ROOT/etc/xbps.d" "$backup_dir/" 2>/dev/null || true
    cp -a "$ROOT/var/db/xbps/keys" "$backup_dir/" 2>/dev/null || true

    # Create manifest
    eval $XBPS_QUERY -l > "$backup_dir/installed-packages.txt" 2>/dev/null || true
    eval $XBPS_QUERY -m > "$backup_dir/manual-packages.txt" 2>/dev/null || true

    log "Backup completed: $backup_dir"
    info "Contents:"
    ls -la "$backup_dir"
}

cmd_restore() {
    local src="${1:-}"
    [[ -z "$src" ]] && { error "Source directory required"; usage; exit 1; }

    if [[ ! -d "$src" ]]; then
        error "Backup directory not found: $src"
        exit 1
    fi

    if [[ ! -d "$src/xbps" ]]; then
        error "Invalid backup: $src/xbps not found"
        exit 1
    fi

    warn "This will REPLACE the current package database!"
    if [[ "$FORCE" != "true" ]]; then
        read -p "Type 'YES' to confirm: " confirm
        [[ "$confirm" != "YES" ]] && { log "Aborted"; exit 1; }
    fi

    log "Restoring package database from $src"

    # Stop xbps services if running
    systemctl stop xbps 2>/dev/null || true

    rm -rf "$ROOT/var/db/xbps"
    cp -a "$src/xbps" "$ROOT/var/db/xbps"

    # Restore keys
    if [[ -d "$src/keys" ]]; then
        cp -a "$src/keys" "$ROOT/var/db/xbps/"
    fi

    # Restore config
    if [[ -d "$src/xbps.d" ]]; then
        cp -a "$src/xbps.d" "$ROOT/etc/"
    fi

    log "Restore completed"
    info "Run 'pkgdb-recovery check' to verify integrity"
}

cmd_list_broken() {
    log "Listing broken packages..."
    eval $XBPS_VERIFY 2>&1 | grep -E "(missing|corrupted|mismatch)" || info "No broken packages found"
}

cmd_fix_permissions() {
    log "Fixing package file permissions..."
    eval $XBPS_PKGDB -p
}

cmd_list_orphans() {
    log "Listing orphaned packages..."
    eval $XBPS_QUERY -O
}

cmd_list_manual() {
    log "Listing manually installed packages..."
    eval $XBPS_QUERY -m
}

cmd_clean_cache() {
    log "Cleaning package cache..."
    eval $XBPS_REMOVE -O
    rm -rf "$ROOT/var/cache/xbps/*" 2>/dev/null || true
    log "Cache cleaned"
}

# Main
main() {
    CMD="${1:-}"
    shift || true

    parse_global_opts "$@"

    # Remaining args after global options
    ARGS=("$@")

    case "$CMD" in
        check) cmd_check ;;
        repair) cmd_repair ;;
        rebuild) cmd_rebuild ;;
        verify) cmd_verify ;;
        backup) cmd_backup "${ARGS[0]:-}" ;;
        restore) cmd_restore "${ARGS[0]:-}" ;;
        list-broken) cmd_list_broken ;;
        fix-permissions) cmd_fix_permissions ;;
        list-orphans) cmd_list_orphans ;;
        list-manual) cmd_list_manual ;;
        clean-cache) cmd_clean_cache ;;
        *)
            usage
            exit 1
            ;;
    esac
}

main "$@"