# Dual-Boot Guide: RUSTOS with Other Operating Systems

## Overview

This guide covers dual-booting RUSTOS alongside:
- Windows 10/11
- Other Linux distributions
- macOS (on Apple hardware)
- BSD variants

---

## Prerequisites

### UEFI vs BIOS/MBR

| System | Boot Mode | Partition Table |
|--------|-----------|-----------------|
| Modern (2013+) | UEFI | GPT |
| Legacy | BIOS/CSM | MBR |

**Check your system:**
```bash
# Linux
[ -d /sys/firmware/efi ] && echo "UEFI" || echo "BIOS"

# Windows
# msinfo32 → BIOS Mode: UEFI/Legacy
```

### RUSTOS Requirements
- **UEFI**: 512MB+ EFI System Partition (ESP)
- **BIOS**: 1MB+ BIOS Boot Partition (for GRUB on GPT) or MBR gap
- **Root**: 20GB+ (50GB+ recommended)
- **Swap**: RAM size (for hibernation) or 4-8GB

---

## Partitioning Schemes

### Scheme 1: UEFI + GPT (Recommended)

```
Disk: /dev/nvme0n1 (500GB example)
├── /dev/nvme0n1p1  512MB   EFI System Partition (ESP)     ← SHARED
├── /dev/nvme0n1p2  100GB   Windows C: (NTFS)
├── /dev/nvme0n1p3  500MB   Windows Recovery (optional)
├── /dev/nvme0n1p4  20GB    RUSTOS / (ext4/btrfs/xfs)
├── /dev/nvme0n1p5  8GB     RUSTOS swap
├── /dev/nvme0n1p6  100GB   Shared /home or /data (ext4/exFAT/NTFS)
└── /dev/nvme0n1p7  Rest    Windows D: or Linux /home
```

### Scheme 2: BIOS + MBR (Legacy)

```
Disk: /dev/sda (500GB)
├── /dev/sda1       512MB   /boot (ext4) - GRUB here
├── /dev/sda2       100GB   Windows (NTFS, active/bootable)
├── /dev/sda3       20GB    RUSTOS / (ext4)
├── /dev/sda4       Extended partition
│   ├── /dev/sda5   8GB     RUSTOS swap
│   └── /dev/sda6   Rest    Shared data
```

### Scheme 3: Two Disks (Easiest)

```
Disk 1 (Windows): /dev/nvme0n1
├── EFI (512MB)
├── Windows C:
└── Windows Recovery

Disk 2 (RUSTOS): /dev/nvme1n1
├── EFI (512MB) - Optional, can use Disk 1's EFI
├── RUSTOS / (20GB+)
├── Swap (8GB)
└── /home (rest)
```

---

## Installation Order

### Windows First, Then RUSTOS (Recommended)

1. **Install Windows**
   - Let Windows create its partitions
   - Leave unallocated space for RUSTOS (50GB+)
   - Disable Fast Startup: `powercfg /h off`
   - Disable BitLocker (or decrypt drive)

2. **Install RUSTOS**
   - Boot RUSTOS installer
   - Choose "Manual partitioning"
   - Use existing EFI partition (do not format)
   - Create root, swap, home in free space
   - Install GRUB to EFI partition

3. **Configure GRUB**
   - RUSTOS installer auto-detects Windows
   - Run `rustos-boot-update` after install

### RUSTOS First, Then Windows (Harder)

1. **Install RUSTOS**
   - Create EFI partition (512MB)
   - Create root, swap, home
   - Leave unallocated space for Windows

2. **Install Windows**
   - Windows will overwrite EFI boot entry
   - Install to unallocated space

3. **Restore GRUB**
   - Boot RUSTOS live USB
   - Mount partitions:
     ```bash
     mount /dev/nvme0n1p2 /mnt  # root
     mount /dev/nvme0n1p1 /mnt/boot/efi  # EFI
     mount --bind /dev /mnt/dev
     mount --bind /proc /mnt/proc
     mount --bind /sys /mnt/sys
     ```
   - Chroot and reinstall GRUB:
     ```bash
     chroot /mnt
     grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=RUSTOS
     grub-mkconfig -o /boot/grub/grub.cfg
     exit
     ```
   - Reboot and set RUSTOS as default in UEFI

---

## GRUB2 Chainloading Configuration

### Automatic (RUSTOS Installer)

The RUSTOS installer runs `os-prober` and adds Windows/other Linux entries automatically.

```bash
# Verify
grep -A 5 "Windows" /boot/grub/grub.cfg
```

### Manual Configuration

