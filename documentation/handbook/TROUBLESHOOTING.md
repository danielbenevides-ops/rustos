# Troubleshooting Guide

## Overview

Common issues and debug procedures for RUSTOS.

---

## Boot Issues

### Kernel Panic at Boot

| Symptom | Cause | Solution |
|---------|-------|----------|
| `VFS: Unable to mount root fs` | Wrong root= parameter | Check `root=` in GRUB, verify UUID/LABEL |
| `No init found` | init=/sbin/init missing | Add `init=/sbin/init` to kernel cmdline |
| `Failed to execute /sbin/init` | runit not installed / broken | Reinstall `base-system`, check `/sbin/init` symlink |
| `dracut: FATAL: Don't know how to handle 'root=live:...'` | Missing dracut live module | Regenerate initramfs: `dracut --force --hostonly` |

**Debug Steps:**
```bash
# 1. At GRUB menu, press 'e' to edit
# 2. Add to kernel line: loglevel=7 debug ignore_loglevel rd.debug
# 3. Press Ctrl+x to boot
# 4. Capture output: dmesg -T > /tmp/boot.log
```

### Bootloader Issues

| Issue | Solution |
|-------|----------|
| GRUB not showing | `grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=RUSTOS` |
| UEFI boot fails | Check Secure Boot disabled, verify `/boot/efi/EFI/RUSTOS/grubx64.efi` exists |
| BIOS boot fails | `grub-install --target=i386-pc /dev/sdX` |
| ISOLINUX fails | Verify `isolinux.bin` and `ldlinux.c32` on ISO |

### Initramfs Issues

```bash
# Regenerate initramfs
dracut --force --hostonly --kver 6.12.11_1

# Include specific modules
dracut --force --add "lvm crypt dm" --kver 6.12.11_1

# Debug initramfs contents
lsinitrd /boot/initramfs-6.12.11_1.img | head -50
```

---

## Service Management (runit)

### Service Won't Start

```bash
# Check service status
sv status /etc/sv/dhcpcd

# Check logs
tail -f /var/log/dhcpcd/current

# Run manually to see output
/etc/sv/dhcpcd/run

# Common issues:
# - Missing dependencies (network, dbus, etc.)
# - Permission denied (check run script executable)
# - Already running (check pid file in supervise/)
# - Port already in use
```

### Service Stuck in "down" State

```bash
# Check supervise directory
ls -la /etc/sv/dhcpcd/supervise/

# Remove stale lock
rm -f /etc/sv/dhcpcd/supervise/lock

# Force restart
sv force-stop /etc/sv/dhcpcd
sv start /etc/sv/dhcpcd
```

### Service Restarting Repeatedly

```bash
# Check finish script
cat /etc/sv/dhcpcd/finish

# Check for OOM
dmesg -T | grep -i "out of memory"

# Check exit code
sv status /etc/sv/dhcpcd
# Look for "exit code" in output
```

### Enable/Disable Services

```bash
# Enable
ln -s /etc/sv/dhcpcd /etc/runit/runsvdir/default/

# Disable
rm /etc/runit/runsvdir/default/dhcpcd

# List enabled
ls -l /etc/runit/runsvdir/default/

# Check all
sv status /etc/runit/runsvdir/default/*
```

---

## Package Management (XBPS)

### Signature Verification Failed

```bash
# Refresh keys
xbps-install -S

# Manual key refresh
xbps-install -S void-repo-main

# Check keyring
ls -la /var/db/xbps/keys/

# If corrupted
rm -rf /var/db/xbps/keys/*
xbps-install -S
```

### Transaction Lock Held

```bash
# Check if xbps running
ps aux | grep xbps

# If no xbps process, remove lock
rm -f /var/db/xbps/lock

# Never remove if xbps is running!
```

### Broken Dependencies

```bash
# Check for broken deps
xbps-pkgdb -d

# Fix
xbps-pkgdb -d && xbps-install -f $(xbps-query -l | awk '{print $2}')

# Force reconfigure all
xbps-reconfigure -fa
```

### Repository Metadata Corrupted

```bash
# Clean and resync
rm -rf /var/db/xbps/repo-*
xbps-install -S
```

### Package Not Found

```bash
# Update repo data
xbps-install -S

# Check repos enabled
xbps-query --list-repos

# Search remote
xbps-query -Rs package_name
```

### Conflicting Packages

```bash
# Show conflicts
xbps-query -C

# Resolve by removing conflict
xbps-remove conflicting_package
xbps-install desired_package
```

### Disk Full During Install

```bash
# Clean cache
xbps-remove -Oo
rm -rf /var/cache/xbps/*

# Check space
df -h /var/cache/xbps
df -h /
```

---

## Network Issues

### No Network After Boot

