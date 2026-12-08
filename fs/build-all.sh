#!/bin/bash
# Build all ZFS and btrfs packages for rustos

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

# Base directory
BASE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Package directories
ZFS_PKGS="$BASE_DIR/zfs/xbps-packages"
BTRFS_PKGS="$BASE_DIR/btrfs/xbps-packages"

# Source directories for FILESDIR
ZFS_FILESDIRS=(
    "$BASE_DIR/zfs/dkms"
    "$BASE_DIR/zfs/userspace-tools"
    "$BASE_DIR/zfs/initramfs-hooks"
    "$BASE_DIR/zfs/grub-integration"
    "$BASE_DIR/zfs/snapshot-rollback"
    "$BASE_DIR/zfs/encryption"
    "$BASE_DIR/zfs/raid"
    "$BASE_DIR/zfs/monitoring"
    "$BASE_DIR/zfs/runit-services"
)

BTRFS_FILESDIRS=(
    "$BASE_DIR/btrfs/userspace-tools"
    "$BASE_DIR/btrfs/initramfs-hooks"
    "$BASE_DIR/btrfs/grub-integration"
    "$BASE_DIR/btrfs/snapshot-rollback"
    "$BASE_DIR/btrfs/encryption"
    "$BASE_DIR/btrfs/raid"
    "$BASE_DIR/btrfs/monitoring"
    "$BASE_DIR/btrfs/runit-services"
)

COMMON_FILESDIRS=(
    "$BASE_DIR/common/initramfs"
    "$BASE_DIR/common/bootloader"
    "$BASE_DIR/common/root-on-fs"
    "$BASE_DIR/common/runit-services"
)

usage() {
    cat <<EOF
Usage: $0 [OPTIONS]

Build all ZFS and btrfs xbps packages.

Options:
    -z, --zfs-only      Build only ZFS packages
    -b, --btrfs-only    Build only btrfs packages
    -c, --clean         Clean build directories before building
    -j, --jobs N        Number of parallel build jobs (default: auto)
    -r, --repository    Create local xbps repository after build
    -h, --help          Show help

Examples:
    $0                  # Build all packages
    $0 -z               # Build only ZFS packages
    $0 -b -c            # Clean build btrfs packages
    $0 -r               # Build and create repository
EOF
}

