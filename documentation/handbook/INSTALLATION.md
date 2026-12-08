# Installation Guide

## Overview

This guide covers creating bootable RUSTOS media, installing to disk, and post-installation configuration.

---

## ISO Creation

### Prerequisites

| Tool | Version | Purpose |
|------|---------|---------|
| xorriso | ≥ 1.5.4 | ISO creation |
| grub2 | ≥ 2.06 | UEFI/BIOS bootloader |
| syslinux | ≥ 6.03 | BIOS ISOLINUX |
| squashfs-tools | ≥ 4.5 | Rootfs compression |
| dracut | ≥ 112 | Initramfs generation |
| void-mklive | Latest | Void live ISO builder |

### Build from Source

```bash
# Clone void-mklive (or RUSTOS fork)
git clone https://github.com/rustos/void-mklive
cd void-mklive

# Configure build
./configure \
  --architecture x86_64 \
  --variant base \
  --compression zstd \
  --package-repository https://repo.rustos.org/current

# Build ISO
sudo ./mklive.sh
```

### Build Output

```
output/
├── void-live-x86_64-20250202-base.iso    # Final ISO (~1 GB)
├── void-live-x86_64-20250202-base.iso.sha256
├── void-live-x86_64-20250202-base.zsync
└── build.log
```

### ISO Structure

```
ISO/
├── boot/
│   ├── vmlinuz                    # Kernel (13.8 MB)
│   ├── initrd                     # Initramfs (149 MB, microcode only)
│   ├── memtest.bin                # Memtest86+ (BIOS)
│   ├── memtest.efi                # Memtest86+ (UEFI)
│   ├── grub/
│   │   ├── grub_void.cfg          # GRUB config
│   │   ├── x86_64-efi/            # UEFI GRUB modules
│   │   └── fonts/                 # GRUB fonts
│   └── isolinux/
│       ├── isolinux.cfg           # ISOLINUX config
│       ├── vesamenu.c32           # Graphical menu
│       └── splash.png             # Boot splash
└── LiveOS/
    └── squashfs.img               # Compressed rootfs (877 MB, zstd)
```

---

## Boot Media Creation

### USB Drive (Recommended)

```bash
# Identify USB device (CAREFUL!)
lsblk
# /dev/sdX

# Write ISO directly (hybrid ISO)
sudo dd if=void-live-x86_64-20250202-base.iso of=/dev/sdX bs=4M status=progress oflag=sync

# Or use Ventoy for multi-boot
sudo ventoy -i /dev/sdX
cp void-live-x86_64-20250202-base.iso /media/ventoy/
```

### Optical Media

```bash
# CD/DVD
growisofs -dvd-compat -Z /dev/cdrom=void-live-x86_64-20250202-base.iso

# BD-R
growisofs -dvd-compat -Z /dev/bdrom=void-live-x86_64-20250202-base.iso
```

### Virtual Machines

| Platform | Method |
|----------|--------|
| **QEMU/KVM** | `qemu-system-x86_64 -cdrom void-live-x86_64-20250202-base.iso -m 2G -enable-kvm` |
| **VirtualBox** | Settings → Storage → Controller: IDE → Add Optical Drive |
| **VMware** | VM Settings → CD/DVD → Use ISO image |
| **Hyper-V** | Generation 2 VM → DVD Drive → Image file |

---

## Boot Process

```mermaid
sequenceDiagram
    participant FW as Firmware (UEFI/BIOS)
    participant BL as Bootloader (GRUB/ISOLINUX)
    participant KR as Kernel (vmlinuz)
    participant IR as Initrd (microcode)
    participant SQ as SquashFS + Overlay
    participant RT as runit (PID 1)

    FW->>BL: Load bootloader
    BL->>KR: Load kernel + initrd
    BL->>KR: Pass cmdline
    KR->>IR: Load AMD microcode
    KR->>SQ: Find squashfs by CDLABEL
    KR->>SQ: Mount squashfs + overlayfs
    KR->>RT: exec /sbin/init
    RT->>RT: Stage 1: core services
    RT->>RT: Stage 2: runsvdir
    RT->>RT: Stage 3: shutdown
```