```bash
# /etc/grub.d/40_custom
#!/bin/sh
exec tail -n +3 $0

# Windows 10/11 UEFI
menuentry "Windows 11" --class windows --class os {
    insmod part_gpt
    insmod fat
    insmod search_fs_uuid
    insmod chain
    search --fs-uuid --set=root XXXX-XXXX  # EFI partition UUID
    chainloader /EFI/Microsoft/Boot/bootmgfw.efi
}

# Windows BIOS/MBR
menuentry "Windows 10 (BIOS)" --class windows --class os {
    insmod part_msdos
    insmod ntfs
    insmod search_fs_uuid
    insmod chain
    search --fs-uuid --set=root XXXXXXXXXXXXXXXX  # Windows partition UUID
    chainloader +1
}

# Another Linux (systemd-boot)
menuentry "Arch Linux" --class arch --class linux {
    insmod part_gpt
    insmod ext2
    set root='hd0,gpt5'
    linux /vmlinuz-linux root=UUID=xxxx-xxxx rw quiet
    initrd /intel-ucode.img /initramfs-linux.img
}

# Another Linux (GRUB)
menuentry "Fedora Linux" --class fedora --class linux {
    insmod part_gpt
    insmod ext2
    set root='hd0,gpt6'
    configfile /boot/grub2/grub.cfg
}
```

### Get UUIDs

```bash
# EFI partition UUID (for Windows chainload)
blkid /dev/nvme0n1p1
# Output: /dev/nvme0n1p1: UUID="1234-ABCD" TYPE="vfat" PARTLABEL="EFI System Partition"

# Windows partition UUID
blkid /dev/nvme0n1p2
# Output: /dev/nvme0n1p2: UUID="5678-EFGH" TYPE="ntfs" PARTLABEL="Basic data partition"
```

### Update GRUB

```bash
# After editing 40_custom
rustos-boot-update
# Or manually:
grub-mkconfig -o /boot/grub/grub.cfg
```

---

## UEFI Boot Order Management

### View Current Order

```bash
# Linux
efibootmgr -v

# Output example:
# BootCurrent: 0001
# Timeout: 1 seconds
# BootOrder: 0001,0000,0002
# Boot0000* Windows Boot Manager  HD(1,GPT,xxx)/File(\EFI\Microsoft\Boot\bootmgfw.efi)
# Boot0001* RUSTOS                HD(1,GPT,xxx)/File(\EFI\RUSTOS\grubx64.efi)
# Boot0002* UEFI: USB Drive       PciRoot(0x0)/Usb(0x1,0x0)/...
```

### Change Boot Order

```bash
# Make RUSTOS default
efibootmgr -o 0001,0000,0002

# Delete Windows entry (if wanted)
efibootmgr -b 0000 -B

# Add custom entry
efibootmgr -c -d /dev/nvme0n1 -p 1 -L "RUSTOS" -l "\EFI\RUSTOS\grubx64.efi"
```

### From Windows

```cmd
# Admin PowerShell
bcdedit /set {bootmgr} path \EFI\RUSTOS\grubx64.efi

# Or use EasyUEFI (GUI tool)
# Or BIOS/UEFI setup (F2/F12/Del at boot)
```

### From BIOS/UEFI Setup

1. Reboot, press F2/F12/Del/Enter for setup
2. Navigate to **Boot** → **Boot Order** / **Boot Priority**
3. Move "RUSTOS" or "GRUB" to top
4. Save & Exit (F10)

---

## Shared /home Partition

### Option 1: Dedicated Shared Partition (Recommended)

```bash
# Create partition (format as ext4 for Linux, or exFAT/NTFS for cross-platform)
mkfs.ext4 -L SHARED_HOME /dev/nvme0n1p6

# Mount in RUSTOS (/etc/fstab)
UUID=xxxx-xxxx  /home  ext4  defaults,noatime  0  2

# For Windows access to ext4:
# - WSL2: wsl --mount \\.\PHYSICALDRIVE2 --partition 6 --type ext4
# - Ext2Fsd (legacy, read-only)
# - Linux Reader (read-only)

# For cross-platform: Use exFAT
mkfs.exfat -n SHARED_HOME /dev/nvme0n1p6
# Mount in RUSTOS:
UUID=xxxx-xxxx  /home  exfat  defaults,uid=1000,gid=1000,umask=022  0  0
# Mount in Windows: Assign drive letter
```

### Option 2: Bind Mounts (Separate /home, Shared Data)

```bash
# RUSTOS: Separate /home partition
UUID=xxxx-xxxx  /home  ext4  defaults,noatime  0  2

# Shared data partition
UUID=yyyy-yyyy  /mnt/shared  ext4  defaults,noatime  0  2

# Bind mounts in /etc/fstab
/mnt/shared/Documents  /home/user/Documents  none  bind,defaults  0  0
/mnt/shared/Downloads  /home/user/Downloads  none  bind,defaults  0  0
/mnt/shared/Pictures   /home/user/Pictures   none  bind,defaults  0  0
```

