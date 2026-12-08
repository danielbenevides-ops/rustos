#!/bin/bash
# LUKS + btrfs Encryption Setup
# This script demonstrates how to set up LUKS encryption with btrfs

set -euo pipefail

DISK="/dev/disk/by-id/ATA_DISK"
LABEL="btrfs-crypt"
CRYPT_NAME="cryptroot"
RAID_LEVEL="single"

usage() {
    cat <<EOF
Usage: $0 [OPTIONS] COMMAND

LUKS + btrfs Encryption Management

Commands:
    setup           Setup LUKS + btrfs on disk(s)
    open            Open LUKS container
    close           Close LUKS container
    status          Show LUKS status
    add-key         Add new passphrase/keyfile
    remove-key      Remove passphrase/keyfile
    change-key      Change passphrase
    backup-header   Backup LUKS header
    restore-header  Restore LUKS header

Options:
    -d, --disk DISK         Target disk(s) (default: $DISK)
    -l, --label LABEL       Filesystem label (default: $LABEL)
    -n, --name NAME         LUKS container name (default: $CRYPT_NAME)
    -r, --raid LEVEL        RAID level: single, dup, raid0, raid1, raid10, raid5, raid6
    -k, --keyfile FILE      Keyfile path
    -h, --help              Show this help

Examples:
    $0 setup --disk /dev/nvme0n1
    $0 setup --disk /dev/sda --disk /dev/sdb --raid raid1
    $0 open --name cryptroot
    $0 add-key --keyfile /root/keyfile
EOF
}

log() { echo "[INFO] $*"; }
error() { echo "[ERROR] $*" >&2; }

# Parse arguments
COMMAND=""
DISKS=()
KEYFILE=""
EXTRA_ARGS=()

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
        -n|--name)
            CRYPT_NAME="$2"
            shift 2
            ;;
        -r|--raid)
            RAID_LEVEL="$2"
            shift 2
            ;;
        -k|--keyfile)
            KEYFILE="$2"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        setup|open|close|status|add-key|remove-key|change-key|backup-header|restore-header)
            COMMAND="$1"
            shift
            break
            ;;
        *)
            EXTRA_ARGS+=("$1")
            shift
            ;;
    esac
done

if [ -z "$COMMAND" ]; then
    error "No command specified"
    usage
    exit 1
fi

