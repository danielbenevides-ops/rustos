# RustOS Recovery Toolkit

A comprehensive system recovery Live ISO with all essential repair tools integrated.

## Features

### 1. Live ISO with Repair Tools
- Minimal Void Linux base with musl/glibc variants
- All recovery tools pre-installed
- Auto-starts interactive menu on tty1
- Supports both BIOS and UEFI boot

### 2. Boot Repair
- **GRUB** (BIOS and UEFI)
- **systemd-boot** (UEFI)
- **Generic UEFI** fallback
- Auto-detection of existing bootloader

### 3. Partition Recovery
- **testdisk** - Partition table recovery
- **photorec** - File carving/recovery
- Partition table backup/restore (sfdisk)

### 4. Filesystem Repair
- **ext2/3/4** - e2fsck
- **btrfs** - btrfsck
- **ZFS** - zpool scrub
- **XFS** - xfs_repair
- **F2FS** - fsck.f2fs
- Superblock backup before repair

### 5. Password Reset
- Chroot into target system
- Reset any user password
- Automatic EFI partition mounting

### 6. Package Database Recovery
- **xbps-pkgdb** check/repair/rebuild
- Package verification
- Database backup/restore

### 7. Config Backup/Restore
- **etckeeper** for /etc version control
- **timeshift** for system snapshots
- tar/rsync based backups

### 8. Disaster Recovery
- Bare metal restore
- Disk imaging (dd + zstd)
- Disk cloning
- Image verification

### 9. Network Boot
- **PXE** (dnsmasq + syslinux)
- **iPXE** (custom embedded scripts)
- **netboot.xyz** integration
- HTTP ISO serving

### 10. Automated Recovery
- **Ansible** playbooks
- Shell script runner
- Dynamic inventory
- Playbook templates

## Quick Start

### Building the ISO

```bash
cd recovery
./build-recovery-iso.sh
```

The ISO will be created in `iso/rustos-recovery-<version>-<date>.iso`

### Using the Live ISO

1. Boot from USB/DVD
2. Select "RustOS Recovery Live" from GRUB menu
3. The interactive menu starts automatically on tty1
4. Or run `recovery-menu` manually

### Command Line Tools

All tools are available in `/usr/local/bin/`:

```bash
# Boot repair
boot-repair --disk /dev/sda --mode auto

# Partition recovery
partition-recovery analyze /dev/sda
partition-recovery photorec /dev/sda /mnt/recovery

# Filesystem repair
fs-repair /dev/sda2
fs-repair -t btrfs /dev/sda3

# Password reset
password-reset --device /dev/sda2 --user root

# Package database
pkgdb-recovery check
pkgdb-recovery repair

# Config backup
config-backup backup /mnt/backup/my-configs

# Disaster recovery
disaster-recovery create-image /dev/sda /mnt/backup/system.img
disaster-recovery restore-image /mnt/backup/system.img /dev/sda

# Network boot
netboot-setup pxe-install
netboot-setup netboot-xyz

# Automated recovery
auto-recovery run full-system-recovery.yml
```

## Building

### Requirements

- Linux host (Void Linux recommended)
- mkiso, xorriso, squashfs-tools
- grub2, grub2-efi, dosfstools
- e2fsprogs, btrfs-progs, zfsutils-linux
- testdisk, photorec
- ansible

### Build Process

```bash
# Check dependencies
./build-recovery-iso.sh

# Or use mkiso directly with the profile
mkiso -p profiles/recovery.mkiso
```

## Network Boot Setup

### PXE Server

```bash
# On server
netboot-setup pxe-install --interface eth0 --dir /srv/netboot

# Copy ISO to HTTP root
cp rustos-recovery.iso /srv/netboot/http/

# Start HTTP server
netboot-setup serve /srv/netboot/http/rustos-recovery.iso
```

### Client Boot

Configure DHCP to point to PXE server, or use iPXE:

```ipxe
dhcp
chain http://<server>/ipxe/embed.ipxe
```

## Ansible Automation

### Inventory

Edit `ansible/inventory.yml` with your target hosts:

```yaml
recovery_targets:
  hosts:
    myserver:
      ansible_host: 192.168.1.100
      target_disk: /dev/sda
      target_root_partition: /dev/sda2
      target_efi_partition: /dev/sda1
```

### Run Playbooks

```bash
# Full recovery
ansible-playbook -i ansible/inventory.yml ansible/full-system-recovery.yml

# Boot repair only
ansible-playbook -i ansible/inventory.yml ansible/boot-repair.yml

# Password reset
ansible-playbook -i ansible/inventory.yml ansible/password-reset.yml \
  -e "vault_user_passwords={'root': 'newpassword'}"

# Disaster recovery
ansible-playbook -i ansible/inventory.yml ansible/disaster-recovery.yml \
  -e "vault_backup_source=/mnt/backup/system.img.zst"
```