### Option 3: Symlinks (Simple)

```bash
# RUSTOS: Mount shared partition at /mnt/shared
# Then symlink:
ln -sf /mnt/shared/Documents ~/Documents
ln -sf /mnt/shared/Downloads ~/Downloads
ln -sf /mnt/shared/Pictures ~/Pictures
```

---

## Kernel Parameter Management

### GRUB Command Line (Temporary)

At GRUB menu:
1. Press `e` on RUSTOS entry
2. Find line starting with `linux` / `linuxefi`
3. Add parameters at end
4. Press `Ctrl+x` or `F10` to boot

### Permanent: /etc/default/grub

```bash
# Edit
nano /etc/default/grub

# GRUB_CMDLINE_LINUX_DEFAULT="quiet splash"
# Add parameters:
GRUB_CMDLINE_LINUX_DEFAULT="quiet splash mitigations=off nowatchdog"

# Update
rustos-boot-update
```

### Common Kernel Parameters

| Parameter | Purpose |
|-----------|---------|
| `quiet` | Suppress boot messages |
| `splash` | Show bootsplash |
| `mitigations=off` | Disable CPU mitigations (performance) |
| `mitigations=auto` | Auto (default) |
| `nowatchdog` | Disable watchdog |
| `nvme.noacpi=1` | Fix NVMe issues |
| `acpi=off` | Disable ACPI (last resort) |
| `acpi_osi=Linux` | Better ACPI compatibility |
| `iommu=pt` | Pass-through IOMMU (VFIO) |
| `amd_iommu=on` | Enable AMD IOMMU |
| `intel_iommu=on` | Enable Intel IOMMU |
| `module_blacklist=nouveau` | Blacklist module |
| `rd.driver.pre=vfio-pci` | Pre-load VFIO |
| `systemd.unified_cgroup_hierarchy=0` | Legacy cgroups (not for runit) |

### RUSTOS-Specific Parameters

```bash
# In /etc/rustos/boot.conf (RUSTOS config)
# These are added to GRUB_CMDLINE_LINUX_DEFAULT automatically

# Hardware profile
rustos.hwprofile=laptop-gaming

# Kernel hardening level
rustos.hardening=max

# Boot splash
rustos.splash=1

# Auto-login
rustos.autologin=user

# ZFS root (if using ZFS)
# Set in /etc/rustos/boot.conf:
# root=ZFS=rpool/ROOT/rustos
```

---

## Windows-Specific Issues

### Fast Startup / Hibernation

```bash
# Windows: Disable Fast Startup
# Control Panel → Power Options → Choose what power buttons do
# → Change settings currently unavailable → Uncheck "Turn on fast startup"

# Or via command (Admin):
powercfg /h off

# If Windows hibernated, Linux can't mount NTFS safely
# Fix from Linux:
ntfsfix /dev/nvme0n1p2
# Or mount read-only:
mount -o ro /dev/nvme0n1p2 /mnt
```

### BitLocker

```bash
# Decrypt before dual-boot
# Windows: Settings → Privacy & Security → BitLocker → Turn off

# Or manage from Linux (read-only):
# dislocker -r -V /dev/nvme0n1p2 -uPassword -- /mnt/bitlocker
# mount -o loop /mnt/bitlocker/dislocker-file /mnt/windows
```

### Time Sync (UTC vs Local Time)

```bash
# Windows uses local time, Linux uses UTC
# Option 1: Make Windows use UTC (recommended)
# Reg edit: HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\TimeZoneInformation
# RealTimeIsUniversal = 1 (DWORD)

# Option 2: Make Linux use local time
timedatectl set-local-rtc 1 --adjust-system-clock

# RUSTOS default: UTC (hardware clock)
# Check: timedatectl
```

### Windows Updates Breaking GRUB

```bash
# Windows updates may reset boot order
# Fix: Boot RUSTOS live USB, chroot, reinstall GRUB

# Or use efibootmgr from Windows (WSL2 or boot media):
# efibootmgr -o 0001,0000  # RUSTOS first
```

---

## Linux-Linux Dual Boot

### Sharing /home Between Distros

```bash
# NOT RECOMMENDED: Different versions = config conflicts
# BETTER: Separate /home, shared data partition

# RUSTOS: /home on separate partition
# Other Linux: /home on separate partition
# Both mount shared data at /mnt/shared
```

### GRUB Detecting Other Linux

```bash
# Install os-prober
xbps-install -S os-prober

# Enable in /etc/default/grub
GRUB_DISABLE_OS_PROBER=false

# Update
rustos-boot-update
```

### systemd-boot (Other Linux) + GRUB (RUSTOS)