case "$COMMAND" in
    setup)
        if [ ${#DISKS[@]} -eq 0 ]; then
            error "No disk specified. Use --disk option."
            exit 1
        fi

        log "Setting up LUKS + btrfs on ${DISKS[*]}"

        # Wipe disks
        for disk in "${DISKS[@]}"; do
            wipefs -a "$disk" 2>/dev/null || true
            sgdisk -Z "$disk" 2>/dev/null || true
        done

        # Create partitions
        for disk in "${DISKS[@]}"; do
            sgdisk -n 1:0:+1G -t 1:EF00 -c 1:"EFI System Partition" "$disk"
            sgdisk -n 2:0:0 -t 2:8300 -c 2:"Linux filesystem" "$disk"
        done

        sleep 2
        udevadm settle

        # Create LUKS containers
        CRYPT_DEVICES=()
        for i in "${!DISKS[@]}"; do
            part="${DISKS[$i]}-part2"
            name="${CRYPT_NAME}$([ ${#DISKS[@]} -gt 1 ] && echo "-$i")"

            log "Creating LUKS container on $part as $name"
            if [ -n "$KEYFILE" ]; then
                cryptsetup luksFormat --type luks2 "$part" "$KEYFILE"
                cryptsetup open "$part" "$name" --key-file "$KEYFILE"
            else
                cryptsetup luksFormat --type luks2 "$part"
                cryptsetup open "$part" "$name"
            fi
            CRYPT_DEVICES+=("/dev/mapper/$name")
        done

        # Create btrfs filesystem
        MKFS_CMD="mkfs.btrfs -f -L $LABEL"

        case "$RAID_LEVEL" in
            single) MKFS_CMD+=" -d single -m single" ;;
            dup) MKFS_CMD+=" -d dup -m dup" ;;
            raid0) MKFS_CMD+=" -d raid0 -m raid0" ;;
            raid1) MKFS_CMD+=" -d raid1 -m raid1" ;;
            raid10) MKFS_CMD+=" -d raid10 -m raid10" ;;
            raid5) MKFS_CMD+=" -d raid5 -m raid5" ;;
            raid6) MKFS_CMD+=" -d raid6 -m raid6" ;;
        esac

        for dev in "${CRYPT_DEVICES[@]}"; do
            MKFS_CMD+=" $dev"
        done

        log "Creating btrfs filesystem..."
        eval "$MKFS_CMD"

        # Create subvolumes
        mount "${CRYPT_DEVICES[0]}" /mnt
        btrfs subvolume create /mnt/@
        btrfs subvolume create /mnt/@home
        btrfs subvolume create /mnt/@var
        btrfs subvolume create /mnt/@snapshots
        btrfs subvolume set-default /mnt/@
        umount /mnt

        log "Setup complete. LUKS devices: ${CRYPT_DEVICES[*]}"
        log "Don't forget to update /etc/crypttab and initramfs!"
        ;;

    open)
        if [ ${#DISKS[@]} -eq 0 ]; then
            # Auto-detect
            for part in /dev/disk/by-partlabel/"Linux filesystem"*; do
                [ -b "$part" ] || continue
                name=$(cryptsetup luksUUID "$part" 2>/dev/null | head -c 8)
                cryptsetup open "$part" "${CRYPT_NAME}-${name}"
            done
        else
            for i in "${!DISKS[@]}"; do
                part="${DISKS[$i]}-part2"
                name="${CRYPT_NAME}$([ ${#DISKS[@]} -gt 1 ] && echo "-$i")"
                if [ -n "$KEYFILE" ]; then
                    cryptsetup open "$part" "$name" --key-file "$KEYFILE"
                else
                    cryptsetup open "$part" "$name"
                fi
            done
        fi
        ;;

    close)
        for name in /dev/mapper/${CRYPT_NAME}*; do
            [ -b "$name" ] && cryptsetup close "$(basename "$name")"
        done
        ;;

    status)
        cryptsetup status "${CRYPT_NAME}"* 2>/dev/null || true
        ;;

    add-key)
        if [ ${#DISKS[@]} -eq 0 ]; then error "Disk required"; exit 1; fi
        for disk in "${DISKS[@]}"; do
            part="${disk}-part2"
            if [ -n "$KEYFILE" ]; then
                cryptsetup luksAddKey "$part" "$KEYFILE"
            else
                cryptsetup luksAddKey "$part"
            fi
        done
        ;;

    remove-key)
        if [ ${#DISKS[@]} -eq 0 ]; then error "Disk required"; exit 1; fi
        for disk in "${DISKS[@]}"; do
            part="${disk}-part2"
            cryptsetup luksRemoveKey "$part" "${EXTRA_ARGS[0]}"
        done
        ;;

    change-key)
        if [ ${#DISKS[@]} -eq 0 ]; then error "Disk required"; exit 1; fi
        for disk in "${DISKS[@]}"; do
            part="${disk}-part2"
            cryptsetup luksChangeKey "$part"
        done
        ;;

    backup-header)
        if [ ${#DISKS[@]} -eq 0 ]; then error "Disk required"; exit 1; fi
        for disk in "${DISKS[@]}"; do
            part="${disk}-part2"
            cryptsetup luksHeaderBackup "$part" --header-backup-file "${part//\//_}.header.backup"
        done
        ;;

    restore-header)
        if [ ${#DISKS[@]} -eq 0 ]; then error "Disk required"; exit 1; fi
        for disk in "${DISKS[@]}"; do
            part="${disk}-part2"
            cryptsetup luksHeaderRestore "$part" --header-backup-file "${part//\//_}.header.backup"
        done
        ;;

    *)
        error "Unknown command: $COMMAND"
        exit 1
        ;;
esac

log "Done."