```bash
# Check interface
ip link show

# Start dhcpcd manually
dhcpcd -B eth0

# Check service
sv status dhcpcd
sv up dhcpcd

# Static IP
ip addr add 192.168.1.100/24 dev eth0
ip route add default via 192.168.1.1
echo "nameserver 1.1.1.1" > /etc/resolv.conf
```

### WiFi Not Working

```bash
# Check hardware
lspci -k | grep -A 3 -i network
lsusb | grep -i wireless

# Check driver
dmesg -T | grep -i firmware

# Install firmware
xbps-install -S linux-firmware

# Configure wpa_supplicant
wpa_passphrase "SSID" "password" >> /etc/wpa_supplicant/wpa_supplicant.conf
sv up wpa_supplicant
```

### DNS Issues

```bash
# Check resolv.conf
cat /etc/resolv.conf

# Test resolution
dig @1.1.1.1 google.com
nslookup google.com

# Use systemd-resolved (if installed)
systemctl --user status systemd-resolved
```

### Firewall Blocking

```bash
# Check nftables
nft list ruleset

# Check iptables
iptables -L -n -v

# Temporarily disable
nft flush ruleset
# or
iptables -F
```

---

## Filesystem Issues

### Root Filesystem Read-Only

```bash
# Check mount options
mount | grep " / "

# Remount rw
mount -o remount,rw /

# Check fstab
cat /etc/fstab

# Check for errors
dmesg -T | grep -i -e ext4 -e btrfs -e xfs -e error
```

### Btrfs Issues

```bash
# Check filesystem
btrfs check /dev/nvme0n1p2

# Repair (CAREFUL!)
btrfs check --repair /dev/nvme0n1p2

# Balance
btrfs balance start -dusage=5 /

# Scrub
btrfs scrub start /
btrfs scrub status /
```

### LVM Issues

```bash
# Scan
lvscan
vgscan
pvscan

# Activate
vgchange -ay

# Check
lvdisplay
vgdisplay
pvdisplay
```

### LUKS Issues

```bash
# Open manually
cryptsetup open /dev/nvme0n1p2 cryptroot

# Check status
cryptsetup status cryptroot

# Add key
cryptsetup luksAddKey /dev/nvme0n1p2

# Remove key
cryptsetup luksRemoveKey /dev/nvme0n1p2
```

---

## Desktop Environment (niri/Wayland)

### niri Won't Start

```bash
# Check Wayland session
echo $WAYLAND_DISPLAY
echo $XDG_SESSION_TYPE

# Check GPU driver
lspci -k | grep -A 3 -i vga
dmesg -T | grep -i -e drm -e amdgpu -e i915 -e nouveau

# Start manually for logs
niri 2>&1 | tee /tmp/niri.log

# Check compositor
loginctl session-status
```

### Waybar Not Showing

```bash
# Test config syntax
waybar -c ~/.config/waybar/config -s ~/.config/waybar/style.css

# Check for errors in output
waybar 2>&1

# Common issues:
# - JSON syntax error in config
# - Missing module (network interface name wrong)
# - CSS syntax error
```

### Applications Not Themed

```bash
# GTK
gtk3-demo
gtk4-demo

# Check env vars
env | grep -i gtk
env | grep -i qt

# Qt
qt6ct
```

### Screen Tearing

```bash
# Check compositor vsync
# niri config: animations { enabled true }

# Force vsync for specific app
# env vblank_mode=0 application

# Check driver
# AMD: amdgpu.vsync=1
# Intel: i915.enable_psr=0
```

---

## Audio Issues

### No Sound

```bash
# Check PipeWire
systemctl --user status pipewire
systemctl --user status wireplumber

# Restart
systemctl --user restart pipewire wireplumber

# Check devices
wpctl status

# Set default
wpctl set-default <id>

# Volume
wpctl set-volume @DEFAULT_AUDIO_SINK@ 50%
wpctl set-mute @DEFAULT_AUDIO_SINK@ 0
```

### Microphone Not Working

```bash
# Check input
wpctl status | grep -A 10 "Sources"

# Set default source
wpctl set-default <source_id>

# Unmute
wpctl set-mute @DEFAULT_AUDIO_SOURCE@ 0
```

---

## Performance Issues

### High CPU Usage

```bash
# Identify process
htop
top

# Check for runaway service
sv status /etc/runit/runsvdir/default/*

# Check interrupts
watch -n 1 cat /proc/interrupts
```

### High Memory Usage

```bash
# Check memory
free -h

# Check per-process
ps aux --sort=-%mem | head

# Check slab
cat /proc/slabinfo | sort -k3 -nr | head

# Drop caches (temporary)
echo 3 > /proc/sys/vm/drop_caches
```

### Slow Boot

```bash
# Analyze boot
systemd-analyze  # if systemd
# For runit:
# Check stage 1 scripts
ls -la /etc/runit/core-services/
# Time each
time /etc/runit/1
time /etc/runit/2
```

---

