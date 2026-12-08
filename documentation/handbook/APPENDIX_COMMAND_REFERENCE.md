# Appendix A: Command Reference

## Overview

Complete reference for all XBPS tools and RUSTOS system commands.

---

## XBPS Package Manager Commands

### xbps-install

```bash
xbps-install [OPTIONS] PKG...
```

**Purpose**: Install, update, or fetch packages.

**Common Options**:

| Option | Description |
|--------|-------------|
| `-S`, `--sync` | Synchronize repository data |
| `-u`, `--update` | Update packages |
| `-Su` | Full system update |
| `-n`, `--dry-run` | Show what would be done |
| `-f`, `--force` | Force reinstall |
| `-I`, `--ignore-conflicts` | Ignore conflicts |
| `-r`, `--repository` | Use specific repository |
| `-R`, `--root` | Set root directory |
| `-y`, `--yes` | Assume yes to prompts |
| `-j`, `--jobs N` | Parallel downloads |

**Examples**:

```bash
# Install package
xbps-install vim

# Update system
xbps-install -Su

# Install from local file
xbps-install /path/to/pkg-1.0_1.xbps

# Dry run
xbps-install -n firefox

# Force reinstall
xbps-install -f vim

# Install specific version
xbps-install vim-9.0.1234_1
```

---

### xbps-remove

```bash
xbps-remove [OPTIONS] PKG...
```

**Purpose**: Remove packages.

**Common Options**:

| Option | Description |
|--------|-------------|
| `-o`, `--orphans` | Remove orphaned packages |
| `-O`, `--config-files` | Remove configuration files |
| `-R`, `--recursive` | Remove dependencies recursively |
| `-n`, `--dry-run` | Show what would be removed |
| `-f`, `--force` | Force removal |

**Examples**:

```bash
# Remove package (keep config)
xbps-remove vim

# Remove package + config
xbps-remove -O vim

# Remove orphans
xbps-remove -o

# Remove orphans + config
xbps-remove -Oo

# Dry run
xbps-remove -n vim
```

---

### xbps-query

```bash
xbps-query [OPTIONS] [PKG...]
```

**Purpose**: Query package database.

**Common Options**:

| Option | Description |
|--------|-------------|
| `-l`, `--list-pkgs` | List installed packages |
| `-s`, `--search` | Search installed packages |
| `-Rs`, `--search` | Search remote repositories |
| `-x`, `--property` | Show package properties (remote) |
| `-X`, `--property` | Show package properties (installed) |
| `-f`, `--files` | List files in package |
| `-d`, `--deps` | Show dependencies |
| `-D`, `--revdeps` | Show reverse dependencies |
| `-o`, `--origin` | Show package origin |
| `-p`, `--provides` | Show provides |
| `-c`, `--conflicts` | Show conflicts |
| `-i`, `--pkgdb` | Use specific package database |
| `-R`, `--root` | Set root directory |

**Output Format**:

```bash
# List all installed
xbps-query -l

# Search installed
xbps-query -s vim

# Search remote
xbps-query -Rs firefox

# Package info (remote)
xbps-query -x firefox

# Package info (installed)
xbps-query -X firefox

# List files
xbps-query -f firefox

# Dependencies
xbps-query -d firefox
xbps-query -D firefox

# Check conflicts
xbps-query -C
```

---

### xbps-reconfigure

```bash
xbps-reconfigure [OPTIONS] PKG...
```

**Purpose**: Reconfigure installed packages.

**Common Options**:

| Option | Description |
|--------|-------------|
| `-f`, `--force` | Force reconfiguration |
| `-a`, `--all` | Reconfigure all packages |
| `-n`, `--dry-run` | Show what would be done |

**Examples**:

```bash
# Reconfigure package
xbps-reconfigure -f vim

# Reconfigure all
xbps-reconfigure -fa
```

---

### xbps-rindex

```bash
xbps-rindex [OPTIONS] REPO...
```

**Purpose**: Repository index management.

**Common Options**:

| Option | Description |
|--------|-------------|
| `-a`, `--add` | Add packages to index |
| `-r`, `--remove` | Remove packages from index |
| `-c`, `--clean` | Clean obsolete entries |
| `-s`, `--sign` | Sign repository |
| `--signkey` | Signing key path |
| `-v`, `--verify` | Verify signatures |
| `-l`, `--list` | List index contents |

**Examples**:

```bash
# Add packages to index
xbps-rindex -a /repo/*.xbps

# Sign repository
xbps-rindex --sign --signkey /path/key.priv /repo/*.xbps

# Verify signatures
xbps-rindex --verify /repo/*.xbps

# Clean index
xbps-rindex -c /repo/

# List index
xbps-rindex -l /repo/
```

