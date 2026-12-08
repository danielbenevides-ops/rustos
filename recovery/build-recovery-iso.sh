#!/bin/bash
# RustOS Recovery ISO Builder
# Builds a comprehensive system recovery Live ISO with all repair tools

set -euo pipefail

# Configuration
ISO_NAME="rustos-recovery"
ISO_VERSION="1.0.0"
BUILD_DIR="/tmp/rustos-recovery-build"
OUTPUT_DIR="$(dirname "$0")/iso"
PROFILE_DIR="$(dirname "$0")/profiles"
SCRIPTS_DIR="$(dirname "$0")/scripts"
TOOLS_DIR="$(dirname "$0")/tools"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() { echo -e "${GREEN}[BUILD]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; }
info() { echo -e "${BLUE}[INFO]${NC} $*"; }

# Cleanup on exit
cleanup() {
    log "Cleaning up build directory..."
    sudo rm -rf "$BUILD_DIR"
}
trap cleanup EXIT

# Check dependencies
check_deps() {
    log "Checking build dependencies..."
    local deps=(mkiso xorriso squashfs-tools grub2 grub2-efi dosfstools e2fsprogs btrfs-progs zfsutils-linux testdisk photorec ansible)
    for dep in "${deps[@]}"; do
        if ! command -v "$dep" &>/dev/null; then
            warn "Missing dependency: $dep"
        fi
    done
}

# Create base system
create_base() {
    log "Creating base system..."
    mkdir -p "$BUILD_DIR"/{rootfs,boot/grub,efi/boot,live}

    # Use void-linux base or alpine as minimal base
    # For this example, we'll create a minimal rootfs with busybox + recovery tools
    cat > "$BUILD_DIR/rootfs/etc/os-release" <<EOF
NAME="RustOS Recovery"
VERSION="$ISO_VERSION"
ID=rustos-recovery
PRETTY_NAME="RustOS Recovery Live ISO"
EOF
}

# Install recovery tools
install_recovery_tools() {
    log "Installing recovery tools into rootfs..."

    # Boot repair tools
    cat > "$BUILD_DIR/rootfs/usr/local/bin/boot-repair" <<'BOOTREPAIR'
#!/bin/bash
# Boot Repair Tool - Supports GRUB, systemd-boot, UEFI

set -euo pipefail

TARGET_DISK=""
TARGET_PART=""
BOOT_MODE=""
DRY_RUN=false

usage() {
    cat <<EOF
Usage: boot-repair [OPTIONS]
Options:
  -d, --disk DEVICE       Target disk (e.g., /dev/sda)
  -p, --partition PART    Target partition (e.g., /dev/sda1)
  -m, --mode MODE         Boot mode: grub, systemd-boot, uefi
  -n, --dry-run           Show what would be done
  -h, --help              Show this help
EOF
}

while [[ $# -gt 0 ]]; do
    case $1 in
        -d|--disk) TARGET_DISK="$2"; shift 2 ;;
        -p|--partition) TARGET_PART="$2"; shift 2 ;;
        -m|--mode) BOOT_MODE="$2"; shift 2 ;;
        -n|--dry-run) DRY_RUN=true; shift ;;
        -h|--help) usage; exit 0 ;;
        *) error "Unknown option: $1"; usage; exit 1 ;;
    esac
done

detect_boot_mode() {
    if [[ -d /sys/firmware/efi ]]; then
        echo "uefi"
    else
        echo "bios"
    fi
}

detect_existing_bootloader() {
    if [[ -f /boot/grub/grub.cfg ]] || [[ -f /boot/grub2/grub.cfg ]]; then
        echo "grub"
    elif [[ -f /boot/efi/EFI/systemd/systemd-bootx64.efi ]] || [[ -f /boot/EFI/systemd/systemd-bootx64.efi ]]; then
        echo "systemd-boot"
    elif [[ -d /boot/efi/EFI ]] || [[ -d /boot/EFI ]]; then
        echo "uefi"
    else
        echo "unknown"
    fi
}

repair_grub() {
    local disk="$1"
    local part="$2"
    local mode="$3"

    log "Repairing GRUB on $disk (partition: $part, mode: $mode)"

    if [[ "$mode" == "uefi" ]]; then
        # UEFI GRUB
        local efi_dir="/boot/efi"
        if [[ ! -d "$efi_dir" ]]; then
            mkdir -p "$efi_dir"
            mount "$part" "$efi_dir"
        fi

        if [[ "$DRY_RUN" == "true" ]]; then
            info "Would run: grub-install --target=x86_64-efi --efi-directory=$efi_dir --bootloader-id=rustos --recheck $disk"
            info "Would run: grub-mkconfig -o /boot/grub/grub.cfg"
        else
            grub-install --target=x86_64-efi --efi-directory="$efi_dir" --bootloader-id=rustos --recheck "$disk"
            grub-mkconfig -o /boot/grub/grub.cfg
        fi
    else
        # BIOS GRUB
        if [[ "$DRY_RUN" == "true" ]]; then
            info "Would run: grub-install --target=i386-pc --recheck $disk"
            info "Would run: grub-mkconfig -o /boot/grub/grub.cfg"
        else
            grub-install --target=i386-pc --recheck "$disk"
            grub-mkconfig -o /boot/grub/grub.cfg
        fi
    fi
}

repair_systemd_boot() {
    local part="$1"

    log "Repairing systemd-boot on $part"

    local esp_mount="/boot/efi"
    if [[ ! -d "$esp_mount" ]]; then
        mkdir -p "$esp_mount"
        mount "$part" "$esp_mount"
    fi

    if [[ "$DRY_RUN" == "true" ]]; then
        info "Would run: bootctl --path=$esp_mount install"
        info "Would create loader entries in $esp_mount/loader/entries/"
    else
        bootctl --path="$esp_mount" install

        # Create loader.conf
        cat > "$esp_mount/loader/loader.conf" <<EOF
default rustos
timeout 3
console-mode keep
editor no
EOF

        # Create boot entry
        local kernel=$(ls /boot/vmlinuz-* 2>/dev/null | head -1 | xargs basename)
        local initrd=$(ls /boot/initramfs-* 2>/dev/null | head -1 | xargs basename)

        cat > "$esp_mount/loader/entries/rustos.conf" <<EOF
title RustOS
linux /$kernel
initrd /$initrd
options root=PARTUUID=$(blkid -s PARTUUID -o value "$part") rw quiet
EOF
    fi
}

repair_uefi() {
    local disk="$1"
    local part="$2"

    log "Repairing generic UEFI boot on $disk (partition: $part)"

    local esp_mount="/boot/efi"
    if [[ ! -d "$esp_mount" ]]; then
        mkdir -p "$esp_mount"
        mount "$part" "$esp_mount"
    fi

    # Create fallback UEFI boot entry
    if [[ "$DRY_RUN" == "true" ]]; then
        info "Would create: $esp_mount/EFI/BOOT/BOOTX64.EFI"
        info "Would run: efibootmgr -c -d $disk -p 1 -L 'RustOS' -l '\\EFI\\BOOT\\BOOTX64.EFI'"
    else
        mkdir -p "$esp_mount/EFI/BOOT"
        cp /usr/lib/grub/x86_64-efi/grubx64.efi "$esp_mount/EFI/BOOT/BOOTX64.EFI" 2>/dev/null || \
        cp /usr/lib/systemd/boot/efi/systemd-bootx64.efi "$esp_mount/EFI/BOOT/BOOTX64.EFI" 2>/dev/null || \
        warn "No UEFI bootloader binary found"

        efibootmgr -c -d "$disk" -p 1 -L "RustOS" -l "\\EFI\\BOOT\\BOOTX64.EFI" 2>/dev/null || \
        warn "efibootmgr failed, boot entry may need manual creation"
    fi
}

