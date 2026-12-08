# RustOS Recovery - Quick Reference Card

## Boot Menu Options

| Option | Description |
|--------|-------------|
| RustOS Recovery Live | Standard live boot |
| RustOS Recovery Live (Toram) | Copy to RAM, eject media |
| RustOS Recovery Live (Debug) | Verbose logging |
| Memory Test (Memtest86+) | RAM diagnostics |
| Rescue Shell | Emergency shell before mount |
| Emergency Shell | Minimal initramfs shell |
| Boot from Local Disk | Chainload local bootloader |

## Recovery Tools

### boot-repair
```bash
# Auto-detect and repair
boot-repair -d /dev/sda

# Specific bootloader
boot-repair -d /dev/sda -p /dev/sda1 -m grub
boot-repair -d /dev/sda -p /dev/sda1 -m systemd-boot
boot-repair -d /dev/sda -p /dev/sda1 -m uefi

# Dry run
boot-repair -d /dev/sda -n
```

### partition-recovery
```bash
# Analyze disk
partition-recovery analyze /dev/sda

# Interactive recovery
partition-recovery recover /dev/sda

# File recovery
partition-recovery photorec /dev/sda /mnt/recovery

# Backup/restore partition table
partition-recovery backup /dev/sda /backup/part.bak
partition-recovery restore /dev/sda /backup/part.bak
```

### fs-repair
```bash
# Auto-detect filesystem
fs-repair /dev/sda2

# Specific filesystem
fs-repair -t ext4 /dev/sda2
fs-repair -t btrfs /dev/sda3
fs-repair -t xfs /dev/sda4
fs-repair -t zfs /dev/sda5
fs-repair -t f2fs /dev/sda6

# Force repair
fs-repair -f /dev/sda2

# Backup superblock first
fs-repair -b /dev/sda2

# Dry run
fs-repair -n /dev/sda2
```

### password-reset
```bash
# Reset root password (prompts for new password)
password-reset -d /dev/sda2

# Reset specific user
password-reset -d /dev/sda2 -u myuser

# Non-interactive
password-reset -d /dev/sda2 -u root -p "newpassword"
```

### pkgdb-recovery
```bash
# Check database
pkgdb-recovery check

# Repair database
pkgdb-recovery repair

# Rebuild from installed packages
pkgdb-recovery rebuild

# Verify all packages
pkgdb-recovery verify

# Backup/restore
pkgdb-recovery backup /backup
pkgdb-recovery restore /backup/xbps-20240101
```

### config-backup
```bash
# Backup /etc
config-backup backup /backup/configs

# Restore
config-backup restore /backup/configs/backup-20240101

# List backups
config-backup list

# Diff with latest backup
config-backup diff

# etckeeper
config-backup etckeeper-init
config-backup etckeeper-commit "message"
config-backup etckeeper-log

# timeshift
config-backup timeshift-create
config-backup timeshift-list
config-backup timeshift-restore <id>
```

### disaster-recovery
```bash
# Create image (compressed)
disaster-recovery create-image -c /dev/sda /backup/system.img

# Restore image
disaster-recovery restore-image /backup/system.img.zst /dev/sda

# Clone disk
disaster-recovery clone-disk /dev/sda /dev/sdb

# Verify image
disaster-recovery verify-image /backup/system.img.zst

# List images
disaster-recovery list-images

# Mount image for inspection
disaster-recovery mount-image /backup/system.img /mnt/inspect
```

### netboot-setup
```bash
# Install PXE server
netboot-setup pxe-install -i eth0 -d /srv/netboot

# Build iPXE
netboot-setup ipxe-build

# Download netboot.xyz
netboot-setup netboot-xyz

# Create custom menu
netboot-setup create-menu

# Serve ISO over HTTP
netboot-setup serve /srv/netboot/http/rustos.iso

# Client config
netboot-setup client-config AA:BB:CC:DD:EE:FF 192.168.1.100
```

### auto-recovery
```bash
# Run playbook
auto-recovery run full-system-recovery.yml

# Run shell script
auto-recovery shell myscript.sh

# List available
auto-recovery list

# Create new playbook
auto-recovery create my-recovery

# Generate inventory
auto-recovery inventory

# Test playbook
auto-recovery test my-playbook.yml
```

## Ansible Playbooks

| Playbook | Purpose |
|----------|---------|
| full-system-recovery.yml | Complete recovery |
| boot-repair.yml | Bootloader only |
| filesystem-repair.yml | Filesystems only |
| password-reset.yml | Passwords only |
| disaster-recovery.yml | Bare metal restore |
| config-backup.yml | Config backup/restore |
| netboot-setup.yml | PXE server setup |
| master-recovery.yml | All tasks combined |

## Common Variables

```yaml
# Inventory variables
target_disk: /dev/sda
target_root_partition: /dev/sda2
target_efi_partition: /dev/sda1
target_user: live

# Vault variables
vault_recovery_root_password: "password"
vault_user_passwords:
  root: "password"
  live: "password"
vault_backup_source: "/backup/system.img.zst"
vault_config_action: "backup"  # or restore, list
vault_restore_source: "/backup/configs/etc-20240101"
vault_restore_pkgdb: "/backup/xbps-20240101"
```

## Keyboard Shortcuts

| Key | Action |
|-----|--------|
| Ctrl+Alt+Del | Reboot |
| Ctrl+Alt+F2-F6 | Switch TTY |
| Tab | GRUB menu completion |
| e | Edit GRUB entry |
| c | GRUB command line |

## Troubleshooting

### Boot Issues
- Try "Rescue Shell" or "Emergency Shell" from GRUB
- Check kernel cmdline: `rd.live.image root=live:CDLABEL=RustOS-Recovery`
- Verify ISO label matches: `blkid -L RustOS-Recovery`

### Network Boot
- Check TFTP: `tftp <server> -c get pxelinux.0`
- Check HTTP: `curl http://<server>:8000/rustos-recovery.iso`
- Verify dnsmasq: `systemctl status dnsmasq`

### Chroot Issues
- Ensure all mounts: proc, sys, dev, dev/pts, run
- Check architecture match
- Verify target has /bin/bash or /bin/sh

## File Locations

| File | Location |
|------|----------|
| Recovery scripts | /usr/local/bin/ |
| Ansible playbooks | /etc/recovery/ansible/ |
| Shell scripts | /etc/recovery/scripts/ |
| Netboot files | /srv/netboot/ |
| Config backups | /var/backups/config/ |
| Package DB backups | /var/backups/xbps/ |
| Disk images | /var/backups/images/ |
| Timeshift snapshots | /timeshift/ |
| etckeeper repo | /etc/.git/ |

## Emergency Commands

```bash
# Mount target system manually
mkdir -p /mnt/target
mount /dev/sda2 /mnt/target
mount /dev/sda1 /mnt/target/boot/efi
for d in proc sys dev dev/pts run; do mount --bind /$d /mnt/target/$d; done
chroot /mnt/target

# Fix GRUB manually
grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=rustos /dev/sda
grub-mkconfig -o /boot/grub/grub.cfg

# Fix systemd-boot manually
bootctl --path=/boot/efi install

# Reset password manually
chroot /mnt/target passwd root

# Check filesystem manually
fsck -y /dev/sda2
btrfsck --repair /dev/sda3
zpool scrub -w poolname
xfs_repair /dev/sda4
```