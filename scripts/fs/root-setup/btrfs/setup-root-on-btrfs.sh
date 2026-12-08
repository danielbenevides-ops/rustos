#!/bin/bash
# Setup root filesystem on btrfs
# This script creates a btrfs filesystem with subvolumes for root

set -euo pipefail

# Configuration
DISK="/dev/disk/by-id/ATA_DISK"  # Change to your disk
LABEL="btrfs-root"
SUBVOL_ROOT="@"
SUBVOL_HOME="@home"
SUBVOL_VAR="@var"
SUBVOL_SNAPSHOTS="@snapshots"
SUBVOL_LOG="@log"
SUBVOL_CACHE="@cache"
SUBVOL_TMP="@tmp"
SUBVOL_SPOOL="@spool"
SUBVOL_LIB="@lib"
SUBVOL_DOCKER="@docker"
SUBVOL_LIBVIRT="@libvirt"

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

Setup root filesystem on btrfs.

Options:
    -d, --disk DISK         Target disk (default: $DISK)
    -l, --label LABEL       Filesystem label (default: $LABEL)
    -e, --encrypt           Use LUKS encryption
    -r, --raid LEVEL        RAID level: single, dup, raid0, raid1, raid10, raid5, raid6
    -h, --help              Show this help

Examples:
    $0 --disk /dev/nvme0n1 --encrypt
    $0 --disk /dev/sda --disk /dev/sdb --raid raid1
    $0 --disk /dev/sda --disk /dev/sdb --disk /dev/sdc --raid raid5
EOF
}

# Parse arguments
DISKS=()
RAID_LEVEL="single"
ENCRYPT=false

while [ $# -gt 0 ]; do
    case "$1" in
        -d|--disk)
            DISKS+=("$2")
            shift 2
            ;;
        -l|--label)
            LABEL="$2"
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

# Check if btrfs module is loaded
if ! grep -q "^btrfs " /proc/filesystems; then
    log "Loading btrfs module..."
    modprobe btrfs || { error "Failed to load btrfs module"; exit 1; }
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
    # btrfs partition (rest)
    sgdisk -n 2:0:0 -t 2:8300 -c 2:"btrfs" "$disk"
done

# Wait for partitions to appear
sleep 2
udevadm settle

# Setup encryption if requested
BTRFS_DEVICES=()
if [ "$ENCRYPT" = true ]; then
    log "Setting up LUKS encryption..."
    for disk in "${DISKS[@]}"; do
        part="${disk}-part2"
        crypt_name="crypt-$(basename "$part")"

        # Create LUKS container
        echo "Enter passphrase for $part:"
        cryptsetup luksFormat --type luks2 "$part"
        cryptsetup open "$part" "$crypt_name"
        BTRFS_DEVICES+=("/dev/mapper/$crypt_name")
    done
else
    for disk in "${DISKS[@]}"; do
        BTRFS_DEVICES+=("${disk}-part2")
    fi
fi

# Build mkfs.btrfs command
MKFS_CMD="mkfs.btrfs -f -L $LABEL"

