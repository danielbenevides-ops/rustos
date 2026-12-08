# RustOS Recovery - Troubleshooting Guide

## Build Issues

### Missing Dependencies

```bash
# Void Linux
xbps-install -S mkiso xorriso squashfs-tools grub2 grub2-efi dosfstools \
  e2fsprogs btrfs-progs zfs testdisk photorec ansible

# Arch Linux
pacman -S mkiso xorriso squashfs-tools grub efibootmgr dosfstools \
  e2fsprogs btrfs-progs zfs-utils testdisk photorec ansible

# Debian/Ubuntu
apt install mkiso xorriso squashfs-tools grub-efi-amd64 grub-pc \
  dosfstools e2fsprogs btrfs-progs zfsutils-linux testdisk photorec ansible

# Fedora
dnf install mkiso xorriso squashfs-tools grub2-efi-x64 grub2-pc \
  dosfstools e2fsprogs btrfs-progs zfs testdisk photorec ansible
```

### Kernel Not Found

```bash
# The build script looks for kernel in:
# 1. $BUILD_DIR/rootfs/boot/vmlinuz*
# 2. /boot/vmlinuz-*

# Solution: Install kernel in chroot
xbps-install -S -r $BUILD_DIR/rootfs linux
```

### GRUB/EFI Files Missing

```bash
# Install GRUB packages in chroot
xbps-install -S -r $BUILD_DIR/rootfs grub grub-x86_64-efi grub-i386-pc

# Copy EFI binaries manually
cp /usr/lib/grub/x86_64-efi/grubx64.efi $BUILD_DIR/iso/efi/boot/bootx64.efi
cp /usr/lib/grub/i386-pc/cdboot.img $BUILD_DIR/iso/boot/grub/
```

### SquashFS Creation Fails

```bash
# Check disk space
df -h /tmp

# Increase work directory space
export BUILD_DIR=/path/to/large/disk/rustos-recovery-build

# Use lower compression
mksquashfs $BUILD_DIR/rootfs $BUILD_DIR/live/filesystem.squashfs -comp zstd -Xcompression-level 3
```

### ISO Creation Fails

```bash
# Check xorriso version
xorriso -version

# Use mkisofs compatibility mode
xorriso -as mkisofs ...

# Debug: create ISO step by step
mkdir -p test_iso/boot/grub test_iso/efi/boot test_iso/live
cp kernel test_iso/live/vmlinuz
cp initramfs test_iso/live/initramfs.img
cp squashfs test_iso/live/filesystem.squashfs
# ... copy GRUB files ...
xorriso -as mkisofs -o test.iso test_iso
```

## Runtime Issues

### Boot Failures

#### "Could not find live filesystem"
```
Error: ERROR: Could not find live filesystem
```
**Solutions:**
1. Check ISO label matches: `blkid -L RustOS-Recovery`
2. Verify squashfs exists: `ls -la /live/live/filesystem.squashfs`
3. Try toram mode: Boot with "RustOS Recovery Live (Toram)"
4. Check kernel cmdline: `rd.live.image root=live:CDLABEL=RustOS-Recovery`

#### "No bootable device"
```
Error: No bootable device found
```
**Solutions:**
1. Verify USB was written correctly: `dd if=rustos-recovery.iso of=/dev/sdX bs=4M status=progress`
2. Check BIOS/UEFI boot order
3. Disable Secure Boot in BIOS
4. Try both UEFI and Legacy/CSM modes

#### Black screen / hangs at boot
**Solutions:**
1. Try "Debug" boot option
2. Add kernel parameters: `nomodeset`, `vga=normal`, `console=ttyS0`
3. Check if GPU requires proprietary firmware
4. Try toram mode

### Tool Issues

#### boot-repair: "grub-install: command not found"
```bash
# Install GRUB in live environment
xbps-install -S grub grub-x86_64-efi grub-i386-pc

# Or use full path
/usr/sbin/grub-install ...
```

#### boot-repair: "efibootmgr: EFI variables not supported"
```bash
# Check if booted in UEFI mode
ls /sys/firmware/efi/efivars/

# If empty, not in UEFI mode
# Use BIOS GRUB instead
boot-repair -d /dev/sda -m grub
```

#### partition-recovery: "testdisk: cannot open device"
```bash
# Run as root
sudo partition-recovery analyze /dev/sda

# Check device exists
lsblk /dev/sda

# Unmount all partitions first
umount /dev/sda*
```

#### fs-repair: "superblock could not be read"
```bash
# Try alternate superblocks (ext4)
fsck -b 32768 /dev/sda2
fsck -b 98304 /dev/sda2

# For btrfs
btrfs rescue super-recover /dev/sda2

# For XFS
xfs_repair -L /dev/sda2  # Force log zero
```

#### password-reset: "chroot: failed to run command"
```bash
# Check architecture match
uname -m
file /mnt/target/bin/bash

# Ensure all mounts
for d in proc sys dev dev/pts run; do
  mount --bind /$d /mnt/target/$d
done

# Check shell exists
ls -la /mnt/target/bin/bash /mnt/target/bin/sh
```

#### pkgdb-recovery: "xbps-pkgdb: database locked"
```bash
# Remove lock file
rm -f /var/db/xbps/lock

# Or specify different root
xbps-pkgdb -r /mnt/target -f
```