---

### xbps-uhelper

```bash
xbps-uhelper [COMMAND] [OPTIONS]
```

**Purpose**: User helper utilities.

**Commands**:

| Command | Description |
|---------|-------------|
| `fetch` | Fetch package files |
| `verify` | Verify package signatures |
| `hash` | Generate package hash |
| `pkgdb` | Package database operations |

**Examples**:

```bash
# Fetch package
xbps-uhelper fetch firefox

# Verify package
xbps-uhelper verify firefox-1.0_1.xbps

# Generate hash
xbps-uhelper hash firefox-1.0_1.xbps
```

---

### xbps-pkgdb

```bash
xbps-pkgdb [OPTIONS]
```

**Purpose**: Package database maintenance.

**Common Options**:

| Option | Description |
|--------|-------------|
| `-a`, `--audit` | Audit package database |
| `-f`, `--fix` | Fix broken packages |
| `-d`, `--deps` | Fix dependencies |
| `-m`, `--mode` | Set package mode (hold/auto/manual) |
| `-c`, `--config` | Check config files |

**Modes**:

```bash
# Hold package
xbps-pkgdb -m hold vim

# Unhold
xbps-pkgdb -m unhold vim

# Mark auto
xbps-pkgdb -m auto vim

# Mark manual
xbps-pkgdb -m manual vim

# Lock repo
xbps-pkgdb -m repolock repo-name

# Unlock repo
xbps-pkgdb -m repounlock repo-name
```

**Examples**:

```bash
# Full audit
xbps-pkgdb -a

# Fix broken
xbps-pkgdb -f

# Fix dependencies
xbps-pkgdb -d

# Full repair
xbps-pkgdb -a && xbps-reconfigure -fa
```

---

### xbps-alternatives

```bash
xbps-alternatives [OPTIONS] COMMAND
```

**Purpose**: Alternatives system management.

**Commands**:

| Command | Description |
|---------|-------------|
| `list` | List alternatives |
| `set` | Set alternative |
| `auto` | Set to auto mode |
| `remove` | Remove alternative |

**Examples**:

```bash
# List alternatives
xbps-alternatives -l

# Set alternative
xbps-alternatives -s vim /usr/bin/nvim

# Auto mode
xbps-alternatives -a editor
```

---

### xbps-checkvers

```bash
xbps-checkvers [OPTIONS] [PKG...]
```

**Purpose**: Check upstream versions.

**Examples**:

```bash
# Check all packages
xbps-checkvers

# Check specific
xbps-checkvers firefox
```

---

### xbps-create

```bash
xbps-create [OPTIONS] -A ARCH -n PKGNAME -v VERSION -s "SHORT_DESC" -l "LONG_DESC" ...
```

**Purpose**: Create .xbps packages.

**Common Options**:

| Option | Description |
|--------|-------------|
| `-A`, `--architecture` | Target architecture |
| `-n`, `--name` | Package name |
| `-v`, `--version` | Package version |
| `-r`, `--revision` | Package revision |
| `-s`, `--short-desc` | Short description |
| `-l`, `--long-desc` | Long description |
| `-m`, `--maintainer` | Maintainer |
| `-L`, `--license` | License |
| `-H`, `--homepage` | Homepage |
| `-D`, `--depends` | Runtime dependencies |
| `-B`, `--build-depends` | Build dependencies |
| `-c`, `--config-files` | Configuration files |
| `-p`, `--provides` | Provides |
| `-C`, `--conflicts` | Conflicts |
| `-R`, `--replaces` | Replaces |

---

### xbps-dgraph

```bash
xbps-dgraph [OPTIONS] PKG
```

**Purpose**: Dependency graph visualization.

**Options**:

| Option | Description |
|--------|-------------|
| `-d`, `--depends` | Show dependencies |
| `-r`, `--revdeps` | Show reverse dependencies |
| `-g`, `--graphviz` | Output GraphViz format |
| `-R`, `--root` | Set root directory |

**Examples**:

```bash
# Show dependencies
xbps-dgraph -d firefox

# Show reverse dependencies
xbps-dgraph -r firefox

# Export to GraphViz
xbps-dgraph -g firefox > deps.dot
dot -Tpng deps.dot -o deps.png
```

---

### xbps-digest

```bash
xbps-digest [OPTIONS] FILE...
```

**Purpose**: Generate package digests.

---

### xbps-fetch

```bash
xbps-fetch [OPTIONS] PKG...
```

**Purpose**: Fetch package files from repositories.

---

### xbps-fbulk

```bash
xbps-fbulk [OPTIONS] PKG...
```

**Purpose**: Bulk fetch packages.

---

### xbps-uchroot

```bash
xbps-uchroot [OPTIONS] CHROOT_DIR COMMAND
```

