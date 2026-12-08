#!/bin/bash
# Disaster Recovery Tool - Bare metal restore, disk imaging/cloning
# Part of RustOS Recovery Toolkit

set -euo pipefail

VERSION="1.0.0"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log() { echo -e "${GREEN}[DISASTER-RECOVERY]${NC} $*"; }
info() { echo -e "${BLUE}[INFO]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; }

usage() {
    cat <<EOF
Disaster Recovery Tool v$VERSION
Bare metal restore, disk imaging, and cloning

Usage: disaster-recovery [COMMAND] [OPTIONS]

Commands:
  create-image SOURCE DEST    Create system image (SOURCE=device, DEST=image file)
  restore-image IMAGE DEST    Restore system image to DEST device
  clone-disk SRC DST          Clone disk SRC to DST
  verify-image IMAGE          Verify image integrity
  list-images                 List available images
  mount-image IMAGE DIR       Mount image for inspection
  wipe-disk DISK              Securely wipe disk
  backup-mbr DISK FILE        Backup MBR/GPT to file
  restore-mbr DISK FILE       Restore MBR/GPT from file

Options:
  -c, --compress              Compress image with zstd
  -e, --exclude PATTERN       Exclude pattern (for create-image with filesystem)
  -b, --block-size SIZE       Block size for dd (default: 4M)
  -v, --verbose               Verbose output
  -f, --force                 Force operations (skip confirmations)
  -h, --help                  Show this help
  --version                   Show version

Examples:
  disaster-recovery create-image /dev/sda /mnt/backup/system.img
  disaster-recovery create-image /dev/sda /mnt/backup/system.img.zst -c
  disaster-recovery restore-image /mnt/backup/system.img /dev/sda
  disaster-recovery clone-disk /dev/sda /dev/sdb
  disaster-recovery verify-image /mnt/backup/system.img.zst
  disaster-recovery mount-image /mnt/backup/system.img /mnt/inspect
  disaster-recovery backup-mbr /dev/sda /mnt/backup/mbr.bak

Notes:
  - Requires root privileges
  - Source and destination must be different physical disks for clone
  - Images can be compressed with zstd (.zst extension)
  - Mount-image only works with uncompressed images
  - Always verify images before restoring
  - Wipe-disk uses multiple passes (secure erase)

Supported Image Formats:
  .img        Raw disk image (dd format)
  .img.zst    Zstd compressed raw image
  .img.gz     Gzip compressed raw image
  .img.xz     XZ compressed raw image

EOF
}

check_root() {
    if [[ $EUID -ne 0 ]]; then
        error "This tool must be run as root"
        exit 1
    fi
}

COMPRESS=false
BLOCK_SIZE="4M"
FORCE=false
VERBOSE=false
EXCLUDE=""

parse_global_opts() {
    while [[ $# -gt 0 ]]; do
        case $1 in
            -c|--compress) COMPRESS=true; shift ;;
            -b|--block-size) BLOCK_SIZE="$2"; shift 2 ;;
            -e|--exclude) EXCLUDE="$2"; shift 2 ;;
            -f|--force) FORCE=true; shift ;;
            -v|--verbose) VERBOSE=true; shift ;;
            *) break ;;
        esac
    done
}

get_compression_cmd() {
    local file="$1"
    if [[ "$file" == *.zst ]]; then
        echo "zstd -T0"
    elif [[ "$file" == *.gz ]]; then
        echo "gzip -c"
    elif [[ "$file" == *.xz ]]; then
        echo "xz -T0 -c"
    else
        echo "cat"
    fi
}

get_decompression_cmd() {
    local file="$1"
    if [[ "$file" == *.zst ]]; then
        echo "zstd -d -c"
    elif [[ "$file" == *.gz ]]; then
        echo "gzip -d -c"
    elif [[ "$file" == *.xz ]]; then
        echo "xz -d -c"
    else
        echo "cat"
    fi
}

confirm() {
    [[ "$FORCE" == "true" ]] && return 0
    local prompt="${1:-Continue?}"
    read -p "$prompt (y/N): " -n 1 -r
    echo
    [[ $REPLY =~ ^[Yy]$ ]]
}