clean_build() {
    local pkg_dir="$1"
    info "Cleaning $pkg_dir"
    rm -rf "$pkg_dir"/builddir
    rm -rf "$pkg_dir"/pkg
    rm -f "$pkg_dir"/*.xbps
}

prepare_filesdir() {
    local template="$1"
    local pkg_dir=$(dirname "$template")
    local filesdir="$pkg_dir/files"

    info "Preparing filesdir for $(basename "$pkg_dir")"

    rm -rf "$filesdir"
    mkdir -p "$filesdir"

    # Copy relevant files based on package name
    local pkg_name=$(basename "$pkg_dir")

    case "$pkg_name" in
        zfs-dkms)
            cp -r "$BASE_DIR/zfs/dkms"/* "$filesdir/" 2>/dev/null || true
            ;;
        zfs-tools)
            cp -r "$BASE_DIR/zfs/userspace-tools"/* "$filesdir/" 2>/dev/null || true
            cp -r "$BASE_DIR/zfs/runit-services"/* "$filesdir/" 2>/dev/null || true
            ;;
        zfs-snapshot)
            cp -r "$BASE_DIR/zfs/snapshot-rollback"/* "$filesdir/" 2>/dev/null || true
            ;;
        zfs-encrypt)
            cp -r "$BASE_DIR/zfs/encryption"/* "$filesdir/" 2>/dev/null || true
            ;;
        zfs-raid)
            cp -r "$BASE_DIR/zfs/raid"/* "$filesdir/" 2>/dev/null || true
            ;;
        zfs-monitor)
            cp -r "$BASE_DIR/zfs/monitoring"/* "$filesdir/" 2>/dev/null || true
            ;;
        zfs-grub)
            cp -r "$BASE_DIR/zfs/grub-integration"/* "$filesdir/" 2>/dev/null || true
            ;;
        btrfs-tools)
            cp -r "$BASE_DIR/btrfs/userspace-tools"/* "$filesdir/" 2>/dev/null || true
            cp -r "$BASE_DIR/btrfs/runit-services"/* "$filesdir/" 2>/dev/null || true
            ;;
        btrfs-snapshot)
            cp -r "$BASE_DIR/btrfs/snapshot-rollback"/* "$filesdir/" 2>/dev/null || true
            ;;
        btrfs-luks)
            cp -r "$BASE_DIR/btrfs/encryption"/* "$filesdir/" 2>/dev/null || true
            ;;
        btrfs-raid)
            cp -r "$BASE_DIR/btrfs/raid"/* "$filesdir/" 2>/dev/null || true
            ;;
        btrfs-monitor)
            cp -r "$BASE_DIR/btrfs/monitoring"/* "$filesdir/" 2>/dev/null || true
            ;;
        btrfs-grub)
            cp -r "$BASE_DIR/btrfs/grub-integration"/* "$filesdir/" 2>/dev/null || true
            ;;
    esac

    # Make scripts executable
    find "$filesdir" -name "*.sh" -exec chmod +x {} \;
    find "$filesdir" -name "*.run" -exec chmod +x {} \;
}

build_package() {
    local template="$1"
    local pkg_dir=$(dirname "$template")

    info "Building $(basename "$pkg_dir")..."

    cd "$pkg_dir"

    if ! xbps-build -A .; then
        error "Failed to build $(basename "$pkg_dir")"
        return 1
    fi

    success "Built $(basename "$pkg_dir")"
    return 0
}

create_repository() {
    local repo_dir="$BASE_DIR/repo"
    info "Creating local repository at $repo_dir"

    mkdir -p "$repo_dir"

    # Copy all built packages
    find "$ZFS_PKGS" -name "*.xbps" -exec cp {} "$repo_dir/" \;
    find "$BTRFS_PKGS" -name "*.xbps" -exec cp {} "$repo_dir/" \;

    # Create repository index
    cd "$repo_dir"
    xbps-rindex -a *.xbps

    success "Repository created at $repo_dir"
    info "Add to xbps.conf: repository=$repo_dir"
}

main() {
    local zfs_only=false
    local btrfs_only=false
    local clean=false
    local jobs=""
    local create_repo=false

    while [[ $# -gt 0 ]]; do
        case $1 in
            -z|--zfs-only) zfs_only=true; shift ;;
            -b|--btrfs-only) btrfs_only=true; shift ;;
            -c|--clean) clean=true; shift ;;
            -j|--jobs) jobs="$2"; shift 2 ;;
            -r|--repository) create_repo=true; shift ;;
            -h|--help) usage; exit 0 ;;
            *) error "Unknown option: $1"; usage; exit 1 ;;
        esac
    done

    # Check for xbps-build
    if ! command -v xbps-build >/dev/null 2>&1; then
        error "xbps-build not found. Install xbps-src package."
        exit 1
    fi

    # Build ZFS packages
    if [[ "$btrfs_only" != "true" ]]; then
        info "=== Building ZFS Packages ==="

        for template in "$ZFS_PKGS"/*.template; do
            [[ -f "$template" ]] || continue
            local pkg_dir=$(dirname "$template")

            if [[ "$clean" == "true" ]]; then
                clean_build "$pkg_dir"
            fi

            prepare_filesdir "$template"
            build_package "$template" || exit 1
        done
    fi

    # Build btrfs packages
    if [[ "$zfs_only" != "true" ]]; then
        info "=== Building btrfs Packages ==="

        for template in "$BTRFS_PKGS"/*.template; do
            [[ -f "$template" ]] || continue
            local pkg_dir=$(dirname "$template")

            if [[ "$clean" == "true" ]]; then
                clean_build "$pkg_dir"
            fi

            prepare_filesdir "$template"
            build_package "$template" || exit 1
        done
    fi

    # Create repository if requested
    if [[ "$create_repo" == "true" ]]; then
        create_repository
    fi

    success "All packages built successfully!"
    info "Packages located in:"
    find "$ZFS_PKGS" -name "*.xbps" | sed 's/^/  /'
    find "$BTRFS_PKGS" -name "*.xbps" | sed 's/^/  /'
}

main "$@"