```bash
# If other Linux uses systemd-boot, GRUB can chainload it:

menuentry "Arch Linux (systemd-boot)" {
    insmod part_gpt
    insmod fat
    search --fs-uuid --set=root XXXX-XXXX  # EFI UUID
    chainloader /EFI/BOOT/BOOTX64.EFI
    # Or specific loader:
    # chainloader /EFI/systemd/systemd-bootx64.efi
}
```

---

## macOS Dual Boot (Apple Silicon / Intel)

### Apple Silicon (M1/M2/M3)

**Not supported for bare-metal RUSTOS.** Use:
- UTM / QEMU virtualization
- Asahi Linux (if available for your model)
- macOS only

### Intel Mac (2018-2020)

```bash
# 1. Resize macOS partition (Disk Utility)
# 2. Install rEFInd boot manager
# 3. Install RUSTOS in free space
# 4. rEFInd will show both

# rEFInd install (from macOS):
# /Volumes/ESP/EFI/refind/install.sh --alldrivers

# RUSTOS: Install GRUB to ESP
grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=RUSTOS
```

---

## BSD Dual Boot

### FreeBSD + RUSTOS

```bash
# FreeBSD uses its own bootloader (loader.efi)
# Chainload from GRUB:

menuentry "FreeBSD" {
    insmod part_gpt
    insmod ufs2
    search --fs-uuid --set=root XXXX-XXXX  # FreeBSD root UUID
    kfreebsd /boot/loader
}
```

### OpenBSD

```bash
# OpenBSD prefers own bootloader
# Install OpenBSD last, it will add RUSTOS to its boot menu
# Or chainload from GRUB (similar to FreeBSD)
```

---

## Troubleshooting

### GRUB Not Showing Windows

```bash
# 1. Install os-prober
xbps-install -S os-prober

# 2. Enable in GRUB
echo 'GRUB_DISABLE_OS_PROBER=false' >> /etc/default/grub

# 3. Mount Windows partition before update
mount /dev/nvme0n1p2 /mnt
rustos-boot-update
umount /mnt
```

### "No bootable device" After Install

```bash
# Boot live USB, chroot:
mount /dev/nvme0n1p2 /mnt  # root
mount /dev/nvme0n1p1 /mnt/boot/efi
mount --bind /dev /mnt/dev
mount --bind /proc /mnt/proc
mount --bind /sys /mnt/sys

chroot /mnt
grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=RUSTOS
grub-mkconfig -o /boot/grub/grub.cfg
exit
reboot
```

### Windows Boots Directly, No GRUB

```bash
# UEFI: Change boot order
efibootmgr -o 0001,0000  # RUSTOS first

# Or from Windows Admin PowerShell:
bcdedit /set {bootmgr} path \EFI\RUSTOS\grubx64.efi

# BIOS: Reinstall GRUB to MBR
grub-install /dev/sda  # Not partition, whole disk
```

### Kernel Panic / Boot Hang

```bash
# 1. Try previous kernel (GRUB menu → Advanced options)
# 2. Add kernel parameters:
#    acpi=off, nomodeset, nvme.noacpi=1
# 3. Check dmesg from previous boot:
journalctl -b -1 -p err
# Or: rustos-journal -b -1 -p err
```

### Shared Partition Not Mounting

```bash
# Check fstab syntax
findmnt --verify

# Test mount
mount -a

# Check filesystem
fsck /dev/nvme0n1p6

# For exFAT/NTFS: Install drivers
xbps-install -S exfatprogs ntfs-3g
```

---

## Quick Reference

```
TASK                              COMMAND
────────────────────────────────────────────────────────────
Update GRUB                       rustos-boot-update
View UEFI boot order              efibootmgr -v
Set UEFI boot order               efibootmgr -o 0001,0000
Get partition UUIDs               blkid
Mount Windows partition           mount /dev/nvme0n1p2 /mnt
Fix NTFS after hibernation        ntfsfix /dev/nvme0n1p2
Disable Windows Fast Startup      powercfg /h off
Set Windows to UTC time           Reg: RealTimeIsUniversal=1
Set Linux to local time           timedatectl set-local-rtc 1
Reinstall GRUB (UEFI)             grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=RUSTOS
Reinstall GRUB (BIOS)             grub-install /dev/sda
Chainload Windows (UEFI)          chainloader /EFI/Microsoft/Boot/bootmgfw.efi
Chainload Windows (BIOS)          chainloader +1
```

---

## Resources

- [RUSTOS Installation Guide](../installation.md)
- [GRUB Manual](https://www.gnu.org/software/grub/manual/grub.html)
- [efibootmgr](https://github.com/rhboot/efibootmgr)
- [Arch Wiki: Dual Boot](https://wiki.archlinux.org/title/Dual_boot)
- [Ubuntu: UEFI](https://help.ubuntu.com/community/UEFI)
- [Windows BitLocker + Linux](https://github.com/Aorimn/dislocker)