**Purpose**: Chroot helper.

---

### xbps-uunshare

```bash
xbps-uunshare [OPTIONS] CHROOT_DIR
```

**Purpose**: Namespace unshare for building.

---

## Runit Service Commands

### sv

```bash
sv [OPTIONS] COMMAND SERVICE...
```

**Purpose**: Service control.

**Commands**:

| Command | Signal | Description |
|---------|--------|-------------|
| `up` | - | Start service |
| `down` | - | Stop service |
| `once` | - | Start once |
| `pause` | SIGSTOP | Pause service |
| `cont` | SIGCONT | Continue service |
| `restart` | SIGTERM+SIGCONT | Restart service |
| `term` | SIGTERM | Terminate gracefully |
| `kill` | SIGKILL | Force kill |
| `hup` | SIGHUP | Reload config |
| `usr1` | SIGUSR1 | User signal 1 |
| `usr2` | SIGUSR2 | User signal 2 |
| `status` | - | Show status |
| `check` | - | Run check script |

**Options**:

| Option | Description |
|--------|-------------|
| `-w`, `--wait` | Wait for service to reach state |
| `-t`, `--timeout` | Timeout in seconds |
| `-v`, `--verbose` | Verbose output |

**Examples**:

```bash
# Start service
sv up dhcpcd

# Stop service
sv down dhcpcd

# Restart
sv restart dhcpcd

# Status
sv status dhcpcd

# Check all services
sv status /etc/runit/runsvdir/default/*

# Wait for service
sv -w 10 up dhcpcd
```

---

### runsv

```bash
runsv SERVICE_DIR
```

**Purpose**: Service supervisor (runs as child of runsvdir).

---

### runsvdir

```bash
runsvdir [OPTIONS] SCAN_DIR
```

**Purpose**: Service directory supervisor.

**Options**:

| Option | Description |
|--------|-------------|
| `-P` | Run in foreground |
| `-t SEC` | Scan interval |

---

### chpst

```bash
chpst [OPTIONS] COMMAND
```

**Purpose**: Change process state.

**Options**:

| Option | Description |
|--------|-------------|
| `-u USER[:GROUP]` | Set user/group |
| `-U USER` | Set user only |
| `-c CAPS` | Set capabilities |
| `-o NUM` | Open files limit |
| `-p NUM` | Processes limit |
| `-m BYTES` | Memory limit |
| `-P` | No new privileges |

---

## System Commands

### Network

```bash
# ip - Network configuration
ip link show                    # List interfaces
ip link set eth0 up/down        # Up/down interface
ip addr show                    # Show addresses
ip addr add 192.168.1.10/24 dev eth0
ip route show                   # Show routes
ip route add default via 192.168.1.1

# ss - Socket statistics
ss -tuln                        # Listening TCP/UDP
ss -tuap                        # All connections with PID
ss -s                           # Summary

# nft - nftables firewall
nft list ruleset                # Show all rules
nft add rule inet filter input tcp dport 80 accept

# iptables - Legacy firewall
iptables -L -n -v               # List rules
iptables -A INPUT -p tcp --dport 80 -j ACCEPT

# dhcpcd - DHCP client
dhcpcd -B eth0                  # Start in background
dhcpcd -n eth0                  # Renew lease
dhcpcd -k eth0                  # Release lease

# wpa_cli - WiFi control
wpa_cli status                  # Connection status
wpa_cli scan                    # Scan networks
wpa_cli scan_results            # Show results

# ipset - IP sets for firewall
ipset create blocklist hash:ip
ipset add blocklist 1.2.3.4

# ethtool - Ethernet settings
ethtool -i eth0                 # Driver info
ethtool -k eth0                 # Offload features

# iw - Wireless configuration
iw dev wlan0 scan               # Scan
iw phy                          # PHY info
```

### Storage

```bash
# lsblk - Block devices
lsblk -f                        # With filesystem info

# blkid - Block device IDs
blkid

# mount/umount
mount /dev/nvme0n1p2 /mnt
umount /mnt

# df - Disk usage
df -h                           # Human readable
df -i                           # Inodes

# du - Directory usage
du -sh /var/log

# fdisk/cfdisk - Partitioning
cfdisk /dev/nvme0n1

# mkfs - Create filesystem
mkfs.ext4 /dev/nvme0n1p2
mkfs.btrfs /dev/nvme0n1p3
mkfs.fat -F32 /dev/nvme0n1p1

# fsck - Check filesystem
fsck.ext4 /dev/nvme0n1p2

# cryptsetup - LUKS encryption
cryptsetup luksFormat /dev/nvme0n1p2
cryptsetup open /dev/nvme0n1p2 cryptroot

# lvm - Logical Volume Manager
pvcreate /dev/mapper/cryptroot
vgcreate rustos /dev/mapper/cryptroot
lvcreate -L 8G -n swap rustos
lvcreate -l 100%FREE -n root rustos

# btrfs
btrfs filesystem show /
btrfs subvolume list /
btrfs subvolume create /snapshots/@backup
btrfs send /snapshots/@backup | btrfs receive /mnt/backup
btrfs balance start -dusage=5 /
btrfs scrub start /
```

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