main() {
    if [[ -z "$TARGET_DISK" ]]; then
        error "Target disk required. Use -d /dev/sdX"
        exit 1
    fi

    if [[ -z "$TARGET_PART" ]]; then
        # Try to find ESP partition
        TARGET_PART=$(lsblk -ln -o NAME,PARTTYPE "$TARGET_DISK" | grep 'c12a7328-f81f-11d2-ba4b-00a0c93ec93b' | head -1 | awk '{print "/dev/"$1}')
        if [[ -z "$TARGET_PART" ]]; then
            TARGET_PART="${TARGET_DISK}1"
        fi
    fi

    if [[ -z "$BOOT_MODE" ]]; then
        BOOT_MODE=$(detect_boot_mode)
        info "Auto-detected boot mode: $BOOT_MODE"
    fi

    local existing=$(detect_existing_bootloader)
    info "Existing bootloader: $existing"

    case "$BOOT_MODE" in
        grub)
            repair_grub "$TARGET_DISK" "$TARGET_PART" "$(detect_boot_mode)"
            ;;
        systemd-boot)
            repair_systemd_boot "$TARGET_PART"
            ;;
        uefi)
            repair_uefi "$TARGET_DISK" "$TARGET_PART"
            ;;
        auto)
            case "$existing" in
                grub) repair_grub "$TARGET_DISK" "$TARGET_PART" "$(detect_boot_mode)" ;;
                systemd-boot) repair_systemd_boot "$TARGET_PART" ;;
                uefi) repair_uefi "$TARGET_DISK" "$TARGET_PART" ;;
                *) repair_grub "$TARGET_DISK" "$TARGET_PART" "$(detect_boot_mode)" ;;
            esac
            ;;
        *)
            error "Unknown boot mode: $BOOT_MODE"
            exit 1
            ;;
    esac

    log "Boot repair completed successfully"
}

main "$@"
BOOTREPAIR
    chmod +x "$BUILD_DIR/rootfs/usr/local/bin/boot-repair"

    # Partition recovery tool
    cat > "$BUILD_DIR/rootfs/usr/local/bin/partition-recovery" <<'PARTRECOVERY'
#!/bin/bash
# Partition Recovery Tool - Wrapper for testdisk/photorec

set -euo pipefail

usage() {
    cat <<EOF
Usage: partition-recovery [COMMAND] [OPTIONS]

Commands:
  analyze DISK          Analyze disk for lost partitions (testdisk)
  recover DISK          Interactive partition recovery (testdisk)
  photorec DISK [DEST]  File recovery with photorec
  list DISK             List current partition table
  backup DISK FILE      Backup partition table to file
  restore DISK FILE     Restore partition table from file

Options:
  -y, --yes             Non-interactive mode (answer yes to all)
  -h, --help            Show this help

Examples:
  partition-recovery analyze /dev/sda
  partition-recovery recover /dev/sda
  partition-recovery photorec /dev/sda /mnt/recovery
  partition-recovery backup /dev/sda /mnt/backup/partitions.bak
EOF
}

CMD="${1:-}"
shift || true

case "$CMD" in
    analyze)
        DISK="${1:-}"
        [[ -z "$DISK" ]] && { echo "Disk required"; exit 1; }
        testdisk "/dev/$DISK" -analyze
        ;;
    recover)
        DISK="${1:-}"
        [[ -z "$DISK" ]] && { echo "Disk required"; exit 1; }
        testdisk "/dev/$DISK"
        ;;
    photorec)
        DISK="${1:-}"
        DEST="${2:-/recovery}"
        [[ -z "$DISK" ]] && { echo "Disk required"; exit 1; }
        mkdir -p "$DEST"
        photorec "/dev/$DISK" /d "$DEST"
        ;;
    list)
        DISK="${1:-}"
        [[ -z "$DISK" ]] && { echo "Disk required"; exit 1; }
        fdisk -l "/dev/$DISK"
        parted "/dev/$DISK" print
        ;;
    backup)
        DISK="${1:-}"
        FILE="${2:-}"
        [[ -z "$DISK" || -z "$FILE" ]] && { echo "Disk and file required"; exit 1; }
        sfdisk -d "/dev/$DISK" > "$FILE"
        log "Partition table backed up to $FILE"
        ;;
    restore)
        DISK="${1:-}"
        FILE="${2:-}"
        [[ -z "$DISK" || -z "$FILE" ]] && { echo "Disk and file required"; exit 1; }
        sfdisk "/dev/$DISK" < "$FILE"
        log "Partition table restored from $FILE"
        ;;
    *)
        usage
        exit 1
        ;;
esac
PARTRECOVERY
    chmod +x "$BUILD_DIR/rootfs/usr/local/bin/partition-recovery"

    # Filesystem repair tool
    cat > "$BUILD_DIR/rootfs/usr/local/bin/fs-repair" <<'FSREPAIR'
#!/bin/bash
# Filesystem Repair Tool - Supports ext2/3/4, btrfs, zfs, xfs, f2fs

set -euo pipefail

usage() {
    cat <<EOF
Usage: fs-repair [OPTIONS] DEVICE

Options:
  -t, --type TYPE       Filesystem type (ext4, btrfs, zfs, xfs, f2fs, auto)
  -f, --force           Force repair (answer yes to all prompts)
  -n, --dry-run         Show what would be done
  -b, --backup          Backup superblock before repair
  -h, --help            Show this help

Examples:
  fs-repair /dev/sda1
  fs-repair -t btrfs /dev/sda2
  fs-repair -f /dev/sda3
  fs-repair -b /dev/sda4
EOF
}

DEVICE=""
FSTYPE="auto"
FORCE=false
DRY_RUN=false
BACKUP=false

while [[ $# -gt 0 ]]; do
    case $1 in
        -t|--type) FSTYPE="$2"; shift 2 ;;
        -f|--force) FORCE=true; shift ;;
        -n|--dry-run) DRY_RUN=true; shift ;;
        -b|--backup) BACKUP=true; shift ;;
        -h|--help) usage; exit 0 ;;
        *) DEVICE="$1"; shift ;;
    esac
done

[[ -z "$DEVICE" ]] && { usage; exit 1; }

detect_fstype() {
    blkid -s TYPE -o value "$DEVICE" 2>/dev/null || echo "unknown"
}

backup_superblock() {
    local device="$1"
    local type="$2"
    local backup_dir="/tmp/fs-backup-$(date +%s)"
    mkdir -p "$backup_dir"

    case "$type" in
        ext*)
            dd if="$device" of="$backup_dir/superblock.img" bs=1k count=2 skip=1 2>/dev/null
            ;;
        btrfs)
            btrfs inspect-internal dump-super "$device" > "$backup_dir/superblock.txt" 2>/dev/null
            ;;
        xfs)
            xfs_db -c "sb 0" -c "p" "$device" > "$backup_dir/superblock.txt" 2>/dev/null
            ;;
    esac
    echo "$backup_dir"
}

repair_ext() {
    local device="$1"
    local force="$2"
    local dry="$3"

    local opts="-y"
    [[ "$force" == "true" ]] && opts="-y"
    [[ "$dry" == "true" ]] && opts="-n"

    log "Running e2fsck on $device"
    e2fsck $opts "$device"
}

repair_btrfs() {
    local device="$1"
    local force="$2"
    local dry="$3"

    log "Running btrfsck on $device"
    if [[ "$dry" == "true" ]]; then
        btrfsck --check "$device"
    else
        btrfsck --repair "$device"
    fi
}

repair_zfs() {
    local device="$1"
    local force="$2"
    local dry="$3"

    # ZFS uses zpool, not individual devices
    local pool=$(zpool list -H -o name | head -1)
    log "Running zpool scrub on $pool"
    if [[ "$dry" == "true" ]]; then
        zpool scrub "$pool"
    else
        zpool scrub -w "$pool"
    fi
    zpool status "$pool"
}

