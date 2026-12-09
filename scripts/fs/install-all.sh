#!/bin/bash
# Master installation script for ZFS/btrfs integration
# This script builds and installs all xbps packages

set -euo pipefail

BASE_DIR="$(dirname "$0")"
PACKAGES_DIR="$BASE_DIR/packages"
RUNSV_DIR="/etc/runit/sv"
RUNIT_DIR="/etc/runit/runsvdir/default"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

log() { echo -e "${GREEN}[INFO]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*" >&2; }

usage() {
    cat <<EOF
Usage: $0 [OPTIONS]

Install ZFS/btrfs integration packages for rustos

Options:
    --zfs-only          Install only ZFS packages
    --btrfs-only        Install only btrfs packages
    --no-kernel         Skip kernel module packages (dkms)
    --no-bootloader     Skip GRUB packages
    --no-initramfs      Skip initramfs hooks
    --no-auto-snapshot  Skip auto-snapshot packages
    --no-monitoring     Skip monitoring packages
    -h, --help          Show this help

Examples:
    $0                          # Install everything
    $0 --zfs-only               # Install only ZFS
    $0 --btrfs-only --no-kernel # Install btrfs userspace only
EOF
}

INSTALL_ZFS=true
INSTALL_BTRFS=true
INSTALL_KERNEL=true
INSTALL_BOOTLOADER=true
INSTALL_INITRAMFS=true
INSTALL_AUTO_SNAPSHOT=true
INSTALL_MONITORING=true

while [ $# -gt 0 ]; do
    case "$1" in
        --zfs-only)
            INSTALL_BTRFS=false
            shift
            ;;
        --btrfs-only)
            INSTALL_ZFS=false
            shift
            ;;
        --no-kernel)
            INSTALL_KERNEL=false
            shift
            ;;
        --no-bootloader)
            INSTALL_BOOTLOADER=false
            shift
            ;;
        --no-initramfs)
            INSTALL_INITRAMFS=false
            shift
            ;;
        --no-auto-snapshot)
            INSTALL_AUTO_SNAPSHOT=false
            shift
            ;;
        --no-monitoring)
            INSTALL_MONITORING=false
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            error "Unknown option: $1"
            usage
            exit 1
            ;;
    esac
done

# Check if running as root
if [ "$EUID" -ne 0 ]; then
    error "This script must be run as root"
    exit 1
fi

# Check for xbps
if ! command -v xbps-install >/dev/null 2>&1; then
    error "xbps-install not found. This script requires Void Linux or xbps."
    exit 1
fi

# Build packages in order
build_package() {
    local pkg_dir="$1"
    local template="$pkg_dir/template"

    if [ ! -f "$template" ]; then
        warn "No template found for $pkg_dir, skipping"
        return 0
    fi

    log "Building package: $(basename "$pkg_dir")"
    cd "$pkg_dir"
    xbps-src pkg "$pkg_dir" 2>&1 | tail -20
    log "Package built: $(basename "$pkg_dir")"
}

# Install package
install_package() {
    local pkg_name="$1"
    log "Installing package: $pkg_name"
    xbps-install -y "$pkg_name"
}

# Enable runit service
enable_service() {
    local svc_name="$1"
    local svc_dir="$RUNSV_DIR/$svc_name"

    if [ -d "$svc_dir" ]; then
        log "Enabling service: $svc_name"
        ln -sf "$svc_dir" "$RUNIT_DIR/$svc_name" 2>/dev/null || true
    else
        warn "Service directory not found: $svc_dir"
    fi
}

# Main installation flow
log "Starting ZFS/btrfs integration installation..."

# 1. Kernel modules (DKMS)
if [ "$INSTALL_KERNEL" = true ]; then
    if [ "$INSTALL_ZFS" = true ]; then
        build_package "$PACKAGES_DIR/spl-dkms"
        build_package "$PACKAGES_DIR/zfs-dkms"
        install_package "spl-dkms"
        install_package "zfs-dkms"
        enable_service "spl-dkms"
        enable_service "zfs-dkms"
    fi
fi

# 2. Userspace tools
if [ "$INSTALL_ZFS" = true ]; then
    build_package "$PACKAGES_DIR/zfs-userspace"
    install_package "zfs-userspace"
    enable_service "zfs-import"
    enable_service "zfs-mount"
    enable_service "zfs-share"
    enable_service "zfs-zed"
fi

if [ "$INSTALL_BTRFS" = true ]; then
    build_package "$PACKAGES_DIR/btrfs-progs"
    install_package "btrfs-progs"
    enable_service "btrfs-scan"
    enable_service "btrfs-mount"
fi

# 3. Bootloader
if [ "$INSTALL_BOOTLOADER" = true ]; then
    build_package "$PACKAGES_DIR/grub-zfs-btrfs"
    install_package "grub-zfs-btrfs"
    enable_service "grub-zfs-btrfs"
fi

# 4. initramfs hooks
if [ "$INSTALL_INITRAMFS" = true ]; then
    build_package "$PACKAGES_DIR/initramfs-zfs-btrfs"
    install_package "initramfs-zfs-btrfs"
    enable_service "initramfs-zfs-btrfs"
fi

