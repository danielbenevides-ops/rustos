#!/bin/bash
# Partition Recovery Tool - Wrapper for testdisk/photorec
# Part of RustOS Recovery Toolkit

set -euo pipefail

VERSION="1.0.0"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log() { echo -e "${GREEN}[PART-RECOVERY]${NC} $*"; }
info() { echo -e "${BLUE}[INFO]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; }

usage() {
    cat <<EOF
Partition Recovery Tool v$VERSION
Wrapper for testdisk (partition recovery) and photorec (file recovery)

Usage: partition-recovery [COMMAND] [OPTIONS]

Commands:
  analyze DISK          Analyze disk for lost partitions (testdisk)
  recover DISK          Interactive partition recovery (testdisk)
  photorec DISK [DEST]  File recovery with photorec
  list DISK             List current partition table
  backup DISK FILE      Backup partition table to file
  restore DISK FILE     Restore partition table from file
  fix-mbr DISK          Fix MBR boot code
  fix-gpt DISK          Fix GPT headers

Options:
  -y, --yes             Non-interactive mode (answer yes to all prompts)
  -l, --log FILE        Log file for testdisk/photorec
  -h, --help            Show this help
  --version             Show version

Examples:
  partition-recovery analyze /dev/sda
  partition-recovery recover /dev/sda
  partition-recovery photorec /dev/sda /mnt/recovery
  partition-recovery backup /dev/sda /mnt/backup/partitions.bak
  partition-recovery restore /dev/sda /mnt/backup/partitions.bak
  partition-recovery fix-mbr /dev/sda

Notes:
  - Always backup partition table before making changes
  - For photorec, destination must be on a DIFFERENT disk than source
  - Testdisk interactive mode provides the most control
  - Photorec recovers files by signatures, not filesystem structure

EOF
}

# Check if running as root
check_root() {
    if [[ $EUID -ne 0 ]]; then
        error "This tool must be run as root"
        exit 1
    fi
}

# Validate disk
validate_disk() {
    local disk="$1"
    if [[ ! -b "$disk" ]]; then
        error "Disk $disk does not exist or is not a block device"
        exit 1
    fi
}

# Backup partition table
backup_partition_table() {
    local disk="$1"
    local file="$2"

    log "Backing up partition table from $disk to $file"

    mkdir -p "$(dirname "$file")"

    # Backup using sfdisk (works for both MBR and GPT)
    sfdisk -d "$disk" > "$file"

    # Also backup with dd for MBR/GPT headers
    local header_file="${file}.header"
    dd if="$disk" of="$header_file" bs=512 count=34 2>/dev/null || \
    dd if="$disk" of="$header_file" bs=512 count=1 2>/dev/null || true

    log "Partition table backed up successfully"
    info "Main backup: $file"
    info "Header backup: $header_file"
}

# Restore partition table
restore_partition_table() {
    local disk="$1"
    local file="$2"

    warn "This will OVERWRITE the partition table on $disk"
    warn "Make sure you have the correct backup file!"
    read -p "Type 'YES' to confirm: " confirm
    [[ "$confirm" != "YES" ]] && { log "Aborted"; exit 1; }

    log "Restoring partition table to $disk from $file"

    # Restore using sfdisk
    sfdisk "$disk" < "$file"

    # Restore header if exists
    local header_file="${file}.header"
    if [[ -f "$header_file" ]]; then
        dd if="$header_file" of="$disk" bs=512 count=34 2>/dev/null || \
        dd if="$header_file" of="$disk" bs=512 count=1 2>/dev/null || true
    fi

    # Reread partition table
    partprobe "$disk" 2>/dev/null || blockdev --rereadpt "$disk" 2>/dev/null || true

    log "Partition table restored successfully"
}

# Analyze disk with testdisk
analyze_disk() {
    local disk="$1"
    local log_file="${2:-/var/log/testdisk.log}"

    log "Analyzing disk $disk for lost partitions..."
    info "This will run testdisk in non-interactive analyze mode"
    info "Log will be saved to: $log_file"

    testdisk "/dev/$disk" -analyze -log "$log_file"
}

# Interactive recovery with testdisk
recover_disk() {
    local disk="$1"
    local log_file="${2:-/var/log/testdisk.log}"

    log "Starting interactive partition recovery on $disk"
    info "Testdisk will open in interactive mode"
    info "Log will be saved to: $log_file"
    info ""
    info "Quick guide:"
    info "  1. Select disk -> Proceed -> Intel/PC partition (or EFI GPT)"
    info "  2. Analyse -> Quick Search -> Deeper Search (if needed)"
    info "  3. Select partitions to recover (P=Primary, L=Logical, *=Bootable)"
    info "  4. Write -> Confirm -> Quit"
    info ""

    read -p "Press Enter to start testdisk..."

    testdisk "/dev/$disk" -log "$log_file"
}

# File recovery with photorec
photorec_recovery() {
    local disk="$1"
    local dest="${2:-/recovery}"

    log "Starting file recovery with photorec on $disk"
    info "Destination directory: $dest"
    warn "IMPORTANT: Destination MUST be on a DIFFERENT physical disk than source!"
    warn "Recovered files will be organized by type in recup_dir.* folders"
    info ""

    # Check destination
    if [[ "$(df "$dest" --output=source | tail -1)" == "$(df "$disk" --output=source | tail -1)" ]]; then
        error "Destination appears to be on the same disk as source!"
        error "Please specify a destination on a different physical disk."
        exit 1
    fi

    mkdir -p "$dest"

    read -p "Press Enter to start photorec..."

    photorec "/dev/$disk" /d "$dest" /log /var/log/photorec.log
}

# List partitions
list_partitions() {
    local disk="$1"

    log "Partition table for $disk:"
    echo ""
    fdisk -l "$disk"
    echo ""
    parted "$disk" print
    echo ""
    lsblk -f "$disk"
}

# Fix MBR
fix_mbr() {
    local disk="$1"

    warn "This will rewrite the MBR boot code on $disk"
    warn "This does NOT modify the partition table, only the boot code"
    read -p "Continue? (y/N): " -n 1 -r
    echo
    [[ ! $REPLY =~ ^[Yy]$ ]] && { log "Aborted"; exit 1; }

    log "Writing generic MBR boot code to $disk"
    dd if=/usr/lib/syslinux/mbr/mbr.bin of="$disk" bs=440 count=1 conv=notrunc 2>/dev/null || \
    dd if=/usr/share/syslinux/mbr.bin of="$disk" bs=440 count=1 conv=notrunc 2>/dev/null || \
    error "MBR binary not found. Install syslinux package."

    log "MBR boot code written"
}

# Fix GPT
fix_gpt() {
    local disk="$1"

    warn "This will attempt to repair GPT headers on $disk"
    warn "Use with caution - can cause data loss if used incorrectly"
    read -p "Type 'YES' to confirm: " confirm
    [[ "$confirm" != "YES" ]] && { log "Aborted"; exit 1; }

    log "Attempting GPT repair on $disk"

    # Use gdisk to repair
    gdisk "$disk" <<'GDISK_CMDS'
r
c
w
y
GDISK_CMDS

    log "GPT repair attempted"
}

# Main
main() {
    check_root

    CMD="${1:-}"
    shift || true

    YES_MODE=false
    LOG_FILE=""

    while [[ $# -gt 0 ]]; do
        case $1 in
            -y|--yes) YES_MODE=true; shift ;;
            -l|--log) LOG_FILE="$2"; shift 2 ;;
            -h|--help) usage; exit 0 ;;
            --version) echo "partition-recovery v$VERSION"; exit 0 ;;
            *) break ;;
        esac
    done

    case "$CMD" in
        analyze)
            DISK="${1:-}"
            [[ -z "$DISK" ]] && { error "Disk required"; usage; exit 1; }
            validate_disk "$DISK"
            analyze_disk "$DISK" "${LOG_FILE:-/var/log/testdisk.log}"
            ;;
        recover)
            DISK="${1:-}"
            [[ -z "$DISK" ]] && { error "Disk required"; usage; exit 1; }
            validate_disk "$DISK"
            recover_disk "$DISK" "${LOG_FILE:-/var/log/testdisk.log}"
            ;;
        photorec)
            DISK="${1:-}"
            DEST="${2:-/recovery}"
            [[ -z "$DISK" ]] && { error "Disk required"; usage; exit 1; }
            validate_disk "$DISK"
            photorec_recovery "$DISK" "$DEST"
            ;;
        list)
            DISK="${1:-}"
            [[ -z "$DISK" ]] && { error "Disk required"; usage; exit 1; }
            validate_disk "$DISK"
            list_partitions "$DISK"
            ;;
        backup)
            DISK="${1:-}"
            FILE="${2:-}"
            [[ -z "$DISK" || -z "$FILE" ]] && { error "Disk and file required"; usage; exit 1; }
            validate_disk "$DISK"
            backup_partition_table "$DISK" "$FILE"
            ;;
        restore)
            DISK="${1:-}"
            FILE="${2:-}"
            [[ -z "$DISK" || -z "$FILE" ]] && { error "Disk and file required"; usage; exit 1; }
            validate_disk "$DISK"
            [[ ! -f "$FILE" ]] && { error "Backup file not found: $FILE"; exit 1; }
            restore_partition_table "$DISK" "$FILE"
            ;;
        fix-mbr)
            DISK="${1:-}"
            [[ -z "$DISK" ]] && { error "Disk required"; usage; exit 1; }
            validate_disk "$DISK"
            fix_mbr "$DISK"
            ;;
        fix-gpt)
            DISK="${1:-}"
            [[ -z "$DISK" ]] && { error "Disk required"; usage; exit 1; }
            validate_disk "$DISK"
            fix_gpt "$DISK"
            ;;
        *)
            usage
            exit 1
            ;;
    esac
}

main "$@"