repair_xfs() {
    local device="$1"
    local force="$2"
    local dry="$3"

    log "Running xfs_repair on $device"
    local opts=""
    [[ "$force" == "true" ]] && opts="-L"
    [[ "$dry" == "true" ]] && opts="-n"

    xfs_repair $opts "$device"
}

repair_f2fs() {
    local device="$1"
    local force="$2"
    local dry="$3"

    log "Running fsck.f2fs on $device"
    local opts="-a"
    [[ "$force" == "true" ]] && opts="-f"
    [[ "$dry" == "true" ]] && opts="-n"

    fsck.f2fs $opts "$device"
}

main() {
    local type="$FSTYPE"
    if [[ "$type" == "auto" ]]; then
        type=$(detect_fstype)
        info "Detected filesystem: $type"
    fi

    if [[ "$BACKUP" == "true" ]]; then
        local backup_dir=$(backup_superblock "$DEVICE" "$type")
        log "Superblock backed up to $backup_dir"
    fi

    case "$type" in
        ext2|ext3|ext4)
            repair_ext "$DEVICE" "$FORCE" "$DRY_RUN"
            ;;
        btrfs)
            repair_btrfs "$DEVICE" "$FORCE" "$DRY_RUN"
            ;;
        zfs)
            repair_zfs "$DEVICE" "$FORCE" "$DRY_RUN"
            ;;
        xfs)
            repair_xfs "$DEVICE" "$FORCE" "$DRY_RUN"
            ;;
        f2fs)
            repair_f2fs "$DEVICE" "$FORCE" "$DRY_RUN"
            ;;
        *)
            error "Unsupported filesystem: $type"
            exit 1
            ;;
    esac

    log "Filesystem repair completed"
}

main
FSREPAIR
    chmod +x "$BUILD_DIR/rootfs/usr/local/bin/fs-repair"

    # Password reset tool
    cat > "$BUILD_DIR/rootfs/usr/local/bin/password-reset" <<'PASSRESET'
#!/bin/bash
# Password Reset Tool - Chroot into target system and reset passwords

set -euo pipefail

usage() {
    cat <<EOF
Usage: password-reset [OPTIONS]

Options:
  -d, --device DEVICE    Root partition device (e.g., /dev/sda2)
  -u, --user USER        Username to reset (default: root)
  -p, --password PASS    New password (prompt if not given)
  -m, --mount-point DIR  Custom mount point (default: /mnt/target)
  -h, --help             Show this help

Examples:
  password-reset -d /dev/sda2
  password-reset -d /dev/sda2 -u myuser
  password-reset -d /dev/sda2 -u root -p "newpass123"
EOF
}

DEVICE=""
USER="root"
PASSWORD=""
MOUNT_POINT="/mnt/target"

while [[ $# -gt 0 ]]; do
    case $1 in
        -d|--device) DEVICE="$2"; shift 2 ;;
        -u|--user) USER="$2"; shift 2 ;;
        -p|--password) PASSWORD="$2"; shift 2 ;;
        -m|--mount-point) MOUNT_POINT="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) error "Unknown option: $1"; usage; exit 1 ;;
    esac
done

[[ -z "$DEVICE" ]] && { usage; exit 1; }

if [[ -z "$PASSWORD" ]]; then
    read -s -p "Enter new password for $USER: " PASSWORD
    echo
    read -s -p "Confirm password: " PASS2
    echo
    [[ "$PASSWORD" != "$PASS2" ]] && { error "Passwords do not match"; exit 1; }
fi

log "Mounting $DEVICE to $MOUNT_POINT"
mkdir -p "$MOUNT_POINT"
mount "$DEVICE" "$MOUNT_POINT"

# Mount additional filesystems
for fs in sys proc dev dev/pts run; do
    mount --bind /$fs "$MOUNT_POINT/$fs" 2>/dev/null || true
done

# Detect if EFI partition needs mounting
if [[ -d /sys/firmware/efi ]]; then
    EFI_PART=$(lsblk -ln -o NAME,PARTTYPE "$DEVICE" | grep 'c12a7328-f81f-11d2-ba4b-00a0c93ec93b' | head -1 | awk '{print "/dev/"$1}')
    if [[ -n "$EFI_PART" ]]; then
        mkdir -p "$MOUNT_POINT/boot/efi"
        mount "$EFI_PART" "$MOUNT_POINT/boot/efi"
    fi
fi

log "Chrooting into target system..."
chroot "$MOUNT_POINT" /bin/bash -c "echo '$USER:$PASSWORD' | chpasswd"

log "Password for $USER has been reset"

# Cleanup
for fs in run dev/pts dev proc sys; do
    umount "$MOUNT_POINT/$fs" 2>/dev/null || true
done
umount "$MOUNT_POINT/boot/efi" 2>/dev/null || true
umount "$MOUNT_POINT"

log "Done"
PASSRESET
    chmod +x "$BUILD_DIR/rootfs/usr/local/bin/password-reset"

    # Package database recovery tool (xbps)
    cat > "$BUILD_DIR/rootfs/usr/local/bin/pkgdb-recovery" <<'PKGDBRECOVERY'
#!/bin/bash
# Package Database Recovery Tool - xbps-pkgdb recovery

set -euo pipefail

usage() {
    cat <<EOF
Usage: pkgdb-recovery [COMMAND] [OPTIONS]

Commands:
  check                 Check package database integrity
  repair                Repair package database
  rebuild               Rebuild package database from installed packages
  verify                Verify all installed packages
  backup [DIR]          Backup package database
  restore DIR           Restore package database from backup
  list-broken           List packages with missing files
  fix-permissions       Fix package file permissions

Options:
  -r, --root DIR        Target root directory (default: /)
  -f, --force           Force operations
  -h, --help            Show this help
EOF
}

CMD="${1:-}"
shift || true

ROOT="/"
FORCE=false

while [[ $# -gt 0 ]]; do
    case $1 in
        -r|--root) ROOT="$2"; shift 2 ;;
        -f|--force) FORCE=true; shift ;;
        -h|--help) usage; exit 0 ;;
        *) break ;;
    esac
done

XBPS_CMD="xbps-pkgdb"
[[ "$ROOT" != "/" ]] && XBPS_CMD="$XBPS_CMD -r $ROOT"
[[ "$FORCE" == "true" ]] && XBPS_CMD="$XBPS_CMD -f"

case "$CMD" in
    check)
        log "Checking package database integrity..."
        $XBPS_CMD -a
        ;;
    repair)
        log "Repairing package database..."
        $XBPS_CMD -f
        ;;
    rebuild)
        log "Rebuilding package database..."
        $XBPS_CMD -F
        ;;
    verify)
        log "Verifying installed packages..."
        xbps-verify $([[ "$ROOT" != "/" ]] && echo "-r $ROOT") $([[ "$FORCE" == "true" ]] && echo "-f")
        ;;
    backup)
        DEST="${1:-/var/backups/xbps}"
        mkdir -p "$DEST"
        log "Backing up package database to $DEST"
        cp -a "$ROOT/var/db/xbps" "$DEST/xbps-$(date +%Y%m%d-%H%M%S)"
        ;;
    restore)
        SRC="${1:-}"
        [[ -z "$SRC" ]] && { error "Source directory required"; exit 1; }
        log "Restoring package database from $SRC"
        rm -rf "$ROOT/var/db/xbps"
        cp -a "$SRC" "$ROOT/var/db/xbps"
        ;;
    list-broken)
        log "Listing broken packages..."
        xbps-verify $([[ "$ROOT" != "/" ]] && echo "-r $ROOT") | grep -E "(missing|corrupted)" || true
        ;;
    fix-permissions)
        log "Fixing package file permissions..."
        xbps-pkgdb $([[ "$ROOT" != "/" ]] && echo "-r $ROOT") -p
        ;;
    *)
        usage
        exit 1
        ;;