#### config-backup: "etckeeper: not initialized"
```bash
# Initialize etckeeper
cd /etc && etckeeper init && etckeeper commit "Initial commit"

# Or use tar backup instead
config-backup -c backup /backup/configs
```

#### disaster-recovery: "dd: no space left on device"
```bash
# Check destination space
df -h /mnt/backup

# Use compression
disaster-recovery create-image -c /dev/sda /mnt/backup/system.img

# Split image
dd if=/dev/sda bs=4M | split -b 4G - /mnt/backup/system.img.part
```

#### netboot-setup: "dnsmasq: failed to start"
```bash
# Check port conflicts
ss -tulpn | grep :67
ss -tulpn | grep :69

# Check config syntax
dnsmasq --test -C /etc/dnsmasq.d/pxe.conf

# Check interface exists
ip link show eth0
```

#### auto-recovery: "ansible: command not found"
```bash
# Install ansible
xbps-install -S ansible

# Or use python venv
python3 -m venv /opt/ansible
/opt/ansible/bin/pip install ansible
PATH=/opt/ansible/bin:$PATH
```

### Network Boot Issues

#### PXE Client Times Out
```
PXE-E53: No boot filename received
```
**Solutions:**
1. Check DHCP server running: `systemctl status dnsmasq`
2. Verify TFTP root: `ls /srv/netboot/tftp/pxelinux.0`
3. Check firewall: `firewall-cmd --add-service=tftp --add-service=dhcp`
4. Verify dnsmasq config: `dnsmasq --test`

#### iPXE: "Could not boot: Connection timed out"
**Solutions:**
1. Check HTTP server: `curl http://<server>:8000/rustos-recovery.iso`
2. Verify nginx running: `systemctl status nginx`
3. Check firewall port 8000
4. Verify IP in iPXE script matches server

#### netboot.xyz: "Failed to download"
**Solutions:**
1. Check internet connectivity from client
2. Verify netboot.xyz files: `ls /srv/netboot/tftp/netboot.xyz/`
3. Try local netboot.xyz mirror

### Ansible Issues

#### "Permission denied" on target
```bash
# Check SSH access
ssh root@<target>

# Use password auth
ansible-playbook -i inventory.yml playbook.yml --ask-pass

# Or copy SSH key
ssh-copy-id root@<target>
```

#### "Failed to connect to the host via ssh"
```bash
# Check target IP in inventory
# Check SSH port
# Check firewall on target
```

#### "Variable vault_xxx not defined"
```bash
# Create vault file
ansible-vault create vault.yml

# Run with vault
ansible-playbook -i inventory.yml playbook.yml --ask-vault-pass

# Or specify vault file
ansible-playbook -i inventory.yml playbook.yml --vault-password-file .vault_pass
```

## Performance Tuning

### Faster ISO Build
```bash
# Use tmpfs for build directory
mount -t tmpfs -o size=8G tmpfs /tmp/rustos-recovery-build

# Parallel compression
export XZ_OPT="-T0"
mksquashfs ... -comp xz

# Or zstd with multiple threads
mksquashfs ... -comp zstd -Xcompression-level 19 -Xdict-size 100%
```

### Faster Network Boot
```bash
# Enable nginx gzip
gzip on;
gzip_types application/octet-stream;

# Use local mirror for netboot.xyz
# Pre-download all ISOs to HTTP root
```

### Memory Usage
```bash
# For low memory systems, use toram carefully
# Minimum: 2GB RAM for toram mode
# Standard: 512MB for normal live boot
```

## Debugging

### Enable Debug Logging
```bash
# Boot with debug option
# Or add to kernel cmdline:
rd.debug loglevel=7

# Check logs in live system
journalctl -f
dmesg -w
```

### Shell Access
```bash
# From GRUB, select "Rescue Shell" or "Emergency Shell"
# Or add to kernel cmdline:
rd.break=pre-mount
rd.break=initqueue
```

### Inspect Initramfs
```bash
# Extract initramfs
mkdir -p /tmp/initramfs
cd /tmp/initramfs
zstd -d < /path/to/initramfs.img | cpio -idmv

# Check contents
find . -type f | head -50
```

### Network Debugging
```bash
# Check interfaces
ip addr show
ip route show

# Test connectivity
ping -c 3 8.8.8.8
ping -c 3 <gateway>

# Check DNS
cat /etc/resolv.conf
dig example.com
```

## Common Error Codes

| Code | Meaning | Solution |
|------|---------|----------|
| PXE-E53 | No boot filename | Check dnsmasq dhcp-boot |
| PXE-E32 | TFTP open timeout | Check TFTP server/firewall |
| PXE-M0F | Exiting PXE ROM | Check boot order in BIOS |
| GRUB error 15 | File not found | Check kernel/initrd paths |
| GRUB error 17 | Cannot mount | Check root= parameter |
| kernel panic | VFS unable to mount | Check root= and initrd |

## Getting Help

1. Check logs: `journalctl -u <service>`
2. Run tools with `--help` flag
3. Try debug boot option
4. Check GitHub issues
5. Provide: ISO version, hardware specs, error messages, steps to reproduce