### Kernel Command Line

```bash
root=live:CDLABEL=VOID_LIVE ro init=/sbin/init \
rd.luks=0 rd.md=0 rd.dm=0 loglevel=4 gpt add_efi_memmap \
vconsole.unicode=1 vconsole.keymap=us locale.LANG=en_US.UTF-8 \
rd.live.overlay.overlayfs=1
```

| Parameter | Purpose |
|-----------|---------|
| `root=live:CDLABEL=VOID_LIVE` | Find live squashfs by label |
| `ro` | Read-only root |
| `init=/sbin/init` | Use runit as PID 1 |
| `rd.live.overlay.overlayfs=1` | Enable overlayfs for writable layer |
| `loglevel=4` | Kernel log level |

---

## Installation to Disk

### Interactive Installer (void-installer)

```bash
# From live system
sudo void-installer
```

**Menu Flow:**
```
┌─────────────────────────────────────┐
│       RUSTOS Installation           │
├─────────────────────────────────────┤
│ 1. Keyboard layout                  │
│ 2. Network configuration            │
│ 3. Source (local ISO / network)     │
│ 4. Hostname                         │
│ 5. Root password                    │
│ 6. User account                     │
│ 7. Bootloader (GRUB2/BIOS/UEFI)     │
│ 8. Partitioning                     │
│    ├─ Automatic (whole disk)        │
│    ├─ Manual (cfdisk)               │
│    └─ LVM on LUKS                   │
│ 9. Filesystem (ext4/btrfs/xfs/f2fs) │
│ 10. Confirm & Install               │
└─────────────────────────────────────┘
```

### Manual Installation

```bash
# 1. Partition disk
cfdisk /dev/nvme0n1
# Create: EFI (512M, type EFI), Root (rest, Linux filesystem)

# 2. Format partitions
mkfs.fat -F32 /dev/nvme0n1p1
mkfs.ext4 /dev/nvme0n1p2

# 3. Mount target
mount /dev/nvme0n1p2 /mnt
mkdir -p /mnt/boot/efi
mount /dev/nvme0n1p1 /mnt/boot/efi

# 4. Extract rootfs (from live system)
unsquashfs -f -d /mnt /run/live/rootfs/squashfs.img

# 5. Bind mounts for chroot
for d in dev proc sys run; do mount --rbind /$d /mnt/$d; done

# 6. Chroot and configure
xchroot /mnt
# Inside chroot:
# - Set root password: passwd
# - Create user: useradd -m -G wheel,video,audio -s /bin/bash user
# - Configure network, locale, timezone
# - Install bootloader: grub-install --target=x86_64-efi --efi-directory=/boot/efi
# - Generate initramfs: dracut --force --hostonly
# - Update grub: update-grub

# 7. Unmount and reboot
exit
umount -R /mnt
reboot
```

### Partitioning Schemes

#### BIOS + MBR (Legacy)

| Partition | Size | Type | Mount | Filesystem |
|-----------|------|------|-------|------------|
| /dev/sda1 | 512M | 83 | /boot | ext4 |
| /dev/sda2 | Rest | 83 | / | ext4/btrfs/xfs |
| /dev/sda3 | 4G | 82 | swap | swap |

#### UEFI + GPT (Modern)

| Partition | Size | Type | Mount | Filesystem |
|-----------|------|------|-------|------------|
| /dev/nvme0n1p1 | 512M | EF00 | /boot/efi | fat32 |
| /dev/nvme0n1p2 | 2G | 8300 | /boot | ext4 |
| /dev/nvme0n1p3 | Rest | 8300 | / | btrfs/xfs/ext4 |
| /dev/nvme0n1p4 | 8G | 8200 | swap | swap |

#### LVM on LUKS (Encrypted)