cmd_create_image() {
    local source="${1:-}"
    local dest="${2:-}"
    [[ -z "$source" || -z "$dest" ]] && { error "Source and destination required"; usage; exit 1; }

    if [[ ! -b "$source" ]]; then
        error "Source $source is not a block device"
        exit 1
    fi

    local dest_dir=$(dirname "$dest")
    mkdir -p "$dest_dir"

    local compress_cmd=$(get_compression_cmd "$dest")
    local is_compressed=false
    [[ "$compress_cmd" != "cat" ]] && is_compressed=true

    log "Creating disk image"
    info "Source: $source"
    info "Destination: $dest"
    info "Block size: $BLOCK_SIZE"
    [[ "$is_compressed" == "true" ]] && info "Compression: $compress_cmd"

    if ! confirm "This will read the entire disk. Continue?"; then
        log "Aborted"
        exit 1
    fi

    local start_time=$(date +%s)
    local size=$(blockdev --getsize64 "$source")
    info "Disk size: $(numfmt --to=iec $size)"

    if [[ "$is_compressed" == "true" ]]; then
        dd if="$source" bs="$BLOCK_SIZE" status=progress conv=sync,noerror | \
            $compress_cmd > "$dest"
    else
        dd if="$source" of="$dest" bs="$BLOCK_SIZE" status=progress conv=sync,noerror
    fi

    sync

    local end_time=$(date +%s)
    local duration=$((end_time - start_time))
    local dest_size=$(stat -c%s "$dest" 2>/dev/null || stat -f%z "$dest" 2>/dev/null)

    log "Image created successfully"
    info "Time: ${duration}s"
    info "Image size: $(numfmt --to=iec $dest_size)"
    [[ "$is_compressed" == "true" ]] && info "Compression ratio: $(echo "scale=2; $dest_size * 100 / $size" | bc)%"
}

cmd_restore_image() {
    local image="${1:-}"
    local dest="${2:-}"
    [[ -z "$image" || -z "$dest" ]] && { error "Image and destination required"; usage; exit 1; }

    if [[ ! -f "$image" ]]; then
        error "Image file not found: $image"
        exit 1
    fi

    if [[ ! -b "$dest" ]]; then
        error "Destination $dest is not a block device"
        exit 1
    fi

    local decompress_cmd=$(get_decompression_cmd "$image")

    warn "This will OVERWRITE all data on $dest"
    warn "Image: $image"
    if ! confirm "Type 'YES' to confirm restore"; then
        log "Aborted"
        exit 1
    fi

    log "Restoring disk image"
    info "Image: $image"
    info "Destination: $dest"
    info "Block size: $BLOCK_SIZE"

    local start_time=$(date +%s)

    if [[ "$decompress_cmd" != "cat" ]]; then
        $decompress_cmd "$image" | dd of="$dest" bs="$BLOCK_SIZE" status=progress conv=sync,noerror
    else
        dd if="$image" of="$dest" bs="$BLOCK_SIZE" status=progress conv=sync,noerror
    fi

    sync

    local end_time=$(date +%s)
    log "Image restored successfully in $((end_time - start_time))s"

    # Reread partition table
    partprobe "$dest" 2>/dev/null || blockdev --rereadpt "$dest" 2>/dev/null || true
}

cmd_clone_disk() {
    local src="${1:-}"
    local dst="${2:-}"
    [[ -z "$src" || -z "$dst" ]] && { error "Source and destination required"; usage; exit 1; }

    if [[ ! -b "$src" ]] || [[ ! -b "$dst" ]]; then
        error "Both source and destination must be block devices"
        exit 1
    fi

    if [[ "$src" == "$dst" ]]; then
        error "Source and destination cannot be the same device"
        exit 1
    fi

    # Check if they're the same physical disk
    local src_disk=$(lsblk -no PKNAME "$src" | head -1)
    local dst_disk=$(lsblk -no PKNAME "$dst" | head -1)
    if [[ -n "$src_disk" && "$src_disk" == "$dst_disk" ]]; then
        warn "Source and destination appear to be on the same physical disk ($src_disk)"
        if ! confirm "Continue anyway?"; then
            log "Aborted"
            exit 1
        fi
    fi

    warn "This will DESTROY all data on $dst"
    info "Source: $src ($(blockdev --getsize64 "$src" | numfmt --to=iec))"
    info "Destination: $dst ($(blockdev --getsize64 "$dst" | numfmt --to=iec))"

    if ! confirm "Type 'YES' to confirm clone"; then
        log "Aborted"
        exit 1
    fi

    log "Cloning disk $src -> $dst"

    local start_time=$(date +%s)
    dd if="$src" of="$dst" bs="$BLOCK_SIZE" status=progress conv=sync,noerror
    sync

    local end_time=$(date +%s)
    log "Disk cloned successfully in $((end_time - start_time))s"

    partprobe "$dst" 2>/dev/null || blockdev --rereadpt "$dst" 2>/dev/null || true
}

cmd_verify_image() {
    local image="${1:-}"
    [[ -z "$image" ]] && { error "Image required"; usage; exit 1; }

    if [[ ! -f "$image" ]]; then
        error "Image file not found: $image"
        exit 1
    fi

    log "Verifying image: $image"

    if [[ "$image" == *.zst ]]; then
        zstd -t "$image" && log "Zstd integrity check passed"
    elif [[ "$image" == *.gz ]]; then
        gzip -t "$image" && log "Gzip integrity check passed"
    elif [[ "$image" == *.xz ]]; then
        xz -t "$image" && log "XZ integrity check passed"
    fi

    # Basic file info
    info "File: $(ls -lh "$image")"
    info "Type: $(file "$image")"

    # Try to read partition table
    if [[ "$image" != *.zst && "$image" != *.gz && "$image" != *.xz ]]; then
        fdisk -l "$image" 2>/dev/null || true
    fi
}

