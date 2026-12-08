# RustOS System Administration Tools

A collection of 11 system administration tools for RustOS, written in Rust.

## Tools

### 1. xbps-pkgdb - Package Database Backup/Restore
Backup and restore the xbps package database with SQLite + tar compression.

```bash
# Backup
xbps-pkgdb backup --include-config

# Restore
xbps-pkgdb restore --force

# Verify backup
xbps-pkgdb verify --backup-file /path/to/backup.tar.gz

# List backup contents
xbps-pkgdb list --backup-file /path/to/backup.tar.gz
```

### 2. service-manager - Runit Service Manager (GUI/TUI)
Manage runit services with a terminal UI or command line.

```bash
# TUI mode
service-manager --tui

# CLI commands
service-manager list --all
service-manager status sshd
service-manager enable sshd
service-manager disable sshd
service-manager start sshd
service-manager stop sshd
service-manager restart sshd
service-manager logs sshd --follow
```

### 3. network-manager - Network Configuration
Manage dhcpcd, WiFi, WireGuard, and VLAN interfaces.

```bash
# List interfaces
network-manager interfaces

# DHCP
network-manager dhcp eth0 --enable
network-manager dhcp eth0 --disable

# Static IP
network-manager static eth0 --ip 192.168.1.10/24 --gateway 192.168.1.1 --dns 1.1.1.1 --dns 8.8.8.8

# WiFi
network-manager wifi scan wlan0
network-manager wifi connect wlan0 MySSID --psk "password"
network-manager wifi disconnect wlan0

# WireGuard
network-manager wireguard genkey
network-manager wireguard create wg0 --private-key <key> --listen-port 51820 --address 10.0.0.1/24
network-manager wireguard peer-add wg0 --public-key <peer_key> --endpoint 1.2.3.4:51820 --allowed-ips 10.0.0.0/24
network-manager wireguard up wg0

# VLAN
network-manager vlan create eth0 100 --name eth0.100
network-manager vlan list
```

### 4. user-manager - User/Group Management
Manage users, groups, passwords, and sudo.

```bash
# Users
user-manager adduser alice --full-name "Alice" --create-home --groups wheel,video
user-manager deluser alice --remove-home
user-manager moduser alice --shell /bin/zsh --lock
user-manager passwd alice
user-manager list-users
user-manager userinfo alice

# Groups
user-manager addgroup developers --gid 1001
user-manager delgroup developers
user-manager list-groups
user-manager groupinfo developers
user-manager add-to-group alice developers
user-manager remove-from-group alice developers

# Sudo
user-manager sudo add alice --nopasswd
user-manager sudo remove alice
user-manager sudo list
user-manager sudo validate

# Lock/unlock
user-manager lock alice
user-manager lock alice --unlock
```

### 5. disk-manager - Disk Management (TUI/CLI)
Partition, format, mount, LVM, and btrfs management.

```bash
# TUI mode
disk-manager --tui

# CLI commands
disk-manager list --all
disk-manager info sda
disk-manager partition sda --label gpt --partitions 'name=boot,start=1MiB,end=512MiB,fstype=fat32' 'name=root,start=512MiB,end=100%,fstype=ext4'
disk-manager format sda1 --fstype ext4 --label ROOT
disk-manager mount /dev/sda1 /mnt --fstype ext4
disk-manager unmount /mnt

# LVM
disk-manager lvm pv create /dev/sdb
disk-manager lvm vg create vg0 /dev/sdb /dev/sdc
disk-manager lvm lv create root vg0 50G
disk-manager lvm lv snapshot vg0 root root-snap 10G

# Btrfs
disk-manager btrfs mkfs /dev/sda1 --label ROOT --raid raid1
disk-manager btrfs subvol create /mnt/@
disk-manager btrfs snapshot /mnt/@ /mnt/@snap-20240101
disk-manager btrfs balance /mnt --usage 50
disk-manager btrfs scrub /mnt
```

### 6. package-hold - Package Hold/Upgrade Automation
Hold packages, auto-hold based on rules, and automated upgrades.

```bash
# Hold/unhold
package-hold hold linux linux-headers
package-hold unhold linux

# List held packages
package-hold list
package-hold info linux

# Auto-hold
package-hold autohold --kernel --critical --pattern "systemd"
package-hold autohold --dry-run

# Upgrade with hold awareness
package-hold upgrade --yes
package-hold upgrade --dry-run --ignore-holds

# Scheduled upgrades
package-hold schedule enable --cron "0 3 * * 0" --notify
package-hold schedule run
package-hold schedule status

# History
package-hold history --limit 50

# Config
package-hold config set-rule kernel "linux*" hold
package-hold config set-email admin@example.com
```

### 7. snapshot-manager - System Snapshots (btrfs/zfs/btrbk)
Create, manage, and rollback system snapshots.

```bash
# TUI mode
snapshot-manager --tui

# CLI commands
snapshot-manager create --name pre-update --path / --readonly --description "Before system update"
snapshot-manager list --path / --limit 20
snapshot-manager info snap-20240101
snapshot-manager rollback snap-20240101 --force
snapshot-manager delete snap-20240101
snapshot-manager diff snap-20240101 snap-20240102
snapshot-manager mount snap-20240101 /mnt/snap
snapshot-manager unmount /mnt/snap

# Backup policies
snapshot-manager config add-policy daily / --schedule "0 2 * * *" --keep-hourly 24 --keep-daily 7 --keep-weekly 4
snapshot-manager config list-policies
snapshot-manager run
snapshot-manager status
```