esac
PKGDBRECOVERY
    chmod +x "$BUILD_DIR/rootfs/usr/local/bin/pkgdb-recovery"

    # Config backup/restore tool
    cat > "$BUILD_DIR/rootfs/usr/local/bin/config-backup" <<'CONFIGBACKUP'
#!/bin/bash
# Config Backup/Restore Tool - etckeeper + timeshift integration

set -euo pipefail

usage() {
    cat <<EOF
Usage: config-backup [COMMAND] [OPTIONS]

Commands:
  backup [DEST]         Backup /etc and system configs
  restore SRC           Restore configs from backup
  list                  List available backups
  diff [BACKUP]         Show diff between current and backup
  etckeeper-init        Initialize etckeeper in /etc
  etckeeper-commit MSG  Commit /etc changes
  etckeeper-log         Show etckeeper log
  timeshift-create      Create timeshift snapshot
  timeshift-list        List timeshift snapshots
  timeshift-restore ID  Restore timeshift snapshot

Options:
  -t, --target DIR      Target system root (default: /)
  -c, --compress        Compress backup (tar.gz)
  -e, --exclude PATTERN Exclude pattern
  -h, --help            Show this help
EOF
}

CMD="${1:-}"
shift || true

TARGET="/"
COMPRESS=false
EXCLUDE=""

while [[ $# -gt 0 ]]; do
    case $1 in
        -t|--target) TARGET="$2"; shift 2 ;;
        -c|--compress) COMPRESS=true; shift ;;
        -e|--exclude) EXCLUDE="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) break ;;
    esac
done

ETC_DIR="$TARGET/etc"
BACKUP_DIR="/var/backups/config"

mkdir -p "$BACKUP_DIR"

backup_configs() {
    local dest="${1:-$BACKUP_DIR/config-$(date +%Y%m%d-%H%M%S)}"
    local excludes="--exclude='*.log' --exclude='*.cache' --exclude='*.tmp' --exclude='mtab' --exclude='resolv.conf'"

    [[ -n "$EXCLUDE" ]] && excludes="$excludes --exclude='$EXCLUDE'"

    if [[ "$COMPRESS" == "true" ]]; then
        tar $excludes -czf "$dest.tar.gz" -C "$TARGET" etc
        log "Config backup created: $dest.tar.gz"
    else
        rsync -a $excludes "$ETC_DIR/" "$dest/"
        log "Config backup created: $dest"
    fi
}

restore_configs() {
    local src="$1"
    [[ -z "$src" ]] && { error "Source required"; exit 1; }

    if [[ -f "$src.tar.gz" ]] || [[ -f "$src.tgz" ]]; then
        tar -xzf "$src.tar.gz" -C "$TARGET" 2>/dev/null || tar -xzf "$src.tgz" -C "$TARGET"
    elif [[ -d "$src" ]]; then
        rsync -a "$src/" "$ETC_DIR/"
    else
        error "Backup not found: $src"
        exit 1
    fi
    log "Configs restored from $src"
}

case "$CMD" in
    backup)
        backup_configs "$1"
        ;;
    restore)
        restore_configs "$1"
        ;;
    list)
        ls -la "$BACKUP_DIR"
        ;;
    diff)
        BACKUP="${1:-$(ls -t $BACKUP_DIR/config-* 2>/dev/null | head -1)}"
        [[ -z "$BACKUP" ]] && { error "No backup found"; exit 1; }
        diff -ur "$BACKUP" "$ETC_DIR" | head -200
        ;;
    etckeeper-init)
        cd "$ETC_DIR" && etckeeper init && etckeeper commit "Initial commit"
        ;;
    etckeeper-commit)
        MSG="${1:-"Automated commit $(date)"}"
        cd "$ETC_DIR" && etckeeper commit "$MSG"
        ;;
    etckeeper-log)
        cd "$ETC_DIR" && etckeeper vcs log --oneline -20
        ;;
    timeshift-create)
        timeshift --create --comments "Recovery ISO snapshot" --tags D
        ;;
    timeshift-list)
        timeshift --list
        ;;
    timeshift-restore)
        ID="${1:-}"
        [[ -z "$ID" ]] && { error "Snapshot ID required"; exit 1; }
        timeshift --restore --snapshot "$ID"
        ;;
    *)
        usage
        exit 1
        ;;
esac
CONFIGBACKUP
    chmod +x "$BUILD_DIR/rootfs/usr/local/bin/config-backup"

    # Disaster recovery tool
    cat > "$BUILD_DIR/rootfs/usr/local/bin/disaster-recovery" <<'DISASTER'
#!/bin/bash
# Disaster Recovery Tool - Bare metal restore

set -euo pipefail

usage() {
    cat <<EOF
Usage: disaster-recovery [COMMAND] [OPTIONS]

Commands:
  create-image SOURCE DEST    Create system image (SOURCE=root device, DEST=image file)
  restore-image IMAGE DEST    Restore system image to DEST device
  clone-disk SRC DST          Clone disk SRC to DST
  verify-image IMAGE          Verify image integrity
  list-images                 List available images
  mount-image IMAGE DIR       Mount image for inspection

Options:
  -c, --compress              Compress image (zstd)
  -e, --exclude PATTERN       Exclude pattern (for create-image)
  -b, --block-size SIZE       Block size for dd (default: 4M)
  -h, --help                  Show this help

Examples:
  disaster-recovery create-image /dev/sda /mnt/backup/system.img
  disaster-recovery restore-image /mnt/backup/system.img /dev/sda
  disaster-recovery clone-disk /dev/sda /dev/sdb
EOF
}

CMD="${1:-}"
shift || true

COMPRESS=false
EXCLUDE=""
BLOCK_SIZE="4M"

while [[ $# -gt 0 ]]; do
    case $1 in
        -c|--compress) COMPRESS=true; shift ;;
        -e|--exclude) EXCLUDE="$2"; shift 2 ;;
        -b|--block-size) BLOCK_SIZE="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) break ;;
    esac
done

create_image() {
    local source="$1"
    local dest="$2"
    [[ -z "$source" || -z "$dest" ]] && { error "Source and dest required"; exit 1; }

    log "Creating image of $source -> $dest"

    local cmd="dd if=$source of=$dest bs=$BLOCK_SIZE status=progress conv=sync,noerror"
    if [[ "$COMPRESS" == "true" ]]; then
        cmd="$cmd | zstd -T0 > $dest.zst"
        eval $cmd
    else
        eval $cmd
    fi

    sync
    log "Image created successfully"
}

restore_image() {
    local image="$1"
    local dest="$2"
    [[ -z "$image" || -z "$dest" ]] && { error "Image and dest required"; exit 1; }

    log "Restoring $image -> $dest"

    if [[ "$image" == *.zst ]]; then
        zstd -d -c "$image" | dd of="$dest" bs=$BLOCK_SIZE status=progress conv=sync,noerror
    else
        dd if="$image" of="$dest" bs=$BLOCK_SIZE status=progress conv=sync,noerror
    fi

    sync
    log "Image restored successfully"
}

clone_disk() {
    local src="$1"
    local dst="$2"
    [[ -z "$src" || -z "$dst" ]] && { error "Source and dest required"; exit 1; }

    warn "This will DESTROY all data on $dst"
    read -p "Continue? (yes/no): " confirm
    [[ "$confirm" != "yes" ]] && { log "Aborted"; exit 1; }

    log "Cloning $src -> $dst"
    dd if="$src" of="$dst" bs=$BLOCK_SIZE status=progress conv=sync,noerror
    sync
    log "Disk cloned successfully"
}

