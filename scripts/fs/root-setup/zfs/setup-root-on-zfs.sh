#!/bin/bash
# Setup root filesystem on ZFS
# This script creates a ZFS pool and datasets for root filesystem

set -euo pipefail

# Configuration
POOL_NAME="rpool"
DISK="/dev/disk/by-id/ATA_DISK"  # Change to your disk
HOSTID=$(head -c 4 /dev/urandom | od -An -tx4 | tr -d ' \n')
ROOT_DATASET="${POOL_NAME}/ROOT/default"
BOOT_DATASET="${POOL_NAME}/BOOT/default"
HOME_DATASET="${POOL_NAME}/HOME"
VAR_DATASET="${POOL_NAME}/VAR"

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

Setup root filesystem on ZFS.

Options:
    -d, --disk DISK         Target disk (default: $DISK)
    -p, --pool NAME         Pool name (default: $POOL_NAME)
    -e, --encrypt           Enable native ZFS encryption
    -r, --raid LEVEL        RAID level: none, mirror, raidz1, raidz2, raidz3
    -h, --help              Show this help

Examples:
    $0 --disk /dev/nvme0n1 --encrypt
    $0 --disk /dev/sda --disk /dev/sdb --raid mirror
    $0 --disk /dev/sda --disk /dev/sdb --disk /dev/sdc --raid raidz1
EOF
}

# Parse arguments
DISKS=()
RAID_LEVEL="none"
ENCRYPT=false

while [ $# -gt 0 ]; do
    case "$1" in
        -d|--disk)
            DISKS+=("$2")
            shift 2
            ;;
        -p|--pool)
            POOL_NAME="$2"
            shift 2
            ;;
        -e|--encrypt)
            ENCRYPT=true
            shift
            ;;
        -r|--raid)
            RAID_LEVEL="$2"
            shift 2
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

