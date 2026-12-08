#!/bin/bash
# Unified GRUB setup for ZFS and btrfs root filesystems
# Detects the root filesystem type and configures GRUB accordingly

set -e

# Configuration
GRUB_CONFIG="/etc/default/grub"
GRUB_CFG="/boot/grub/grub.cfg"

# Detect root filesystem
detect_root_fs() {
    local root_dev=$(findmnt -n -o SOURCE / 2>/dev/null)
    local root_fstype=$(findmnt -n -o FSTYPE / 2>/dev/null)

    echo "Root device: $root_dev"
    echo "Root filesystem: $root_fstype"

    case "$root_fstype" in
        zfs)
            echo "zfs"
            ;;
        btrfs)
            echo "btrfs"
            ;;
        *)
            # Check kernel command line
            if grep -q "root=ZFS" /proc/cmdline 2>/dev/null; then
                echo "zfs"
            elif grep -q "rootflags=subvol=" /proc/cmdline 2>/dev/null; then
                echo "btrfs"
            else
                echo "unknown"
            fi
            ;;
    esac
}

# Configure GRUB for ZFS
configure_grub_zfs() {
    local zfs_pool=$(zpool list -H -o name 2>/dev/null | head -1)
    local zfs_root=$(zfs list -H -o name -t filesystem | grep -E "^${zfs_pool}/ROOT/" | head -1)

    if [[ -z "$zfs_root" ]]; then
        zfs_root="${zfs_pool}/ROOT/default"
    fi

    echo "Configuring GRUB for ZFS root: $zfs_root"

    # Update /etc/default/grub
    sed -i '/^GRUB_CMDLINE_LINUX_DEFAULT=/d' "$GRUB_CONFIG"
    echo "GRUB_CMDLINE_LINUX_DEFAULT=\"root=ZFS=$zfs_root ro quiet\"" >> "$GRUB_CONFIG"

    # Enable ZFS modules
    sed -i '/^GRUB_PRELOAD_MODULES=/d' "$GRUB_CONFIG"
    echo "GRUB_PRELOAD_MODULES=\"zfs zfsinfo zfscrypt part_gpt part_msdos\"" >> "$GRUB_CONFIG"

    # Disable os-prober to avoid issues
    sed -i '/^GRUB_DISABLE_OS_PROBER=/d' "$GRUB_CONFIG"
    echo "GRUB_DISABLE_OS_PROBER=true" >> "$GRUB_CONFIG"
}

# Configure GRUB for btrfs
configure_grub_btrfs() {
    local root_uuid=$(findmnt -n -o UUID / 2>/dev/null)
    local root_subvol=$(findmnt -n -o OPTIONS / 2>/dev/null | grep -o 'subvol=[^,]*' | cut -d= -f2)

    if [[ -z "$root_subvol" ]]; then
        root_subvol="@"
    fi

    echo "Configuring GRUB for btrfs root: UUID=$root_uuid subvol=$root_subvol"

    # Update /etc/default/grub
    sed -i '/^GRUB_CMDLINE_LINUX_DEFAULT=/d' "$GRUB_CONFIG"
    echo "GRUB_CMDLINE_LINUX_DEFAULT=\"root=UUID=$root_uuid rootflags=subvol=$root_subvol ro quiet\"" >> "$GRUB_CONFIG"

    # Enable btrfs modules
    sed -i '/^GRUB_PRELOAD_MODULES=/d' "$GRUB_CONFIG"
    echo "GRUB_PRELOAD_MODULES=\"btrfs zstd lzo gzio part_gpt part_msdos\"" >> "$GRUB_CONFIG"

    # Disable os-prober
    sed -i '/^GRUB_DISABLE_OS_PROBER=/d' "$GRUB_CONFIG"
    echo "GRUB_DISABLE_OS_PROBER=true" >> "$GRUB_CONFIG"
}

# Main
main() {
    local root_fs=$(detect_root_fs)

    echo "Detected root filesystem: $root_fs"

    case "$root_fs" in
        zfs)
            configure_grub_zfs
            ;;
        btrfs)
            configure_grub_btrfs
            ;;
        *)
            warn "Could not detect root filesystem type, using generic configuration"
            ;;
    esac

    # Regenerate GRUB config
    echo "Regenerating GRUB configuration..."
    grub-mkconfig -o "$GRUB_CFG"

    # Install GRUB to disk
    local boot_disk=$(lsblk -no PKNAME $(findmnt -n -o SOURCE /boot 2>/dev/null || findmnt -n -o SOURCE /) 2>/dev/null | head -1)
    if [[ -n "$boot_disk" ]]; then
        echo "Installing GRUB to /dev/$boot_disk"
        grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=rustos 2>/dev/null || \
        grub-install /dev/$boot_disk 2>/dev/null || true
    fi

    echo "GRUB setup complete"
}

main "$@"