verify_image() {
    local image="$1"
    [[ -z "$image" ]] && { error "Image required"; exit 1; }

    log "Verifying $image"
    if [[ "$image" == *.zst ]]; then
        zstd -t "$image"
    else
        # Basic check
        file "$image"
        ls -lh "$image"
    fi
}

case "$CMD" in
    create-image)
        create_image "$1" "$2"
        ;;
    restore-image)
        restore_image "$1" "$2"
        ;;
    clone-disk)
        clone_disk "$1" "$2"
        ;;
    verify-image)
        verify_image "$1"
        ;;
    list-images)
        ls -lh /var/backups/images/ 2>/dev/null || echo "No images directory"
        ;;
    mount-image)
        IMAGE="$1"
        DIR="$2"
        [[ -z "$IMAGE" || -z "$DIR" ]] && { error "Image and dir required"; exit 1; }
        mkdir -p "$DIR"
        if [[ "$IMAGE" == *.zst ]]; then
            error "Cannot mount compressed image directly. Decompress first."
        else
            mount -o loop,ro "$IMAGE" "$DIR"
            log "Image mounted at $DIR"
        fi
        ;;
    *)
        usage
        exit 1
        ;;
esac
DISASTER
    chmod +x "$BUILD_DIR/rootfs/usr/local/bin/disaster-recovery"

    # Network boot setup tool
    cat > "$BUILD_DIR/rootfs/usr/local/bin/netboot-setup" <<'NETBOOT'
#!/bin/bash
# Network Boot Setup Tool - PXE, iPXE, netboot.xyz

set -euo pipefail

usage() {
    cat <<EOF
Usage: netboot-setup [COMMAND] [OPTIONS]

Commands:
  pxe-install             Install and configure PXE server (dnsmasq + tftp)
  ipxe-build              Build custom iPXE binaries
  netboot-xyz             Download and setup netboot.xyz
  create-menu             Create custom boot menu
  serve ISO               Serve ISO over HTTP for netboot
  client-config MAC IP    Generate client-specific config

Options:
  -i, --interface IFACE   Network interface (default: auto)
  -d, --dir DIR           TFTP/HTTP root directory (default: /srv/netboot)
  -g, --gateway IP        Gateway IP
  -n, --nameserver IP     DNS server
  -h, --help              Show this help
EOF
}

CMD="${1:-}"
shift || true

INTERFACE=""
NETBOOT_DIR="/srv/netboot"
GATEWAY=""
NAMESERVER=""

while [[ $# -gt 0 ]]; do
    case $1 in
        -i|--interface) INTERFACE="$2"; shift 2 ;;
        -d|--dir) NETBOOT_DIR="$2"; shift 2 ;;
        -g|--gateway) GATEWAY="$2"; shift 2 ;;
        -n|--nameserver) NAMESERVER="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) break ;;
    esac
done

setup_pxe() {
    log "Setting up PXE server..."

    mkdir -p "$NETBOOT_DIR"/{tftp,http,pxelinux.cfg}

    # Install dnsmasq if needed
    if ! command -v dnsmasq &>/dev/null; then
        warn "dnsmasq not installed. Install it first."
        return 1
    fi

    # Configure dnsmasq
    cat > /etc/dnsmasq.d/pxe.conf <<EOF
interface=${INTERFACE:-$(ip route | grep default | awk '{print $5}' | head -1)}
port=0
dhcp-range=192.168.1.100,192.168.1.200,12h
dhcp-boot=pxelinux.0
enable-tftp
tftp-root=$NETBOOT_DIR/tftp
pxe-service=x86PC,"Boot from network",pxelinux
pxe-service=BC_EFI,"Boot from network (UEFI)",bootx64.efi
pxe-service=XSCALE_EFI,"Boot from network (UEFI)",bootx64.efi
EOF

    # Copy pxelinux files
    cp /usr/share/syslinux/pxelinux.0 "$NETBOOT_DIR/tftp/" 2>/dev/null || true
    cp /usr/share/syslinux/menu.c32 "$NETBOOT_DIR/tftp/" 2>/dev/null || true
    cp /usr/share/syslinux/libutil.c32 "$NETBOOT_DIR/tftp/" 2>/dev/null || true
    cp /usr/share/syslinux/libcom32.c32 "$NETBOOT_DIR/tftp/" 2>/dev/null || true
    cp /usr/share/syslinux/vesamenu.c32 "$NETBOOT_DIR/tftp/" 2>/dev/null || true

    # Copy UEFI bootloaders
    cp /usr/lib/grub/x86_64-efi-signed/grubnetx64.efi.signed "$NETBOOT_DIR/tftp/bootx64.efi" 2>/dev/null || \
    cp /usr/lib/grub/x86_64-efi/grubx64.efi "$NETBOOT_DIR/tftp/bootx64.efi" 2>/dev/null || true

    # Create default menu
    create_pxe_menu

    systemctl restart dnsmasq
    log "PXE server configured. TFTP root: $NETBOOT_DIR/tftp"
}

create_pxe_menu() {
    cat > "$NETBOOT_DIR/tftp/pxelinux.cfg/default" <<EOF
DEFAULT menu.c32
PROMPT 0
TIMEOUT 300
ONTIMEOUT local

MENU TITLE RustOS Network Boot Menu
MENU BACKGROUND splash.png

LABEL local
    MENU LABEL Boot from local disk
    MENU DEFAULT
    LOCALBOOT 0

LABEL rustos-recovery
    MENU LABEL RustOS Recovery Live ISO
    KERNEL rustos-recovery/vmlinuz
    INITRD rustos-recovery/initramfs.img
    APPEND root=live:CDLABEL=RustOS-Recovery rd.live.image quiet

LABEL memtest
    MENU LABEL Memtest86+
    KERNEL memtest86+/memtest.bin

LABEL hdt
    MENU LABEL Hardware Detection Tool (HDT)
    KERNEL hdt.c32

MENU SEPARATOR

LABEL netboot-xyz
    MENU LABEL netboot.xyz (Network Installer)
    KERNEL netboot.xyz.kpxe

MENU SEPARATOR

LABEL shell
    MENU LABEL iPXE Shell
    KERNEL ipxe/shell.kpxe
EOF
}

build_ipxe() {
    log "Building iPXE..."

    local build_dir="/tmp/ipxe-build"
    git clone https://github.com/ipxe/ipxe.git "$build_dir" 2>/dev/null || true
    cd "$build_dir/src"

    # Build for different targets
    make bin/undionly.kpxe EMBED=../../scripts/ipxe-embed.ipxe 2>/dev/null || true
    make bin-x86_64-efi/ipxe.efi EMBED=../../scripts/ipxe-embed.ipxe 2>/dev/null || true
    make bin-x86_64-efi/snponly.efi EMBED=../../scripts/ipxe-embed.ipxe 2>/dev/null || true

    mkdir -p "$NETBOOT_DIR/tftp/ipxe"
    cp bin/undionly.kpxe "$NETBOOT_DIR/tftp/ipxe/"
    cp bin-x86_64-efi/ipxe.efi "$NETBOOT_DIR/tftp/ipxe/"
    cp bin-x86_64-efi/snponly.efi "$NETBOOT_DIR/tftp/ipxe/"

    log "iPXE binaries built and copied to $NETBOOT_DIR/tftp/ipxe/"
}

