# RustOS Recovery ISO - Build Guide

## Overview

This guide covers building the RustOS Recovery Live ISO from source using either the provided build script or mkiso directly.

## Prerequisites

### Build Host Requirements

- **OS**: Linux (Void Linux recommended, but any distro works)
- **Architecture**: x86_64
- **Disk Space**: 10GB+ free in build directory
- **Memory**: 4GB+ RAM recommended
- **Network**: Internet access for package downloads

### Required Packages

#### Void Linux (Recommended)
```bash
xbps-install -S \
  mkiso xorriso squashfs-tools \
  grub grub-x86_64-efi grub-i386-pc \
  dosfstools e2fsprogs btrfs-progs zfs \
  testdisk photorec \
  ansible python3-paramiko python3-jinja2 python3-yaml \
  git curl wget
```

#### Arch Linux
```bash
pacman -S \
  mkiso xorriso squashfs-tools \
  grub efibootmgr \
  dosfstools e2fsprogs btrfs-progs zfs-utils \
  testdisk photorec \
  ansible python-paramiko python-jinja python-yaml \
  git curl wget
```

#### Debian/Ubuntu
```bash
apt update && apt install \
  mkiso xorriso squashfs-tools \
  grub-efi-amd64 grub-pc \
  dosfstools e2fsprogs btrfs-progs zfsutils-linux \
  testdisk photorec \
  ansible python3-paramiko python3-jinja2 python3-yaml \
  git curl wget
```

#### Fedora/RHEL
```bash
dnf install \
  mkiso xorriso squashfs-tools \
  grub2-efi-x64 grub2-pc \
  dosfstools e2fsprogs btrfs-progs zfs \
  testdisk photorec \
  ansible python3-paramiko python3-jinja2 python3-yaml \
  git curl wget
```

## Build Methods

### Method 1: Build Script (Recommended)

```bash
cd recovery
chmod +x build-recovery-iso.sh
./build-recovery-iso.sh
```

**Options:**
```bash
# Custom output directory
OUTPUT_DIR=/path/to/output ./build-recovery-iso.sh

# Custom version
ISO_VERSION=2.0.0 ./build-recovery-iso.sh

# Keep build directory for debugging
CLEANUP=false ./build-recovery-iso.sh
```

### Method 2: mkiso Direct

```bash
# Using the mkiso profile
mkiso -p profiles/recovery.mkiso

# With custom options
mkiso -p profiles/recovery.mkiso \
  -o /custom/output/dir \
  -v 2.0.0
```

### Method 3: Manual Step-by-Step

```bash
# 1. Create build directories
BUILD_DIR=/tmp/rustos-recovery-build
mkdir -p $BUILD_DIR/{rootfs,boot/grub,efi/boot,live,initramfs}

# 2. Bootstrap base system (Void Linux example)
xbps-install -S -r $BUILD_DIR/rootfs -R https://repo-default.voidlinux.org/current \
  base-system base-files busybox glibc linux-firmware linux grub grub-x86_64-efi grub-i386-pc \
  e2fsprogs btrfs-progs xfsprogs f2fs-tools dosfstools zfs \
  testdisk photorec fdisk parted gdisk smartmontools \
  iproute2 iputils dhcpcd wpa_supplicant networkmanager openssh curl wget nmap tcpdump \
  vim nano less tree htop iotop lsof strace \
  tar gzip bzip2 xz zstd lz4 p7zip unzip rsync \
  chroot pwgen cracklib shadow util-linux cryptsetup lvm2 mdadm \
  xbps xbps-devel etckeeper git timeshift \
  ansible python3 python3-paramiko python3-jinja2 python3-yaml \
  dnsmasq tftp-hpa syslinux ipxe nginx-light \
  lshw dmidecode pciutils usbutils hwdata \
  glibc-locales terminus-font kbd man-pages info

# 3. Run chroot setup
cat > /tmp/chroot-setup.sh <<'EOF'
# ... chroot setup commands from profile ...
EOF
chmod +x /tmp/chroot-setup.sh
xchroot $BUILD_DIR/rootfs /tmp/chroot-setup.sh

# 4. Copy recovery scripts
mkdir -p $BUILD_DIR/rootfs/usr/local/bin
cp scripts/* $BUILD_DIR/rootfs/usr/local/bin/
chmod +x $BUILD_DIR/rootfs/usr/local/bin/*

# 5. Create initramfs
cd $BUILD_DIR/initramfs
# ... create initramfs structure ...
find . | cpio -o -H newc | zstd -T0 > $BUILD_DIR/rootfs/boot/initramfs.img

# 6. Create squashfs
mksquashfs $BUILD_DIR/rootfs $BUILD_DIR/live/filesystem.squashfs -comp zstd -Xcompression-level 19 -b 1M -noappend

# 7. Create GRUB config
mkdir -p $BUILD_DIR/rootfs/boot/grub $BUILD_DIR/rootfs/efi/boot
# ... create grub.cfg ...

# 8. Create ISO
mkdir -p $BUILD_DIR/iso/{live,boot/grub,efi/boot}
cp $BUILD_DIR/rootfs/boot/vmlinuz* $BUILD_DIR/iso/live/vmlinuz
cp $BUILD_DIR/rootfs/boot/initramfs.img $BUILD_DIR/iso/live/
cp $BUILD_DIR/live/filesystem.squashfs $BUILD_DIR/iso/live/
cp -r $BUILD_DIR/rootfs/boot/grub $BUILD_DIR/iso/boot/
cp -r $BUILD_DIR/rootfs/efi/boot $BUILD_DIR/iso/efi/

# Copy UEFI bootloader
cp /usr/lib/grub/x86_64-efi/grubx64.efi $BUILD_DIR/iso/efi/boot/bootx64.efi

# Create BIOS boot image
grub-mkimage -O i386-pc -o $BUILD_DIR/iso/boot/grub/i386-pc/core.img \
  -p "(cd0)/boot/grub" iso9660 biosdisk ext2 fat part_msdos part_gpt normal configfile linux loopback search search_label search_fs_uuid
cat /usr/lib/grub/i386-pc/cdboot.img $BUILD_DIR/iso/boot/grub/i386-pc/core.img > $BUILD_DIR/iso/boot/grub/bios.img

# Create ISO
xorriso -as mkisofs \
  -iso-level 3 -full-iso9660-filenames \
  -volid "RustOS-Recovery" \
  -eltorito-boot boot/grub/bios.img \
  -eltorito-catalog boot/grub/boot.cat \
  -no-emul-boot -boot-load-size 4 -boot-info-table \
  -eltorito-alt-boot \
  -eltorito-boot efi/boot/bootx64.efi \
  -eltorito-catalog efi/boot/boot.cat \
  -no-emul-boot \
  -isohybrid-gpt-basdat -isohybrid-apm-hfsplus \
  -output rustos-recovery.iso \
  $BUILD_DIR/iso
```