cmd_list_images() {
    local img_dir="/var/backups/images"
    [[ -d "$img_dir" ]] || img_dir="."

    log "Available images in $img_dir:"
    find "$img_dir" -maxdepth 1 -type f \( -name "*.img" -o -name "*.img.zst" -o -name "*.img.gz" -o -name "*.img.xz" \) -exec ls -lh {} \;
}

cmd_mount_image() {
    local image="${1:-}"
    local dir="${2:-}"
    [[ -z "$image" || -z "$dir" ]] && { error "Image and directory required"; usage; exit 1; }

    if [[ ! -f "$image" ]]; then
        error "Image file not found: $image"
        exit 1
    fi

    if [[ "$image" == *.zst || "$image" == *.gz || "$image" == *.xz ]]; then
        error "Cannot mount compressed image directly"
        error "Decompress first: zstd -d $image -o /tmp/image.img"
        exit 1
    fi

    mkdir -p "$dir"

    # Try to mount partitions
    local loop_dev=$(losetup -f --show -P "$image")
    info "Image attached to $loop_dev"

    # Mount partitions
    for part in ${loop_dev}p*; do
        if [[ -b "$part" ]]; then
            local mp="$dir$(basename "$part")"
            mkdir -p "$mp"
            if mount -o ro "$part" "$mp" 2>/dev/null; then
                info "Mounted $part at $mp"
            fi
        fi
    done

    # Also try whole disk mount
    if mount -o ro "$loop_dev" "$dir" 2>/dev/null; then
        info "Mounted whole image at $dir"
    fi

    log "Image mounted. Use 'losetup -d $loop_dev' to detach when done."
    info "Loop device: $loop_dev"
}

cmd_wipe_disk() {
    local disk="${1:-}"
    [[ -z "$disk" ]] && { error "Disk required"; usage; exit 1; }

    if [[ ! -b "$disk" ]]; then
        error "$disk is not a block device"
        exit 1
    fi

    warn "This will SECURELY ERASE all data on $disk"
    warn "This operation CANNOT be undone!"
    warn "Multiple passes will be performed."
    if ! confirm "Type 'YES' to confirm secure wipe"; then
        log "Aborted"
        exit 1
    fi

    log "Starting secure wipe of $disk"

    # Pass 1: Random data
    info "Pass 1/3: Writing random data..."
    dd if=/dev/urandom of="$disk" bs="$BLOCK_SIZE" status=progress conv=sync,noerror || true

    # Pass 2: Zeros
    info "Pass 2/3: Writing zeros..."
    dd if=/dev/zero of="$disk" bs="$BLOCK_SIZE" status=progress conv=sync,noerror || true

    # Pass 3: Random again
    info "Pass 3/3: Writing random data..."
    dd if=/dev/urandom of="$disk" bs="$BLOCK_SIZE" status=progress conv=sync,noerror || true

    sync
    log "Secure wipe completed"
}

cmd_backup_mbr() {
    local disk="${1:-}"
    local file="${2:-}"
    [[ -z "$disk" || -z "$file" ]] && { error "Disk and file required"; usage; exit 1; }

    log "Backing up MBR/GPT from $disk to $file"

    # Backup first 1MB (covers MBR + GPT headers)
    dd if="$disk" of="$file" bs=1M count=1 status=progress

    log "MBR/GPT backup saved to $file"
    info "Size: $(stat -c%s "$file" | numfmt --to=iec)"
}

cmd_restore_mbr() {
    local disk="${1:-}"
    local file="${2:-}"
    [[ -z "$disk" || -z "$file" ]] && { error "Disk and file required"; usage; exit 1; }

    if [[ ! -f "$file" ]]; then
        error "Backup file not found: $file"
        exit 1
    fi

    warn "This will OVERWRITE MBR/GPT on $disk"
    if ! confirm "Type 'YES' to confirm"; then
        log "Aborted"
        exit 1
    fi

    log "Restoring MBR/GPT to $disk from $file"
    dd if="$file" of="$disk" bs=1M count=1 status=progress conv=notrunc

    partprobe "$disk" 2>/dev/null || blockdev --rereadpt "$disk" 2>/dev/null || true
    log "MBR/GPT restored"
}

# Main
main() {
    check_root

    CMD="${1:-}"
    shift || true

    parse_global_opts "$@"

    case "$CMD" in
        create-image) cmd_create_image "$1" "$2" ;;
        restore-image) cmd_restore_image "$1" "$2" ;;
        clone-disk) cmd_clone_disk "$1" "$2" ;;
        verify-image) cmd_verify_image "$1" ;;
        list-images) cmd_list_images ;;
        mount-image) cmd_mount_image "$1" "$2" ;;
        wipe-disk) cmd_wipe_disk "$1" ;;
        backup-mbr) cmd_backup_mbr "$1" "$2" ;;
        restore-mbr) cmd_restore_mbr "$1" "$2" ;;
        *)
            usage
            exit 1
            ;;
    esac
}

main "$@"