## Kernel Issues

### Module Not Loading

```bash
# Check module exists
ls /lib/modules/$(uname -r)/kernel/drivers/

# Load manually
modprobe module_name

# Check dependencies
modinfo module_name

# Check blacklist
cat /etc/modprobe.d/*.conf
grep -r "blacklist" /etc/modprobe.d/
```

### Hardware Not Detected

```bash
# PCI
lspci -nn
lspci -k

# USB
lsusb -t
lsusb -v

# Check kernel config
zcat /proc/config.gz | grep CONFIG_*MODULE_NAME*
```

---

## Recovery Procedures

### Single User Mode

```bash
# At GRUB menu:
# 1. Press 'e' on boot entry
# 2. Add to kernel line: single
# 3. Press Ctrl+x

# Or: rd.break (dracut emergency shell)
```

### Emergency Shell (dracut)

```bash
# At GRUB: add rd.break to kernel line
# In shell:
mount -o remount,rw /sysroot
chroot /sysroot
# Fix issues
exit
reboot
```

### Chroot from Live ISO

```bash
# 1. Boot live ISO
# 2. Mount target
mount /dev/nvme0n1p2 /mnt
mount /dev/nvme0n1p1 /mnt/boot/efi

# 3. Bind mounts
for d in dev proc sys run; do mount --rbind /$d /mnt/$d; done

# 4. Chroot
xchroot /mnt

# 5. Fix issues
# - Reinstall bootloader
# - Regenerate initramfs
# - Fix fstab
# - Reset passwords

# 6. Exit and reboot
exit
umount -R /mnt
reboot
```

### Reinstall Bootloader

```bash
# In chroot
grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=RUSTOS
update-grub

# For BIOS
grub-install --target=i386-pc /dev/nvme0n1
update-grub
```

### Regenerate Initramfs

```bash
# In chroot
dracut --force --hostonly --kver $(uname -r)
# or specific version
dracut --force --hostonly --kver 6.12.11_1
```

---

## Debug Commands Reference

### System Information

```bash
# Kernel
uname -a
cat /proc/version

# Distribution
cat /etc/os-release

# Hardware
lscpu
lsmem
lsblk -f
lspci -nn
lsusb

# Boot
cat /proc/cmdline
dmesg -T | head -50
```

### Logs

```bash
# Kernel
dmesg -T
dmesg -T -l err,warn
journalctl -k  # if systemd-journald

# Services
sv status /etc/runit/runsvdir/default/*
tail -f /var/log/*/current

# XBPS
cat /var/log/xbps.log

# Auth
cat /var/log/auth.log
```

### Network Debug

```bash
# Interfaces
ip addr show
ip link show
ip route show

# Connections
ss -tuln
ss -s

# DNS
cat /etc/resolv.conf
dig google.com
resolvectl status

# Firewall
nft list ruleset
iptables -L -n -v
```

### Package Debug

```bash
# Database
xbps-pkgdb -a
xbps-query -l

# Repos
xbps-query --list-repos
ls -la /var/db/xbps/repo-*

# Cache
ls -la /var/cache/xbps/
```

---

## Getting Help

### Before Reporting

1. **Search** existing issues
2. **Collect** relevant logs
3. **Describe** steps to reproduce
4. **Include** system info (`uname -a`, `cat /etc/os-release`)

### Log Collection Script

```bash
#!/bin/bash
# collect-logs.sh

OUTDIR="/tmp/rustos-logs-$(date +%s)"
mkdir -p "$OUTDIR"

# System
uname -a > "$OUTDIR/uname.txt"
cat /etc/os-release > "$OUTDIR/os-release.txt"
cat /proc/cmdline > "$OUTDIR/cmdline.txt"
dmesg -T > "$OUTDIR/dmesg.txt"
lsblk -f > "$OUTDIR/lsblk.txt"
lspci -nn > "$OUTDIR/lspci.txt"

# Services
sv status /etc/runit/runsvdir/default/* > "$OUTDIR/services.txt" 2>&1

# Network
ip addr show > "$OUTDIR/ip-addr.txt"
ip route show > "$OUTDIR/ip-route.txt"
cat /etc/resolv.conf > "$OUTDIR/resolv.conf"

# Packages
xbps-query -l > "$OUTDIR/packages.txt"
xbps-query --list-repos > "$OUTDIR/repos.txt"
xbps-pkgdb -a > "$OUTDIR/pkgdb-audit.txt" 2>&1

# Logs
cp -r /var/log/*/current "$OUTDIR/service-logs/" 2>/dev/null || true
cp /var/log/xbps.log "$OUTDIR/" 2>/dev/null || true

# Compress
tar -czf "$OUTDIR.tar.gz" -C "$(dirname "$OUTDIR")" "$(basename "$OUTDIR")"
echo "Logs saved to $OUTDIR.tar.gz"
```

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*