## Customization

### Adding Packages

Edit `profiles/recovery.mkiso` in the `[bootstrap]` section:

```ini
packages = [
    "existing-package",
    "new-package",           # Add here
    "another-package",
]
```

### Custom Kernel Parameters

Edit `[initramfs]` section:

```ini
kernel_cmdline = "rd.live.image root=live:CDLABEL=RustOS-Recovery quiet loglevel=3 your_param=value"
```

### Custom GRUB Menu

Edit `[iso.grub_config]` section:

```ini
grub_config = """
# Custom GRUB config
menuentry "Custom Entry" {
    linux /live/vmlinuz custom_param=value
    initrd /live/initramfs.img
}
"""
```

### Adding Files to ISO

Use hooks in `[hooks]` section:

```ini
pre_build = """
# Copy custom files
cp /path/to/custom/file $BUILD_DIR/iso/custom/
"""

post_build = """
# Custom post-processing
echo "Build complete"
"""
```

### Custom Recovery Scripts

Add scripts to `scripts/` directory - they're automatically copied to `/usr/local/bin/` in the ISO.

```bash
# Create new tool
cat > scripts/my-tool.sh <<'EOF'
#!/bin/bash
# My custom recovery tool
echo "Hello from my-tool!"
EOF
chmod +x scripts/my-tool.sh
```

### Branding

```ini
[global]
name = "my-recovery"
version = "1.0.0"

[iso]
label = "MY-RECOVERY"
publisher = "My Project"
application = "My Recovery Live ISO"
volume_id = "MY-RECOVERY"
```

## Build Output

### Expected Files

```
iso/
├── rustos-recovery-1.0.0-20240115.iso
├── SHA256SUMS
├── SHA512SUMS
└── rustos-recovery-1.0.0-20240115.iso.asc  # If GPG key available
```

### ISO Contents

```
rustos-recovery.iso/
├── boot/
│   ├── grub/
│   │   ├── grub.cfg
│   │   ├── bios.img
│   │   ├── fonts/
│   │   └── i386-pc/
│   └── vmlinuz -> live/vmlinuz
├── efi/
│   └── boot/
│       ├── bootx64.efi
│       └── grub.cfg
├── live/
│   ├── vmlinuz
│   ├── initramfs.img
│   └── filesystem.squashfs
└── memtest86+/
    └── memtest.bin
```

## Testing the ISO

### QEMU/KVM (BIOS)
```bash
qemu-system-x86_64 \
  -m 2G \
  -cdrom iso/rustos-recovery-1.0.0-20240115.iso \
  -boot d
```

### QEMU/KVM (UEFI)
```bash
# Install OVMF
# Void: xbps-install -S edk2-ovmf
# Arch: pacman -S edk2-ovmf
# Debian: apt install ovmf

qemu-system-x86_64 \
  -m 2G \
  -bios /usr/share/edk2/ovmf/OVMF_CODE.fd \
  -cdrom iso/rustos-recovery-1.0.0-20240115.iso \
  -boot d
```