### Vault Passwords

Create `ansible/vault.yml`:

```yaml
vault_recovery_root_password: "securepassword"
vault_user_passwords:
  root: "securepassword"
  live: "livepassword"
vault_backup_source: "/mnt/backup/system.img.zst"
```

Encrypt with:
```bash
ansible-vault encrypt ansible/vault.yml
```

Run with:
```bash
ansible-playbook -i ansible/inventory.yml ansible/full-system-recovery.yml \
  --ask-vault-pass
```

## Directory Structure

```
recovery/
├── build-recovery-iso.sh      # Main build script
├── profiles/
│   └── recovery.mkiso         # mkiso profile
├── scripts/                   # Recovery tools
│   ├── boot-repair.sh
│   ├── partition-recovery.sh
│   ├── fs-repair.sh
│   ├── password-reset.sh
│   ├── pkgdb-recovery.sh
│   ├── config-backup.sh
│   ├── disaster-recovery.sh
│   ├── netboot-setup.sh
│   ├── auto-recovery.sh
│   └── recovery-menu.sh
├── configs/                   # Configuration templates
├── pxe/                       # PXE/Netboot files
│   ├── pxelinux.cfg/default
│   ├── ipxe-embed.ipxe
│   ├── dnsmasq-pxe.conf
│   └── nginx-netboot.conf
├── ansible/                   # Ansible playbooks
│   ├── inventory.yml
│   ├── full-system-recovery.yml
│   ├── boot-repair.yml
│   ├── filesystem-repair.yml
│   ├── password-reset.yml
│   ├── disaster-recovery.yml
│   ├── config-backup.yml
│   ├── netboot-setup.yml
│   ├── master-recovery.yml
│   ├── tasks/
│   └── templates/
├── docs/                      # Documentation
└── iso/                       # Output ISOs
```

## Tools Reference

### boot-repair
```bash
boot-repair -d /dev/sda -p /dev/sda1 -m auto
boot-repair -d /dev/sda -m grub      # Force GRUB
boot-repair -d /dev/sda -m systemd-boot  # Force systemd-boot
boot-repair -d /dev/sda -m uefi      # Generic UEFI
```

### partition-recovery
```bash
partition-recovery analyze /dev/sda
partition-recovery recover /dev/sda
partition-recovery photorec /dev/sda /mnt/recovery
partition-recovery backup /dev/sda /mnt/backup/part.bak
partition-recovery restore /dev/sda /mnt/backup/part.bak
```

### fs-repair
```bash
fs-repair /dev/sda2
fs-repair -t btrfs /dev/sda3
fs-repair -f /dev/sda4           # Force
fs-repair -b /dev/sda5           # Backup superblock
```

### password-reset
```bash
password-reset -d /dev/sda2
password-reset -d /dev/sda2 -u myuser
password-reset -d /dev/sda2 -u root -p "newpass"
```

### pkgdb-recovery
```bash
pkgdb-recovery check
pkgdb-recovery repair
pkgdb-recovery rebuild
pkgdb-recovery verify
pkgdb-recovery backup /mnt/backup
pkgdb-recovery restore /mnt/backup/xbps-20240101
```

### config-backup
```bash
config-backup backup /mnt/backup/configs
config-backup restore /mnt/backup/configs/backup-20240101
config-backup list
config-backup diff
config-backup etckeeper-init
config-backup etckeeper-commit "Manual commit"
config-backup timeshift-create
config-backup timeshift-list
config-backup timeshift-restore <id>
```

### disaster-recovery
```bash
disaster-recovery create-image /dev/sda /mnt/backup/system.img
disaster-recovery create-image -c /dev/sda /mnt/backup/system.img  # Compressed
disaster-recovery restore-image /mnt/backup/system.img /dev/sda
disaster-recovery clone-disk /dev/sda /dev/sdb
disaster-recovery verify-image /mnt/backup/system.img
```

### netboot-setup
```bash
netboot-setup pxe-install
netboot-setup ipxe-build
netboot-setup netboot-xyz
netboot-setup create-menu
netboot-setup serve /path/to/iso
netboot-setup client-config AA:BB:CC:DD:EE:FF 192.168.1.100
```

### auto-recovery
```bash
auto-recovery run full-system-recovery.yml
auto-recovery shell custom-script.sh
auto-recovery list
auto-recovery create my-recovery
auto-recovery inventory
auto-recovery test my-playbook.yml
```

## License

MIT License - See LICENSE file for details.

## Contributing

1. Fork the repository
2. Create a feature branch
3. Add your recovery tool or improvement
4. Test with the live ISO
5. Submit a pull request

## Support

For issues and feature requests, see the GitHub issue tracker.