```bash
# 1. Create LUKS container
cryptsetup luksFormat /dev/nvme0n1p2
cryptsetup open /dev/nvme0n1p2 cryptroot

# 2. Create LVM
pvcreate /dev/mapper/cryptroot
vgcreate rustos /dev/mapper/cryptroot
lvcreate -L 8G -n swap rustos
lvcreate -L 2G -n boot rustos
lvcreate -l 100%FREE -n root rustos

# 3. Format
mkfs.fat -F32 /dev/nvme0n1p1
mkfs.ext4 /dev/rustos/boot
mkfs.btrfs /dev/rustos/root
mkswap /dev/rustos/swap
```

---

## Post-Installation

### Initial Configuration

```bash
# 1. Set hostname
echo "rustos" > /etc/hostname

# 2. Configure locale
echo "LANG=en_US.UTF-8" > /etc/locale.conf
echo "en_US.UTF-8 UTF-8" >> /etc/default/libc-locales
xbps-reconfigure -f glibc-locales

# 3. Set timezone
ln -sf /usr/share/zoneinfo/America/Sao_Paulo /etc/localtime

# 4. Configure keymap
echo "KEYMAP=br-abnt2" > /etc/vconsole.conf

# 5. Enable services
ln -s /etc/sv/dhcpcd /etc/runit/runsvdir/default/
ln -s /etc/sv/chronyd /etc/runit/runsvdir/default/
ln -s /etc/sv/sshd /etc/runit/runsvdir/default/

# 6. Configure sudo
echo "%wheel ALL=(ALL:ALL) ALL" > /etc/sudoers.d/wheel

# 7. Update system
xbps-install -Su
```

### Network Configuration

```bash
# Static IP (dhcpcd.conf)
cat >> /etc/dhcpcd.conf << 'EOF'
interface eth0
static ip_address=192.168.1.100/24
static routers=192.168.1.1
static domain_name_servers=1.1.1.1 8.8.8.8
EOF

# WiFi (wpa_supplicant)
wpa_passphrase "SSID" "password" >> /etc/wpa_supplicant/wpa_supplicant.conf
ln -s /etc/sv/wpa_supplicant /etc/runit/runsvdir/default/
```

### Enable Repositories

```bash
# Main repositories
xbps-install -S void-repo-nonfree void-repo-multilib void-repo-multilib-nonfree

# RUSTOS repositories (when available)
xbps-install -S rustos-repo-main rustos-repo-nonfree
```

---

## Verification

### Boot Verification Checklist

| Check | Command | Expected |
|-------|---------|----------|
| Kernel version | `uname -r` | 6.12.11_1 |
| Init system | `ps -p 1 -o comm=` | runit |
| Services running | `sv status /etc/runit/runsvdir/default/*` | All "run" |
| Network | `ip a` | Interfaces up |
| Package manager | `xbps-query -l` | Package list |
| Filesystem | `df -h /` | Mounted correctly |

### Smoke Test

```bash
# Test package installation
xbps-install -S neofetch
neofetch

# Test service management
sv restart dhcpcd
sv status dhcpcd

# Test reboot/shutdown
reboot
# or
shutdown -h now
```

---

## Troubleshooting Installation

| Issue | Solution |
|-------|----------|
| **Boot hangs at "Loading initial ramdisk"** | Check ISO integrity (sha256), try different USB port |
| **No network in live system** | `dhcpcd -B eth0`, check `dmesg | grep -i eth` |
| **Installer fails at bootloader** | Ensure EFI partition mounted at `/boot/efi`, run `grub-install` manually |
| **LUKS not unlocking at boot** | Check `/etc/default/grub` has `GRUB_CMDLINE_LINUX="rd.luks=1"` |
| **Btrfs subvolumes not mounting** | Check `/etc/fstab` has `subvol=@` for root |
| **XBPS signature verification failed** | `xbps-install -S void-repo-main` to refresh keys |

---

## Next Steps

After installation, continue with:
- [Package Management](PACKAGE_MANAGEMENT.md) - XBPS usage
- [System Administration](SYSTEM_ADMINISTRATION.md) - Services, networking
- [Desktop Environment](DESKTOP_ENVIRONMENT.md) - niri, waybar, theming

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*