### VirtualBox
1. Create new VM (Linux, Other Linux 64-bit)
2. 2GB RAM minimum
3. Attach ISO to optical drive
4. Enable EFI in System → Motherboard for UEFI test

### Physical Hardware
```bash
# Write to USB (REPLACE /dev/sdX with your USB device!)
sudo dd if=iso/rustos-recovery-1.0.0-20240115.iso of=/dev/sdX bs=4M status=progress conv=fsync
sudo sync
```

## Verification

### Checksums
```bash
# Verify SHA256
sha256sum -c SHA256SUMS

# Verify SHA512
sha512sum -c SHA512SUMS

# Verify GPG signature
gpg --verify rustos-recovery-1.0.0-20240115.iso.asc
```

### ISO Inspection
```bash
# List ISO contents
xorriso -indev iso/rustos-recovery-1.0.0-20240115.iso -ls /

# Extract specific file
xorriso -indev iso/rustos-recovery-1.0.0-20240115.iso -extract /live/vmlinuz /tmp/vmlinuz

# Check boot catalog
xorriso -indev iso/rustos-recovery-1.0.0-20240115.iso -boot_image any print_system_area
```

## Troubleshooting Build

### Build Directory Cleanup
```bash
# If build fails, clean up
sudo rm -rf /tmp/rustos-recovery-build

# Or set custom build dir
export BUILD_DIR=/home/user/build/rustos-recovery
```

### Permission Issues
```bash
# Some commands need sudo
# The build script uses sudo for:
# - mount/umount
# - grub-install
# - xorriso (sometimes)

# Run with sudo if needed
sudo ./build-recovery-iso.sh
```

### Network Issues
```bash
# If package download fails
# Check repository URLs in profile
# Use local mirror
sed -i 's|repo-default.voidlinux.org|my-mirror.example.com|g' profiles/recovery.mkiso
```

## Advanced Builds

### Multi-Architecture
```bash
# Build for different arch (requires cross-compilation setup)
# Not currently supported in profile
```

### Minimal ISO
```bash
# Reduce package list in profile
# Remove: ansible, networkmanager, timeshift, docs, extra tools
# Target: ~300MB ISO
```

### Developer ISO
```bash
# Add development tools
packages += [
    "gcc", "clang", "make", "cmake", "ninja",
    "rust", "cargo", "go", "nodejs",
    "git", "git-lfs",
    "gdb", "valgrind", "strace",
    "vim", "neovim", "emacs-nox",
]
```

## CI/CD Integration

### GitHub Actions Example
```yaml
name: Build Recovery ISO

on:
  push:
    tags: ['v*']
  workflow_dispatch:

jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      
      - name: Install dependencies
        run: |
          sudo apt update
          sudo apt install -y mkiso xorriso squashfs-tools \
            grub-efi-amd64 grub-pc dosfstools \
            e2fsprogs btrfs-progs zfsutils-linux \
            testdisk photorec ansible
      
      - name: Build ISO
        run: |
          cd recovery
          chmod +x build-recovery-iso.sh
          ./build-recovery-iso.sh
      
      - name: Upload artifact
        uses: actions/upload-artifact@v4
        with:
          name: rustos-recovery-iso
          path: recovery/iso/*.iso
      
      - name: Create release
        if: startsWith(github.ref, 'refs/tags/')
        uses: softprops/action-gh-release@v1
        with:
          files: recovery/iso/*.iso
```

## Distribution

### GPG Signing
```bash
# Generate key (one time)
gpg --full-generate-key

# Sign ISO
gpg --detach-sign --armor iso/rustos-recovery-1.0.0-20240115.iso

# Verify
gpg --verify iso/rustos-recovery-1.0.0-20240115.iso.asc
```

### Checksum Files
```bash
# Generate (done automatically in post_build hook)
cd iso
sha256sum *.iso > SHA256SUMS
sha512sum *.iso > SHA512SUMS
```

### PXE Deployment
```bash
# Copy to PXE server
scp iso/rustos-recovery-1.0.0-20240115.iso user@pxe-server:/srv/netboot/http/
ssh user@pxe-server "cd /srv/netboot && netboot-setup create-menu"
```

## Maintenance

### Updating Base System
```bash
# Rebuild with updated packages
./build-recovery-iso.sh

# Or update specific packages in chroot
xchroot $BUILD_DIR/rootfs xbps-install -Su
```

### Adding Security Patches
```bash
# Monitor Void Linux security advisories
# Rebuild when kernel/glibc updates available
```

### Version Management
```bash
# Update version in profile
sed -i 's/version = "1.0.0"/version = "1.1.0"/' profiles/recovery.mkiso

# Or via environment
ISO_VERSION=1.1.0 ./build-recovery-iso.sh
```