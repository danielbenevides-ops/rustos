#!/bin/bash
# Disaster Recovery Script
# Bare metal, PXE, ISO creation

set -euo pipefail

source /etc/backup/backup.conf

LOG_FILE="${LOG_DIR}/disaster-recovery-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "${LOG_FILE}") 2>&1

echo "=== Disaster Recovery Preparation Started: $(date) ==="

mkdir -p "${DR_ISO_OUTPUT}"
mkdir -p "${DR_PXE_ROOT}"
mkdir -p "${DR_BOOT_DIR}"

# 1. Create bare metal restore script
cat > "${DR_BAREMETAL_SCRIPT}" <<'BARESCRIPT'
#!/bin/bash
# Bare Metal Restore Script
# Run from rescue environment

set -euo pipefail

BACKUP_SOURCE="${1:-/mnt/backup}"
TARGET_DISK="${2:-/dev/nvme0n1}"
HOSTNAME="${3:-rustos-restored}"

echo "=== Bare Metal Restore ==="
echo "Backup source: ${BACKUP_SOURCE}"
echo "Target disk: ${TARGET_DISK}"
echo "Hostname: ${HOSTNAME}"

# Partition disk (UEFI + root)
parted -s "${TARGET_DISK}" mklabel gpt
parted -s "${TARGET_DISK}" mkpart ESP fat32 1MiB 513MiB
parted -s "${TARGET_DISK}" set 1 esp on
parted -s "${TARGET_DISK}" mkpart primary ext4 513MiB 100%

# Format
mkfs.fat -F32 "${TARGET_DISK}p1"
mkfs.ext4 -F "${TARGET_DISK}p2"

# Mount
mount "${TARGET_DISK}p2" /mnt
mkdir -p /mnt/boot/efi
mount "${TARGET_DISK}p1" /mnt/boot/efi

# Restore from restic (latest snapshot)
echo "Restoring from restic..."
restic -r "${BACKUP_SOURCE}/restic" \
    --password-file /etc/backup/restic.password \
    restore latest \
    --target /mnt \
    --exclude /mnt/backup \
    --exclude /proc \
    --exclude /sys \
    --exclude /dev \
    --exclude /run

# Install bootloader
arch-chroot /mnt bootctl install --path /boot/efi

# Configure bootloader
cat > /mnt/boot/efi/loader/entries/rustos.conf <<EOF
title rustos
linux /vmlinuz-linux
initrd /initramfs-linux.img
options root=PARTUUID=$(blkid -s PARTUUID -o value "${TARGET_DISK}p2") rw
EOF

# Regenerate initramfs
arch-chroot /mnt mkinitcpio -P

# Set hostname
echo "${HOSTNAME}" > /mnt/etc/hostname

# Configure network
cat > /mnt/etc/systemd/network/20-wired.network <<EOF
[Match]
Name=en*

[Network]
DHCP=yes
EOF

# Enable services
arch-chroot /mnt systemctl enable systemd-networkd systemd-resolved

echo "Bare metal restore completed. Reboot to test."
BARESCRIPT

chmod +x "${DR_BAREMETAL_SCRIPT}"

# 2. Create PXE boot files
echo "Creating PXE boot environment..."

# Copy kernel and initramfs
cp /boot/vmlinuz-linux "${DR_PXE_ROOT}/vmlinuz-linux" 2>/dev/null || true
cp /boot/initramfs-linux.img "${DR_PXE_ROOT}/initramfs-linux.img" 2>/dev/null || true

# Create PXE config
cat > "${DR_PXE_ROOT}/pxelinux.cfg/default" <<EOF
DEFAULT rustos-recovery
PROMPT 1
TIMEOUT 300

LABEL rustos-recovery
    KERNEL vmlinuz-linux
    INITRD initramfs-linux.img
    APPEND root=/dev/ram0 rd.initrd=initramfs-linux.img console=tty0 console=ttyS0,115200

LABEL rustos-install
    KERNEL vmlinuz-linux
    INITRD initramfs-linux.img
    APPEND root=/dev/ram0 rd.initrd=initramfs-linux.img rustos.install=auto
EOF