# Set data and metadata profiles based on RAID level
case "$RAID_LEVEL" in
    single)
        MKFS_CMD+=" -d single -m single"
        ;;
    dup)
        MKFS_CMD+=" -d dup -m dup"
        ;;
    raid0)
        if [ ${#BTRFS_DEVICES[@]} -lt 2 ]; then error "RAID0 requires at least 2 devices"; exit 1; fi
        MKFS_CMD+=" -d raid0 -m raid0"
        ;;
    raid1)
        if [ ${#BTRFS_DEVICES[@]} -lt 2 ]; then error "RAID1 requires at least 2 devices"; exit 1; fi
        MKFS_CMD+=" -d raid1 -m raid1"
        ;;
    raid10)
        if [ ${#BTRFS_DEVICES[@]} -lt 4 ]; then error "RAID10 requires at least 4 devices"; exit 1; fi
        MKFS_CMD+=" -d raid10 -m raid10"
        ;;
    raid5)
        if [ ${#BTRFS_DEVICES[@]} -lt 3 ]; then error "RAID5 requires at least 3 devices"; exit 1; fi
        MKFS_CMD+=" -d raid5 -m raid5"
        ;;
    raid6)
        if [ ${#BTRFS_DEVICES[@]} -lt 4 ]; then error "RAID6 requires at least 4 devices"; exit 1; fi
        MKFS_CMD+=" -d raid6 -m raid6"
        ;;
    *)
        error "Unknown RAID level: $RAID_LEVEL"
        exit 1
        ;;
esac

# Add devices
for dev in "${BTRFS_DEVICES[@]}"; do
    MKFS_CMD+=" $dev"
done

log "Creating btrfs filesystem..."
eval "$MKFS_CMD" || { error "Failed to create btrfs filesystem"; exit 1; }

# Mount the filesystem to create subvolumes
log "Mounting filesystem to create subvolumes..."
mount "${BTRFS_DEVICES[0]}" /mnt

# Create subvolumes
log "Creating subvolumes..."
btrfs subvolume create /mnt/$SUBVOL_ROOT
btrfs subvolume create /mnt/$SUBVOL_HOME
btrfs subvolume create /mnt/$SUBVOL_VAR
btrfs subvolume create /mnt/$SUBVOL_SNAPSHOTS
btrfs subvolume create /mnt/$SUBVOL_LOG
btrfs subvolume create /mnt/$SUBVOL_CACHE
btrfs subvolume create /mnt/$SUBVOL_TMP
btrfs subvolume create /mnt/$SUBVOL_SPOOL
btrfs subvolume create /mnt/$SUBVOL_LIB
btrfs subvolume create /mnt/$SUBVOL_DOCKER
btrfs subvolume create /mnt/$SUBVOL_LIBVIRT

# Set default subvolume
log "Setting default subvolume to $SUBVOL_ROOT..."
btrfs subvolume set-default /mnt/$SUBVOL_ROOT

# Unmount and remount with subvol
umount /mnt

log "Mounting subvolumes..."
# Mount root subvolume
mount -o subvol=$SUBVOL_ROOT,compress=zstd:3,noatime,space_cache=v2 "${BTRFS_DEVICES[0]}" /mnt

# Create mountpoints
mkdir -p /mnt/boot/efi
mkdir -p /mnt/home
mkdir -p /mnt/var
mkdir -p /mnt/var/log
mkdir -p /mnt/var/cache
mkdir -p /mnt/var/tmp
mkdir -p /mnt/var/spool
mkdir -p /mnt/var/lib
mkdir -p /mnt/var/lib/docker
mkdir -p /mnt/var/lib/libvirt
mkdir -p /mnt/.snapshots

# Mount subvolumes
mount -o subvol=$SUBVOL_HOME,compress=zstd:3,noatime,space_cache=v2 "${BTRFS_DEVICES[0]}" /mnt/home
mount -o subvol=$SUBVOL_VAR,compress=zstd:3,noatime,space_cache=v2 "${BTRFS_DEVICES[0]}" /mnt/var
mount -o subvol=$SUBVOL_LOG,compress=zstd:3,noatime,space_cache=v2 "${BTRFS_DEVICES[0]}" /mnt/var/log
mount -o subvol=$SUBVOL_CACHE,compress=zstd:3,noatime,space_cache=v2 "${BTRFS_DEVICES[0]}" /mnt/var/cache
mount -o subvol=$SUBVOL_TMP,compress=zstd:3,noatime,space_cache=v2 "${BTRFS_DEVICES[0]}" /mnt/var/tmp
mount -o subvol=$SUBVOL_SPOOL,compress=zstd:3,noatime,space_cache=v2 "${BTRFS_DEVICES[0]}" /mnt/var/spool
mount -o subvol=$SUBVOL_LIB,compress=zstd:3,noatime,space_cache=v2 "${BTRFS_DEVICES[0]}" /mnt/var/lib
mount -o subvol=$SUBVOL_DOCKER,compress=zstd:3,noatime,space_cache=v2 "${BTRFS_DEVICES[0]}" /mnt/var/lib/docker
mount -o subvol=$SUBVOL_LIBVIRT,compress=zstd:3,noatime,space_cache=v2 "${BTRFS_DEVICES[0]}" /mnt/var/lib/libvirt
mount -o subvol=$SUBVOL_SNAPSHOTS,compress=zstd:3,noatime,space_cache=v2 "${BTRFS_DEVICES[0]}" /mnt/.snapshots

# Create EFI filesystem on first disk
log "Creating EFI filesystem..."
mkfs.vfat -F32 "${DISKS[0]}-part1"
mount "${DISKS[0]}-part1" /mnt/boot/efi

# Get UUIDs
ROOT_UUID=$(blkid -o value -s UUID "${BTRFS_DEVICES[0]}")
EFI_UUID=$(blkid -o value -s UUID "${DISKS[0]}-part1")

# Generate fstab
log "Generating /etc/fstab..."
cat > /mnt/etc/fstab << EOF
# btrfs subvolumes
UUID=$ROOT_UUID  /       btrfs   defaults,noatime,compress=zstd:3,space_cache=v2,subvol=$SUBVOL_ROOT      0 0
UUID=$ROOT_UUID  /home   btrfs   defaults,noatime,compress=zstd:3,space_cache=v2,subvol=$SUBVOL_HOME     0 0
UUID=$ROOT_UUID  /var    btrfs   defaults,noatime,compress=zstd:3,space_cache=v2,subvol=$SUBVOL_VAR      0 0
UUID=$ROOT_UUID  /var/log    btrfs  defaults,noatime,compress=zstd:3,space_cache=v2,subvol=$SUBVOL_LOG   0 0
UUID=$ROOT_UUID  /var/cache  btrfs  defaults,noatime,compress=zstd:3,space_cache=v2,subvol=$SUBVOL_CACHE 0 0
UUID=$ROOT_UUID  /var/tmp    btrfs  defaults,noatime,compress=zstd:3,space_cache=v2,subvol=$SUBVOL_TMP   0 0
UUID=$ROOT_UUID  /var/spool  btrfs  defaults,noatime,compress=zstd:3,space_cache=v2,subvol=$SUBVOL_SPOOL 0 0
UUID=$ROOT_UUID  /var/lib    btrfs  defaults,noatime,compress=zstd:3,space_cache=v2,subvol=$SUBVOL_LIB   0 0
UUID=$ROOT_UUID  /var/lib/docker btrfs defaults,noatime,compress=zstd:3,space_cache=v2,subvol=$SUBVOL_DOCKER 0 0
UUID=$ROOT_UUID  /var/lib/libvirt btrfs defaults,noatime,compress=zstd:3,space_cache=v2,subvol=$SUBVOL_LIBVIRT 0 0
UUID=$ROOT_UUID  /.snapshots btrfs defaults,noatime,compress=zstd:3,space_cache=v2,subvol=$SUBVOL_SNAPSHOTS 0 0
# EFI partition
UUID=$EFI_UUID  /boot/efi  vfat  defaults,noatime  0 2
EOF

# Generate crypttab if encrypted
if [ "$ENCRYPT" = true ]; then
    log "Generating /etc/crypttab..."
    cat > /mnt/etc/crypttab << EOF
# LUKS encrypted devices
$(for i in "${!DISKS[@]}"; do
    part="${DISKS[$i]}-part2"
    crypt_name="crypt-$(basename "$part")"
    part_uuid=$(blkid -o value -s UUID "$part")
    echo "$crypt_name UUID=$part_uuid none luks"
done)
EOF
fi

log "Root on btrfs setup complete!"
log "Filesystem label: $LABEL"
log "RAID level: $RAID_LEVEL"
log "Encryption: $ENCRYPT"
log "Root subvolume: $SUBVOL_ROOT"
log ""
log "Subvolumes created:"
log "  $SUBVOL_ROOT (root)"
log "  $SUBVOL_HOME (/home)"
log "  $SUBVOL_VAR (/var)"
log "  $SUBVOL_LOG (/var/log)"
log "  $SUBVOL_CACHE (/var/cache)"
log "  $SUBVOL_TMP (/var/tmp)"
log "  $SUBVOL_SPOOL (/var/spool)"
log "  $SUBVOL_LIB (/var/lib)"
log "  $SUBVOL_DOCKER (/var/lib/docker)"
log "  $SUBVOL_LIBVIRT (/var/lib/libvirt)"
log "  $SUBVOL_SNAPSHOTS (/.snapshots)"
log ""
log "Next steps:"
log "  1. Install base system to /mnt"
log "  2. Chroot into /mnt"
log "  3. Install btrfs-progs, grub-zfs-btrfs, initramfs-zfs-btrfs"
log "  4. Run: grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=rustos"
log "  5. Run: grub-mkconfig -o /boot/grub/grub.cfg"
log "  6. Run: dracut --force --regenerate-all"
log "  7. Update /etc/default/grub with: GRUB_CMDLINE_LINUX_DEFAULT=\"root=UUID=$ROOT_UUID rootflags=subvol=$SUBVOL_ROOT ro quiet\""
if [ "$ENCRYPT" = true ]; then
    log "  8. Add rd.luks.name=UUID=<part-uuid>=<crypt-name> to kernel cmdline"
fi

exit 0