setup_netboot_xyz() {
    log "Setting up netboot.xyz..."

    mkdir -p "$NETBOOT_DIR/tftp/netboot.xyz"
    cd "$NETBOOT_DIR/tftp/netboot.xyz"

    # Download latest netboot.xyz
    wget -q https://boot.netboot.xyz/ipxe/netboot.xyz.kpxe -O netboot.xyz.kpxe
    wget -q https://boot.netboot.xyz/ipxe/netboot.xyz.efi -O netboot.xyz.efi

    # Add to PXE menu
    cat >> "$NETBOOT_DIR/tftp/pxelinux.cfg/default" <<EOF

LABEL netboot-xyz-menu
    MENU LABEL netboot.xyz (Full Menu)
    KERNEL netboot.xyz/netboot.xyz.kpxe
EOF

    log "netboot.xyz installed"
}

serve_iso() {
    local iso="$1"
    [[ -z "$iso" ]] && { error "ISO path required"; exit 1; }

    log "Serving $iso over HTTP on port 8000..."

    local iso_name=$(basename "$iso")
    ln -sf "$iso" "$NETBOOT_DIR/http/$iso_name"

    cd "$NETBOOT_DIR/http"
    python3 -m http.server 8000
}

client_config() {
    local mac="$1"
    local ip="$2"
    [[ -z "$mac" || -z "$ip" ]] && { error "MAC and IP required"; exit 1; }

    cat > "$NETBOOT_DIR/tftp/pxelinux.cfg/01-$(echo $mac | tr ':' '-')" <<EOF
DEFAULT rustos-recovery
TIMEOUT 0

LABEL rustos-recovery
    KERNEL rustos-recovery/vmlinuz
    INITRD rustos-recovery/initramfs.img
    APPEND ip=$ip::$(echo $GATEWAY | cut -d. -f1-3).1:255.255.255.0::eth0:off root=live:http://$(echo $GATEWAY | cut -d. -f1-3).1:8000/rustos-recovery.iso rd.live.image quiet
EOF

    log "Client config created for $mac ($ip)"
}

case "$CMD" in
    pxe-install)
        setup_pxe
        ;;
    ipxe-build)
        build_ipxe
        ;;
    netboot-xyz)
        setup_netboot_xyz
        ;;
    create-menu)
        create_pxe_menu
        ;;
    serve)
        serve_iso "$1"
        ;;
    client-config)
        client_config "$1" "$2"
        ;;
    *)
        usage
        exit 1
        ;;
esac
NETBOOT
    chmod +x "$BUILD_DIR/rootfs/usr/local/bin/netboot-setup"

    # Automated recovery script runner
    cat > "$BUILD_DIR/rootfs/usr/local/bin/auto-recovery" <<'AUTORECOVERY'
#!/bin/bash
# Automated Recovery Script Runner - Ansible + Shell

set -euo pipefail

usage() {
    cat <<EOF
Usage: auto-recovery [COMMAND] [OPTIONS]

Commands:
  run PLAYBOOK            Run Ansible playbook
  shell SCRIPT            Run shell script
  list                    List available playbooks/scripts
  create NAME             Create new playbook template
  inventory               Generate dynamic inventory
  test                    Test playbook syntax

Options:
  -i, --inventory FILE    Inventory file
  -e, --extra-vars VARS   Extra variables (key=value,key=value)
  -t, --tags TAGS         Run only tagged tasks
  -s, --skip-tags TAGS    Skip tagged tasks
  -v, --verbose           Verbose output
  -c, --check             Dry run (check mode)
  -h, --help              Show this help
EOF
}

CMD="${1:-}"
shift || true

ANSIBLE_DIR="/etc/recovery/ansible"
SCRIPTS_DIR="/etc/recovery/scripts"
INVENTORY=""
EXTRA_VARS=""
TAGS=""
SKIP_TAGS=""
VERBOSE=false
CHECK=false

while [[ $# -gt 0 ]]; do
    case $1 in
        -i|--inventory) INVENTORY="$2"; shift 2 ;;
        -e|--extra-vars) EXTRA_VARS="$2"; shift 2 ;;
        -t|--tags) TAGS="$2"; shift 2 ;;
        -s|--skip-tags) SKIP_TAGS="$2"; shift 2 ;;
        -v|--verbose) VERBOSE=true; shift ;;
        -c|--check) CHECK=true; shift ;;
        -h|--help) usage; exit 0 ;;
        *) break ;;
    esac
done

mkdir -p "$ANSIBLE_DIR" "$SCRIPTS_DIR"

run_playbook() {
    local playbook="$1"
    [[ -z "$playbook" ]] && { error "Playbook required"; exit 1; }

    local cmd="ansible-playbook"
    [[ -n "$INVENTORY" ]] && cmd="$cmd -i $INVENTORY"
    [[ -n "$EXTRA_VARS" ]] && cmd="$cmd -e \"$EXTRA_VARS\""
    [[ -n "$TAGS" ]] && cmd="$cmd --tags $TAGS"
    [[ -n "$SKIP_TAGS" ]] && cmd="$cmd --skip-tags $SKIP_TAGS"
    [[ "$VERBOSE" == "true" ]] && cmd="$cmd -v"
    [[ "$CHECK" == "true" ]] && cmd="$cmd --check"

    cmd="$cmd $ANSIBLE_DIR/$playbook"

    log "Running: $cmd"
    eval $cmd
}

run_shell() {
    local script="$1"
    [[ -z "$script" ]] && { error "Script required"; exit 1; }

    log "Running shell script: $script"
    bash "$SCRIPTS_DIR/$script"
}