# 5. Auto-snapshot
if [ "$INSTALL_AUTO_SNAPSHOT" = true ]; then
    if [ "$INSTALL_ZFS" = true ]; then
        build_package "$PACKAGES_DIR/zfs-auto-snapshot"
        install_package "zfs-auto-snapshot"
        enable_service "zfs-auto-snapshot-hourly"
        enable_service "zfs-auto-snapshot-daily"
        enable_service "zfs-auto-snapshot-weekly"
        enable_service "zfs-auto-snapshot-monthly"
    fi

    if [ "$INSTALL_BTRFS" = true ]; then
        build_package "$PACKAGES_DIR/btrfs-auto-snapshot"
        install_package "btrfs-auto-snapshot"
        enable_service "btrfs-auto-snapshot-hourly"
        enable_service "btrfs-auto-snapshot-daily"
        enable_service "btrfs-auto-snapshot-weekly"
        enable_service "btrfs-auto-snapshot-monthly"
    fi
fi

# 6. Monitoring
if [ "$INSTALL_MONITORING" = true ]; then
    if [ "$INSTALL_ZFS" = true ]; then
        build_package "$PACKAGES_DIR/zfs-monitoring"
        install_package "zfs-monitoring"
        enable_service "zfs-monitoring"
    fi

    if [ "$INSTALL_BTRFS" = true ]; then
        build_package "$PACKAGES_DIR/btrfs-monitoring"
        install_package "btrfs-monitoring"
        enable_service "btrfs-monitoring"
    fi
fi

# Copy scripts to system locations
log "Installing helper scripts..."

# Auto-snapshot scripts
install -Dm755 "$BASE_DIR/auto-snapshot/zfs-auto-snapshot" /usr/bin/zfs-auto-snapshot
install -Dm755 "$BASE_DIR/auto-snapshot/btrfs-auto-snapshot" /usr/bin/btrfs-auto-snapshot

# Monitoring scripts
install -Dm755 "$BASE_DIR/monitoring/zfs-monitor.sh" /usr/bin/zfs-monitor.sh
install -Dm755 "$BASE_DIR/monitoring/btrfs-monitor.sh" /usr/bin/btrfs-monitor.sh

# Root setup scripts
install -Dm755 "$BASE_DIR/root-setup/zfs/setup-root-on-zfs.sh" /usr/bin/setup-root-on-zfs
install -Dm755 "$BASE_DIR/root-setup/btrfs/setup-root-on-btrfs.sh" /usr/bin/setup-root-on-btrfs

# Encryption scripts
install -Dm755 "$BASE_DIR/encryption/zfs-encryption-setup.sh" /usr/bin/zfs-encryption-setup
install -Dm755 "$BASE_DIR/encryption/btrfs-luks-setup.sh" /usr/bin/btrfs-luks-setup

# RAID scripts
install -Dm755 "$BASE_DIR/raid/zfs-raid-setup.sh" /usr/bin/zfs-raid-setup
install -Dm755 "$BASE_DIR/raid/btrfs-raid-setup.sh" /usr/bin/btrfs-raid-setup

# Regenerate initramfs
log "Regenerating initramfs..."
if command -v dracut >/dev/null 2>&1; then
    dracut --force --regenerate-all
fi
if command -v mkinitcpio >/dev/null 2>&1; then
    mkinitcpio -P
fi

# Update GRUB
log "Updating GRUB configuration..."
if command -v grub-mkconfig >/dev/null 2>&1; then
    grub-mkconfig -o /boot/grub/grub.cfg
fi
if command -v grub2-mkconfig >/dev/null 2>&1; then
    grub2-mkconfig -o /boot/grub2/grub.cfg
fi

log "Installation complete!"
log ""
log "Summary of installed components:"
[ "$INSTALL_ZFS" = true ] && [ "$INSTALL_KERNEL" = true ] && log "  - ZFS kernel modules (DKMS)"
[ "$INSTALL_ZFS" = true ] && log "  - ZFS userspace tools (zfs, zpool, zed, zfsd)"
[ "$INSTALL_BTRFS" = true ] && log "  - btrfs-progs (mkfs, fsck, snapshot, send/receive, scrub)"
[ "$INSTALL_BOOTLOADER" = true ] && log "  - GRUB ZFS/btrfs modules"
[ "$INSTALL_INITRAMFS" = true ] && log "  - initramfs hooks (zfs-import, btrfs-scan, btrfs-mount)"
[ "$INSTALL_AUTO_SNAPSHOT" = true ] && [ "$INSTALL_ZFS" = true ] && log "  - ZFS auto-snapshot (hourly/daily/weekly/monthly)"
[ "$INSTALL_AUTO_SNAPSHOT" = true ] && [ "$INSTALL_BTRFS" = true ] && log "  - btrfs auto-snapshot (hourly/daily/weekly/monthly)"
[ "$INSTALL_MONITORING" = true ] && [ "$INSTALL_ZFS" = true ] && log "  - ZFS monitoring (zpool status, scrub, capacity)"
[ "$INSTALL_MONITORING" = true ] && [ "$INSTALL_BTRFS" = true ] && log "  - btrfs monitoring (scrub, balance, errors)"
log ""
log "Helper scripts installed:"
log "  - setup-root-on-zfs"
log "  - setup-root-on-btrfs"
log "  - zfs-encryption-setup"
log "  - btrfs-luks-setup"
log "  - zfs-raid-setup"
log "  - btrfs-raid-setup"
log ""
log "Next steps:"
log "  1. Reboot to load kernel modules"
log "  2. Use setup-root-on-zfs or setup-root-on-btrfs for root filesystem setup"
log "  3. Configure encryption with zfs-encryption-setup or btrfs-luks-setup"
log "  4. Configure RAID with zfs-raid-setup or btrfs-raid-setup"
log "  5. Check service status: sv status zfs-* btrfs-*"