# Processes
ps aux
htop
top

# Memory
free -h

# Services
sv status /etc/runit/runsvdir/default/*
```

### Logs

```bash
# Kernel
dmesg -T
dmesg -T -l err,warn

# Services
tail -f /var/log/*/current

# XBPS
cat /var/log/xbps.log

# Auth
cat /var/log/auth.log

# Audit
ausearch -k sshd
aureport --auth
```

---

## Development Commands

### Rust/Cargo

```bash
# Build
cargo build
cargo build --release

# Check
cargo check

# Test
cargo test
cargo test -- --nocapture

# Lint
cargo clippy --all-targets --all-features -- -D warnings

# Format
cargo fmt --all -- --check

# Doc
cargo doc --no-deps
cargo doc --open

# Clean
cargo clean

# Update
cargo update

# Install
cargo install --path .
```

### Git

```bash
# Status
git status

# Diff
git diff
git diff --cached

# Commit
git add .
git commit -m "feat: description"

# Log
git log --oneline -20
git log --graph --oneline

# Branch
git branch
git checkout -b feat/new-feature

# Remote
git push origin feat/new-feature
git pull --rebase
```

### xbps-src

```bash
# Bootstrap
./xbps-src binary-bootstrap
./xbps-src -j$(nproc) bootstrap

# Build
./xbps-src pkg mypackage
./xbps-src -j$(nproc) -I pkg mypackage

# Clean
./xbps-src clean mypackage
./xbps-src clean

# Checksum
./xbps-src checksum mypackage

# Dependencies
./xbps-src show-build-deps mypackage

# Chroot
./xbps-src chroot
```

---

## Desktop Commands

### niri

```bash
# IPC
niri msg workspaces
niri msg windows
niri msg outputs
niri msg focused-output
niri msg action focus-window --id 123
niri msg action close-window
niri msg action move-left
niri msg action workspace-next
niri msg action reload-config
niri msg action quit
niri msg action screenshot
```

### waybar

```bash
# Run with custom config
waybar -c ~/.config/waybar/config -s ~/.config/waybar/style.css
```

### yamiwall

```bash
yamiwall-ctl next
yamiwall-ctl prev
yamiwall-ctl random
yamiwall-ctl set ~/Pictures/wall.jpg
yamiwall-ctl pause
yamiwall-ctl resume
yamiwall-ctl get
yamiwall-ctl list
```

### swaylock

```bash
swaylock -f -c 1e1e2e
```

### grim/slurp (screenshots)

```bash
grim -g "$(slurp)" - | wl-copy          # Region to clipboard
grim - | wl-copy                        # Full to clipboard
grim -g "$(slurp)" ~/Pictures/ss.png    # Region to file
```

### wf-recorder (recording)

```bash
wf-recorder -g "$(slurp)" -f video.mp4  # Region
wf-recorder -f video.mp4                # Full screen
```

---

## Container Commands

### Podman

```bash
# Images
podman pull alpine:latest
podman images
podman rmi alpine:latest

# Containers
podman run -it --rm alpine sh
podman run -d --name web -p 8080:80 nginx
podman ps -a
podman inspect web
podman logs -f web
podman exec -it web sh
podman stop web
podman rm web

# Volumes
podman volume create mydata
podman volume ls
podman volume inspect mydata

# Networks
podman network create mynet
podman network ls
podman network inspect mynet

# Build
podman build -t myapp .
podman build --arch=amd64 -t myapp:amd64 .

# Compose
podman-compose -f compose.yaml up -d
podman-compose -f compose.yaml down
```

### Distrobox

```bash
distrobox create --name dev --image docker.io/archlinux:latest
distrobox list
distrobox enter dev
distrobox export --app code dev
distrobox rm dev
```

---

## Security Commands

### AppArmor

```bash
aa-status
aa-enforce /etc/apparmor.d/*
aa-complain /etc/apparmor.d/*
aa-genprof /usr/bin/myapp
aa-logprof
```

### Audit

```bash
auditctl -s
augenrules --load
ausearch -k passwd_changes
aureport --auth
```

### nftables

```bash
nft list ruleset
nft -c /etc/nftables.conf
nft add rule inet filter input tcp dport 22 accept
```

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*