list_resources() {
    echo "=== Ansible Playbooks ==="
    ls -1 "$ANSIBLE_DIR"/*.yml 2>/dev/null | sed 's/.*\///' || echo "  (none)"

    echo ""
    echo "=== Shell Scripts ==="
    ls -1 "$SCRIPTS_DIR"/*.sh 2>/dev/null | sed 's/.*\///' || echo "  (none)"
}

create_playbook() {
    local name="$1"
    [[ -z "$name" ]] && { error "Name required"; exit 1; }

    cat > "$ANSIBLE_DIR/$name.yml" <<EOF
---
- name: $name Recovery Playbook
  hosts: all
  become: yes
  vars:
    recovery_target: "/mnt/target"
    backup_dir: "/mnt/backup"

  tasks:
    - name: Check target system
      stat:
        path: "{{ recovery_target }}/etc/os-release"
      register: target_os

    - name: Display target OS info
      debug:
        msg: "Target OS: {{ target_os.stat.exists | ternary('Found', 'Not found') }}"

    # Add your recovery tasks here
    # Example:
    # - name: Repair bootloader
    #   command: boot-repair --disk /dev/sda --mode auto

    # - name: Check filesystems
    #   command: fs-repair --type auto /dev/sda2

    # - name: Reset root password
    #   command: password-reset --device /dev/sda2 --user root --password "{{ new_root_password }}"

    - name: Create recovery report
      copy:
        dest: "{{ backup_dir }}/recovery-report-{{ ansible_date_time.iso8601 }}.txt"
        content: |
          Recovery completed at {{ ansible_date_time.iso8601 }}
          Host: {{ inventory_hostname }}
          Playbook: $name
EOF

    log "Created playbook: $ANSIBLE_DIR/$name.yml"
}

generate_inventory() {
    cat > "$ANSIBLE_DIR/inventory.yml" <<EOF
all:
  hosts:
    localhost:
      ansible_connection: local
      ansible_user: root
  children:
    recovery_targets:
      hosts:
        target1:
          ansible_host: 192.168.1.100
          ansible_user: root
          target_disk: /dev/sda
          target_root_partition: /dev/sda2
          target_efi_partition: /dev/sda1
EOF

    log "Generated inventory: $ANSIBLE_DIR/inventory.yml"
}

test_playbook() {
    local playbook="$1"
    [[ -z "$playbook" ]] && { error "Playbook required"; exit 1; }

    ansible-playbook --syntax-check "$ANSIBLE_DIR/$playbook"
    ansible-lint "$ANSIBLE_DIR/$playbook" 2>/dev/null || true
}

case "$CMD" in
    run)
        run_playbook "$1"
        ;;
    shell)
        run_shell "$1"
        ;;
    list)
        list_resources
        ;;
    create)
        create_playbook "$1"
        ;;
    inventory)
        generate_inventory
        ;;
    test)
        test_playbook "$1"
        ;;
    *)
        usage
        exit 1
        ;;
esac
AUTORECOVERY
    chmod +x "$BUILD_DIR/rootfs/usr/local/bin/auto-recovery"

    # Main recovery menu
    cat > "$BUILD_DIR/rootfs/usr/local/bin/recovery-menu" <<'MENU'
#!/bin/bash
# RustOS Recovery Main Menu

set -euo pipefail

show_menu() {
    clear
    cat <<EOF
╔══════════════════════════════════════════════════════════════════════════════╗
║                    RustOS Recovery Live ISO v$ISO_VERSION                         ║
║                     Comprehensive System Recovery Toolkit                    ║
╠══════════════════════════════════════════════════════════════════════════════╣
║                                                                            ║
║  1)  Boot Repair          - GRUB, systemd-boot, UEFI bootloader repair    ║
║  2)  Partition Recovery   - testdisk/photorec partition & file recovery    ║
║  3)  Filesystem Repair    - ext4, btrfs, zfs, xfs, f2fs repair             ║
║  4)  Password Reset       - Chroot + passwd for any user                   ║
║  5)  Package DB Recovery  - xbps-pkgdb check/repair/rebuild                ║
║  6)  Config Backup/Restore- etckeeper + timeshift integration              ║
║  7)  Disaster Recovery    - Bare metal restore, disk imaging/cloning       ║
║  8)  Network Boot Setup   - PXE, iPXE, netboot.xyz configuration           ║
║  9)  Automated Recovery   - Ansible playbooks + shell scripts              ║
║  10) Hardware Info        - Show system hardware details                   ║
║  11) Disk Tools           - fdisk, parted, lsblk, smartctl                 ║
║  12) Network Tools        - ip, ss, ping, nmap, tcpdump                    ║
║  13) Shell                - Drop to root shell                             ║
║  14) Reboot               - Reboot system                                  ║
║  15) Poweroff             - Power off system                               ║
║                                                                            ║
╠══════════════════════════════════════════════════════════════════════════════╣
║  Quick Commands:                                                           ║
║  boot-repair, partition-recovery, fs-repair, password-reset,              ║
║  pkgdb-recovery, config-backup, disaster-recovery, netboot-setup,         ║
║  auto-recovery                                                             ║
╚══════════════════════════════════════════════════════════════════════════════╝
EOF
}

show_hardware() {
    echo "=== System Information ==="
    echo "Hostname: $(hostname)"
    echo "Kernel: $(uname -r)"
    echo "Architecture: $(uname -m)"
    echo ""
    echo "=== CPU ==="
    lscpu | grep -E "Model name|CPU\(s\)|Thread|Core|Socket"
    echo ""
    echo "=== Memory ==="
    free -h
    echo ""
    echo "=== Disks ==="
    lsblk -o NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL
    echo ""
    echo "=== Network ==="
    ip -brief addr show
    echo ""
    read -p "Press Enter to continue..."
}

show_disk_tools() {
    echo "=== Disk Tools ==="
    echo "1) fdisk -l"
    echo "2) parted -l"
    echo "3) lsblk -f"
    echo "4) smartctl -a /dev/sda"
    echo "5) fdisk /dev/sda (interactive)"
    echo "6) parted /dev/sda (interactive)"
    echo "7) cfdisk /dev/sda (interactive)"
    echo "8) Back to main menu"
    read -p "Select: " choice
    case $choice in
        1) fdisk -l ;;
        2) parted -l ;;
        3) lsblk -f ;;
        4) smartctl -a /dev/sda ;;
        5) fdisk /dev/sda ;;
        6) parted /dev/sda ;;
        7) cfdisk /dev/sda ;;
        *) return ;;
    esac
    read -p "Press Enter to continue..."
}

show_network_tools() {
    echo "=== Network Tools ==="
    echo "1) ip addr show"
    echo "2) ip route show"
    echo "3) ss -tuln"
    echo "4) ping 8.8.8.8"
    echo "5) nmap -sn 192.168.1.0/24"
    echo "6) tcpdump -i any -n"
    echo "7) nmcli device show"
    echo "8) Back to main menu"
    read -p "Select: " choice
    case $choice in
        1) ip addr show ;;
        2) ip route show ;;
        3) ss -tuln ;;
        4) ping -c 4 8.8.8.8 ;;
        5) nmap -sn 192.168.1.0/24 ;;
        6) timeout 10 tcpdump -i any -n ;;
        7) nmcli device show ;;
        *) return ;;
    esac
    read -p "Press Enter to continue..."
}

main() {
    while true; do
        show_menu
        read -p "Select option [1-15]: " choice
        case $choice in
            1) boot-repair ;;
            2) partition-recovery ;;
            3) fs-repair ;;
            4) password-reset ;;
            5) pkgdb-recovery ;;
            6) config-backup ;;
            7) disaster-recovery ;;
            8) netboot-setup ;;
            9) auto-recovery ;;
            10) show_hardware ;;
            11) show_disk_tools ;;
            12) show_network_tools ;;
            13) bash ;;
            14) reboot ;;
            15) poweroff ;;
            *) echo "Invalid option" ;;
        esac
    done
}

main
MENU
    chmod +x "$BUILD_DIR/rootfs/usr/local/bin/recovery-menu"

    # Set up auto-login to recovery menu
    mkdir -p "$BUILD_DIR/rootfs/etc/profile.d"
    cat > "$BUILD_DIR/rootfs/etc/profile.d/recovery-menu.sh" <<'EOF'
# Auto-start recovery menu on tty1
if [[ -z "$DISPLAY" ]] && [[ $(tty) == /dev/tty1 ]] && [[ -z "$RECOVERY_MENU_STARTED" ]]; then
    export RECOVERY_MENU_STARTED=1
    exec /usr/local/bin/recovery-menu
fi
EOF
}

# Create initramfs
create_initramfs() {
    log "Creating initramfs..."

    mkdir -p "$BUILD_DIR/initramfs"/{bin,sbin,etc,lib,lib64,dev,proc,sys,run,tmp,var,root,home,mnt,media,opt,srv,usr/bin,usr/sbin,usr/lib,usr/lib64}

    # Copy busybox if available, otherwise use system binaries
    if command -v busybox &>/dev/null; then
        cp $(which busybox) "$BUILD_DIR/initramfs/bin/"
        for cmd in sh mount umount mkdir rm cp mv ln ls cat echo grep find tar gzip gunzip dd; do
            ln -sf busybox "$BUILD_DIR/initramfs/bin/$cmd"
        done
    fi

    # Copy essential binaries
    for bin in mount umount blkid lsblk fdisk parted mkfs.ext4 mkfs.btrfs mkfs.xfs mkfs.f2fs e2fsck btrfsck xfs_repair fsck.f2fs zfs zpool grub-install grub-mkconfig bootctl efibootmgr testdisk photorec chroot passwd xbps-pkgdb xbps-verify etckeeper timeshift rsync tar gzip zstd dd ansible-playbook python3; do
        if command -v "$bin" &>/dev/null; then
            cp $(which "$bin") "$BUILD_DIR/initramfs/usr/bin/" 2>/dev/null || true
        fi
    done

    # Copy libraries
    for bin in "$BUILD_DIR/initramfs/usr/bin/"*; do
        ldd "$bin" 2>/dev/null | grep -o '/lib[^ ]*' | sort -u | while read lib; do
            cp -L "$lib" "$BUILD_DIR/initramfs/lib/" 2>/dev/null || true
            cp -L "$lib" "$BUILD_DIR/initramfs/lib64/" 2>/dev/null || true
        done
    done

    # Create init script
    cat > "$BUILD_DIR/initramfs/init" <<'INIT'
#!/bin/busybox sh
# RustOS Recovery Initramfs Init Script

mount -t proc none /proc
mount -t sysfs none /sys
mount -t devtmpfs none /dev
mkdir -p /run /tmp /mnt /media

# Find and mount the live ISO
for dev in /dev/sr0 /dev/sr1 /dev/sd* /dev/nvme*; do
    if blkid -L "RustOS-Recovery" "$dev" 2>/dev/null; then
        mkdir -p /live
        mount -o ro "$dev" /live
        break
    fi
done

# If not found by label, try to find squashfs
if [[ ! -f /live/live/filesystem.squashfs ]]; then
    for dev in /dev/sr0 /dev/sr1 /dev/sd* /dev/nvme*; do
        mkdir -p /tmp/mnt
        mount -o ro "$dev" /tmp/mnt 2>/dev/null && \
        find /tmp/mnt -name "filesystem.squashfs" -exec ln -sf {} /live/live/filesystem.squashfs \; && \
        break
        umount /tmp/mnt 2>/dev/null || true
    done
fi

# Mount squashfs
if [[ -f /live/live/filesystem.squashfs ]]; then
    mkdir -p /sysroot
    mount -o loop,ro /live/live/filesystem.squashfs /sysroot
else
    echo "ERROR: Could not find live filesystem"
    exec sh
fi

# Switch root
mount --move /dev /sysroot/dev
mount --move /proc /sysroot/proc
mount --move /sys /sysroot/sys
mount --move /run /sysroot/run

exec switch_root /sysroot /sbin/init
INIT
    chmod +x "$BUILD_DIR/initramfs/init"

    # Create initramfs
    cd "$BUILD_DIR/initramfs"
    find . | cpio -o -H newc | zstd -T0 > "$BUILD_DIR/rootfs/boot/initramfs.img"
}

# Create squashfs
create_squashfs() {
    log "Creating squashfs filesystem..."
    mksquashfs "$BUILD_DIR/rootfs" "$BUILD_DIR/live/filesystem.squashfs" -comp zstd -Xcompression-level 19 -b 1M -noappend
}

# Create GRUB config
create_grub_config() {
    log "Creating GRUB configuration..."

    mkdir -p "$BUILD_DIR/rootfs/boot/grub"

    cat > "$BUILD_DIR/rootfs/boot/grub/grub.cfg" <<EOF
set timeout=10
set default=0

menuentry "RustOS Recovery Live" {
    linux /live/vmlinuz root=live:CDLABEL=RustOS-Recovery rd.live.image quiet loglevel=3
    initrd /live/initramfs.img
}

menuentry "RustOS Recovery Live (Toram)" {
    linux /live/vmlinuz root=live:CDLABEL=RustOS-Recovery rd.live.image toram quiet loglevel=3
    initrd /live/initramfs.img
}

menuentry "RustOS Recovery Live (Debug)" {
    linux /live/vmlinuz root=live:CDLABEL=RustOS-Recovery rd.live.image debug loglevel=7
    initrd /live/initramfs.img
}

menuentry "Memory Test (Memtest86+)" {
    linux16 /live/memtest86+/memtest.bin
}

submenu "Advanced Options" {
    menuentry "RustOS Recovery (Rescue Shell)" {
        linux /live/vmlinuz root=live:CDLABEL=RustOS-Recovery rd.live.image rd.break=pre-mount quiet
        initrd /live/initramfs.img
    }

    menuentry "RustOS Recovery (Emergency Shell)" {
        linux /live/vmlinuz root=live:CDLABEL=RustOS-Recovery rd.live.image rd.break=initqueue quiet
        initrd /live/initramfs.img
    }

    menuentry "Boot from Local Disk" {
        exit
    }
}
EOF

    # UEFI GRUB config
    mkdir -p "$BUILD_DIR/rootfs/efi/boot"
    cat > "$BUILD_DIR/rootfs/efi/boot/grub.cfg" <<EOF
search --set=root --label RustOS-Recovery
configfile (\$root)/boot/grub/grub.cfg
EOF
}

# Create ISO
create_iso() {
    log "Creating ISO image..."

    mkdir -p "$BUILD_DIR/iso/live"
    mkdir -p "$BUILD_DIR/iso/boot/grub"
    mkdir -p "$BUILD_DIR/iso/efi/boot"

    # Copy kernel and initramfs
    cp "$BUILD_DIR/rootfs/boot/vmlinuz"* "$BUILD_DIR/iso/live/vmlinuz" 2>/dev/null || \
    cp /boot/vmlinuz-* "$BUILD_DIR/iso/live/vmlinuz" 2>/dev/null || \
    warn "Kernel not found, using placeholder"

    cp "$BUILD_DIR/rootfs/boot/initramfs.img" "$BUILD_DIR/iso/live/initramfs.img"
    cp "$BUILD_DIR/live/filesystem.squashfs" "$BUILD_DIR/iso/live/filesystem.squashfs"

    # Copy GRUB files
    cp -r "$BUILD_DIR/rootfs/boot/grub" "$BUILD_DIR/iso/boot/"
    cp -r "$BUILD_DIR/rootfs/efi/boot" "$BUILD_DIR/iso/efi/"

    # Copy UEFI bootloader
    cp /usr/lib/grub/x86_64-efi-signed/grubnetx64.efi.signed "$BUILD_DIR/iso/efi/boot/bootx64.efi" 2>/dev/null || \
    cp /usr/lib/grub/x86_64-efi/grubx64.efi "$BUILD_DIR/iso/efi/boot/bootx64.efi" 2>/dev/null || \
    warn "UEFI bootloader not found"

    # Create BIOS boot image
    grub-mkimage -O i386-pc -o "$BUILD_DIR/iso/boot/grub/i386-pc/core.img" \
        -p "(cd0)/boot/grub" iso9660 biosdisk ext2 fat part_msdos part_gpt normal configfile linux loopback search search_label search_fs_uuid 2>/dev/null || true

    cat /usr/lib/grub/i386-pc/cdboot.img "$BUILD_DIR/iso/boot/grub/i386-pc/core.img" > "$BUILD_DIR/iso/boot/grub/bios.img" 2>/dev/null || true

    # Create ISO
    local output_iso="$OUTPUT_DIR/${ISO_NAME}-${ISO_VERSION}-$(date +%Y%m%d).iso"

    xorriso -as mkisofs \
        -iso-level 3 \
        -full-iso9660-filenames \
        -volid "RustOS-Recovery" \
        -appid "RustOS Recovery Live ISO" \
        -publisher "RustOS Project" \
        -preparer "RustOS Recovery Builder" \
        -eltorito-boot boot/grub/bios.img \
        -eltorito-catalog boot/grub/boot.cat \
        -no-emul-boot -boot-load-size 4 -boot-info-table \
        -eltorito-alt-boot \
        -eltorito-boot efi/boot/bootx64.efi \
        -eltorito-catalog efi/boot/boot.cat \
        -no-emul-boot \
        -isohybrid-gpt-basdat \
        -isohybrid-apm-hfsplus \
        -output "$output_iso" \
        "$BUILD_DIR/iso"

    log "ISO created: $output_iso"
    ls -lh "$output_iso"
}

# Main build process
main() {
    log "Starting RustOS Recovery ISO build v$ISO_VERSION"

    check_deps
    create_base
    install_recovery_tools
    create_initramfs
    create_squashfs
    create_grub_config
    create_iso

    log "Build completed successfully!"
}

main "$@"