### 8. hardware-detection - Hardware Detection (TUI/CLI)
Detect PCI, USB, sensors, CPU, memory, disks, and network hardware.

```bash
# TUI mode
hardware-detection --tui

# CLI commands
hardware-detection pci --verbose
hardware-detection usb --tree
hardware-detection sensors
hardware-detection cpu
hardware-detection memory
hardware-detection disk
hardware-detection network
hardware-detection summary
hardware-detection modules
hardware-detection export hardware.json
```

### 9. log-viewer - Log Viewer (TUI/CLI)
View runit logs, dmesg, audit, journalctl, and custom log files.

```bash
# TUI mode
log-viewer --tui

# CLI commands
log-viewer runit sshd --lines 100 --follow
log-viewer dmesg --lines 100 --follow --level err
log-viewer audit --lines 100
log-viewer journal --lines 100 --unit sshd --priority 3 --since "1 hour ago"
log-viewer file /var/log/custom.log --lines 100 --follow
log-viewer sources
log-viewer search "error" --source "journal:system" --regex
```

### 10. firewall-manager - nftables Firewall (TUI/CLI)
Manage nftables rulesets with tables, chains, sets, and profiles.

```bash
# TUI mode
firewall-manager --tui

# CLI commands
firewall-manager list --table filter --chain input
firewall-manager add --table filter --chain input --action accept --protocol tcp --dport 80 --comment "Allow HTTP"
firewall-manager delete --table filter --chain input --position 0
firewall-manager flush --table filter --chain input
firewall-manager show
firewall-manager apply /etc/nftables.conf
firewall-manager save /etc/nftables.conf
firewall-manager test /etc/nftables.conf

# Tables
firewall-manager table create filter inet
firewall-manager table delete filter
firewall-manager table list

# Chains
firewall-manager chain create filter input filter input 0 accept
firewall-manager chain delete filter input
firewall-manager chain list

# Sets
firewall-manager set create filter blocked_ips ipv4_addr
firewall-manager set add filter blocked_ips 192.168.1.100 10.0.0.5

# Profiles
firewall-manager profile apply basic
firewall-manager profile apply server
firewall-manager profile list
firewall-manager profile save custom
firewall-manager profile show basic

# Enable/disable
firewall-manager enable true
firewall-manager status
```

### 11. system-installer - System Installer (TUI/CLI)
Complete system installation: disk partitioning, bootloader, users, network.

```bash
# TUI mode (interactive)
system-installer --tui

# CLI commands (individual steps)
system-installer partition /dev/sda --scheme uefi --efi-size 512MiB --swap-size 4GiB --root-size 50GiB --home-size 100GiB
system-installer format --root-fs ext4 --efi-partition /dev/sda1 --root-partition /dev/sda2 --swap-partition /dev/sda3 --home-partition /dev/sda4
system-installer mount --root-partition /dev/sda2 --efi-partition /dev/sda1 --home-partition /dev/sda4 --target /mnt
system-installer base --target /mnt --packages base-system linux linux-headers vim git
system-installer bootloader --target /mnt --efi-partition /dev/sda1 --bootloader systemd-boot --kernel-params "root=UUID=... rw quiet"
system-installer users --target /mnt --root-password "secret" --username alice --user-password "secret" --user-groups wheel,video --shell /bin/zsh
system-installer network --target /mnt --hostname rustos --timezone America/New_York --locale en_US.UTF-8 --keymap us
system-installer fstab
system-installer initramfs
system-installer chroot -- "passwd"
system-installer status
```

## Building

```bash
# Build all tools
cd H:\rustos\admin
cargo build --release --workspace

# Build individual tool
cargo build --release -p xbps-pkgdb
```

## Installation

```bash
# Install all tools
cargo install --path H:\rustos\admin\xbps-pkgdb
cargo install --path H:\rustos\admin\service-manager
# ... etc

# Or build and copy binaries
cargo build --release --workspace
cp target/release/* /usr/local/bin/
```

## Configuration

Each tool stores its configuration in `/etc/rustos/<tool-name>/`:

- `xbps-pkgdb` - backup locations, compression settings
- `service-manager` - service directory, TUI preferences
- `network-manager` - network.toml with interface configs
- `user-manager` - user defaults, sudo rules
- `disk-manager` - mount options, LVM/btrfs defaults
- `package-hold` - hold rules, auto-upgrade config
- `snapshot-manager` - backup policies, backend selection
- `hardware-detection` - sensor thresholds, module database
- `log-viewer` - log sources, filter presets
- `firewall-manager` - firewall.toml, profiles/
- `system-installer` - installer.toml, profiles/

## Common Features

All tools support:
- **TUI mode** with `--tui` flag (ratatui-based)
- **CLI mode** with subcommands
- **JSON export** where applicable
- **Structured logging** with `tracing`
- **Root privilege checks** where required
- **Comprehensive help** with `--help`

## Dependencies

Key Rust dependencies:
- `clap` - CLI parsing
- `ratatui` + `crossterm` - TUI
- `nix` - Unix syscalls
- `serde` + `toml` - Configuration
- `tokio` - Async runtime
- `sysinfo` - Hardware info
- `pnet` - Network interfaces
- `rusqlite` - SQLite
- `nftables` - Firewall
- `goblin` - ELF parsing

## License

MIT OR Apache-2.0