if [ ${#DISKS[@]} -eq 0 ]; then
    error "No disk specified. Use --disk option."
    usage
    exit 1
fi

# Check if running as root
if [ "$EUID" -ne 0 ]; then
    error "This script must be run as root"
    exit 1
fi

# Check if ZFS modules are loaded
if ! grep -q "^zfs " /proc/filesystems; then
    log "Loading ZFS modules..."
    modprobe zfs || { error "Failed to load ZFS module"; exit 1; }
fi

# Generate hostid if not exists
if [ ! -f /etc/hostid ]; then
    log "Generating hostid..."
    echo "$HOSTID" | xxd -r -p > /etc/hostid
fi

# Wipe disks
log "Wiping disks..."
for disk in "${DISKS[@]}"; do
    wipefs -a "$disk" 2>/dev/null || true
    sgdisk -Z "$disk" 2>/dev/null || true
done

# Create partitions
log "Creating partitions..."
for disk in "${DISKS[@]}"; do
    # EFI partition (1GB)
    sgdisk -n 1:0:+1G -t 1:EF00 -c 1:"EFI System Partition" "$disk"
    # ZFS partition (rest)
    sgdisk -n 2:0:0 -t 2:BF00 -c 2:"ZFS" "$disk"
done

# Wait for partitions to appear
sleep 2
udevadm settle

# Build zpool create command
ZPOOL_CMD="zpool create -f -o ashift=12"
ZPOOL_CMD+=" -O compression=lz4"
ZPOOL_CMD+=" -O atime=off"
ZPOOL_CMD+=" -O xattr=sa"
ZPOOL_CMD+=" -O acltype=posixacl"
ZPOOL_CMD+=" -O normalization=formD"
ZPOOL_CMD+=" -O mountpoint=none"
ZPOOL_CMD+=" -O canmount=off"
ZPOOL_CMD+=" -O devices=off"
ZPOOL_CMD+=" -R /mnt"

if [ "$ENCRYPT" = true ]; then
    ZPOOL_CMD+=" -O encryption=aes-256-gcm"
    ZPOOL_CMD+=" -O keyformat=passphrase"
    ZPOOL_CMD+=" -O keylocation=prompt"
fi

# Add vdevs based on RAID level
case "$RAID_LEVEL" in
    mirror)
        if [ ${#DISKS[@]} -lt 2 ]; then error "Mirror requires at least 2 disks"; exit 1; fi
        ZPOOL_CMD+=" mirror"
        for disk in "${DISKS[@]}"; do ZPOOL_CMD+=" ${disk}-part2"; done
        ;;
    raidz1)
        if [ ${#DISKS[@]} -lt 3 ]; then error "RAID-Z1 requires at least 3 disks"; exit 1; fi
        ZPOOL_CMD+=" raidz1"
        for disk in "${DISKS[@]}"; do ZPOOL_CMD+=" ${disk}-part2"; done
        ;;
    raidz2)
        if [ ${#DISKS[@]} -lt 4 ]; then error "RAID-Z2 requires at least 4 disks"; exit 1; fi
        ZPOOL_CMD+=" raidz2"
        for disk in "${DISKS[@]}"; do ZPOOL_CMD+=" ${disk}-part2"; done
        ;;
    raidz3)
        if [ ${#DISKS[@]} -lt 5 ]; then error "RAID-Z3 requires at least 5 disks"; exit 1; fi
        ZPOOL_CMD+=" raidz3"
        for disk in "${DISKS[@]}"; do ZPOOL_CMD+=" ${disk}-part2"; done
        ;;
    none|*)
        if [ ${#DISKS[@]} -gt 1 ]; then warn "Multiple disks with no RAID - using first disk only"; fi
        ZPOOL_CMD+=" ${DISKS[0]}-part2"
        ;;
esac

ZPOOL_CMD+=" $POOL_NAME"

log "Creating ZFS pool: $POOL_NAME"
eval "$ZPOOL_CMD" || { error "Failed to create pool"; exit 1; }

# Export and reimport with cachefile
log "Setting up pool cachefile..."
zpool set cachefile=/etc/zfs/zpool.cache "$POOL_NAME"
zpool export "$POOL_NAME"
zpool import -c /etc/zfs/zpool.cache -R /mnt "$POOL_NAME"

# Create datasets
log "Creating root dataset: $ROOT_DATASET"
zfs create -o mountpoint=none -o canmount=off "$ROOT_DATASET"
zfs create -o mountpoint=/ -o canmount=noauto "$ROOT_DATASET"

log "Creating boot dataset: $BOOT_DATASET"
zfs create -o mountpoint=/boot -o canmount=noauto "$BOOT_DATASET"

log "Creating home dataset: $HOME_DATASET"
zfs create -o mountpoint=/home -o canmount=on "$HOME_DATASET"

log "Creating var dataset: $VAR_DATASET"
zfs create -o mountpoint=/var -o canmount=on "$VAR_DATASET"

# Additional datasets
log "Creating additional datasets..."
zfs create -o mountpoint=/var/log -o canmount=on "${POOL_NAME}/VAR/log"
zfs create -o mountpoint=/var/cache -o canmount=on "${POOL_NAME}/VAR/cache"
zfs create -o mountpoint=/var/tmp -o canmount=on "${POOL_NAME}/VAR/tmp"
zfs create -o mountpoint=/var/spool -o canmount=on "${POOL_NAME}/VAR/spool"
zfs create -o mountpoint=/var/lib -o canmount=on "${POOL_NAME}/VAR/lib"
zfs create -o mountpoint=/var/lib/docker -o canmount=on "${POOL_NAME}/VAR/lib/docker"
zfs create -o mountpoint=/var/lib/libvirt -o canmount=on "${POOL_NAME}/VAR/lib/libvirt"

# Set bootfs property
log "Setting bootfs property..."
zpool set bootfs="$ROOT_DATASET" "$POOL_NAME"

# Mount datasets
log "Mounting datasets..."
zfs mount "$ROOT_DATASET"
zfs mount "$BOOT_DATASET"
zfs mount -a

# Create EFI filesystem on first disk
log "Creating EFI filesystem..."
mkfs.vfat -F32 "${DISKS[0]}-part1"
mkdir -p /mnt/boot/efi
mount "${DISKS[0]}-part1" /mnt/boot/efi

# Generate fstab
log "Generating /etc/fstab..."
cat > /mnt/etc/fstab << EOF
# ZFS datasets
$ROOT_DATASET   /       zfs     defaults,noatime,xattr=sa,acltype=posixacl        0 0
$BOOT_DATASET   /boot   zfs     defaults,noatime,xattr=sa,acltype=posixacl        0 0
$HOME_DATASET   /home   zfs     defaults,noatime,xattr=sa,acltype=posixacl        0 0
$VAR_DATASET    /var    zfs     defaults,noatime,xattr=sa,acltype=posixacl        0 0
# EFI partition
$(blkid -o value -s UUID "${DISKS[0]}-part1")  /boot/efi  vfat  defaults,noatime  0 2
# ZFS swap (optional)
# /dev/zvol/$POOL_NAME/swap  none  swap  defaults  0 0
EOF

log "Root on ZFS setup complete!"
log "Pool: $POOL_NAME"
log "Root dataset: $ROOT_DATASET"
log "Boot dataset: $BOOT_DATASET"
log ""
log "Next steps:"
log "  1. Install base system to /mnt"
log "  2. Chroot into /mnt"
log "  3. Install zfs-dkms, zfs-userspace, grub-zfs-btrfs, initramfs-zfs-btrfs"
log "  4. Run: grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=rustos"
log "  5. Run: grub-mkconfig -o /boot/grub/grub.cfg"
log "  6. Run: dracut --force --regenerate-all"
log "  7. Update /etc/default/grub with: GRUB_CMDLINE_LINUX_DEFAULT=\"root=ZFS=$ROOT_DATASET ro quiet\""

exit 0