# 3. Create disaster recovery ISO
echo "Creating disaster recovery ISO..."

ISO_NAME="rustos-disaster-recovery-$(date +%Y%m%d).iso"
ISO_PATH="${DR_ISO_OUTPUT}/${ISO_NAME}"

# Create ISO structure
ISO_BUILD="/tmp/dr-iso-build"
rm -rf "${ISO_BUILD}"
mkdir -p "${ISO_BUILD}/boot/grub"
mkdir -p "${ISO_BUILD}/EFI/BOOT"

# Copy kernel/initramfs
cp /boot/vmlinuz-linux "${ISO_BUILD}/boot/vmlinuz-linux" 2>/dev/null || true
cp /boot/initramfs-linux.img "${ISO_BUILD}/boot/initramfs-linux.img" 2>/dev/null || true

# Copy bare metal restore script
cp "${DR_BAREMETAL_SCRIPT}" "${ISO_BUILD}/baremetal-restore.sh"

# GRUB config for BIOS
cat > "${ISO_BUILD}/boot/grub/grub.cfg" <<EOF
set timeout=30
set default=0

menuentry "rustos Disaster Recovery (BIOS)" {
    linux /boot/vmlinuz-linux root=/dev/ram0 rd.initrd=/boot/initramfs-linux.img console=tty0 console=ttyS0,115200
    initrd /boot/initramfs-linux.img
}

menuentry "rustos Bare Metal Restore" {
    linux /boot/vmlinuz-linux root=/dev/ram0 rd.initrd=/boot/initramfs-linux.img rustos.baremetal=1 console=tty0 console=ttyS0,115200
    initrd /boot/initramfs-linux.img
}
EOF

# GRUB config for UEFI
cat > "${ISO_BUILD}/EFI/BOOT/grub.cfg" <<EOF
set timeout=30
set default=0

menuentry "rustos Disaster Recovery (UEFI)" {
    linux /boot/vmlinuz-linux root=/dev/ram0 rd.initrd=/boot/initramfs-linux.img console=tty0 console=ttyS0,115200
    initrd /boot/initramfs-linux.img
}

menuentry "rustos Bare Metal Restore" {
    linux /boot/vmlinuz-linux root=/dev/ram0 rd.initrd=/boot/initramfs-linux.img rustos.baremetal=1 console=tty0 console=ttyS0,115200
    initrd /boot/initramfs-linux.img
}
EOF

# Build ISO
grub-mkrescue -o "${ISO_PATH}" "${ISO_BUILD}" --compress=xz 2>/dev/null || \
xorriso -as mkisofs \
    -o "${ISO_PATH}" \
    -isohybrid-mbr /usr/lib/grub/i386-pc/boot_hybrid.img \
    -c boot/grub/boot.cat \
    -b boot/grub/i386-pc/eltorito.img \
    -no-emul-boot -boot-load-size 4 -boot-info-table \
    -eltorito-alt-boot \
    -e EFI/BOOT/grub.cfg \
    -no-emul-boot -isohybrid-gpt-basdat \
    "${ISO_BUILD}"

echo "Disaster recovery ISO created: ${ISO_PATH}"

# Cleanup
rm -rf "${ISO_BUILD}"

# 4. Create recovery USB script
cat > "${DR_ISO_OUTPUT}/create-recovery-usb.sh" <<'USBSCRIPT'
#!/bin/bash
# Create bootable recovery USB

ISO_FILE="${1}"
USB_DEVICE="${2}"

if [[ -z "${ISO_FILE}" ]] || [[ -z "${USB_DEVICE}" ]]; then
    echo "Usage: $0 <iso_file> <usb_device>"
    echo "Example: $0 rustos-disaster-recovery-20240115.iso /dev/sdX"
    exit 1
fi

echo "Writing ${ISO_FILE} to ${USB_DEVICE}..."
dd if="${ISO_FILE}" of="${USB_DEVICE}" bs=4M status=progress conv=fsync
sync
echo "Recovery USB created successfully."
USBSCRIPT

chmod +x "${DR_ISO_OUTPUT}/create-recovery-usb.sh"

echo "=== Disaster Recovery Preparation Completed: $(date) ==="