# System Administration

## Service Management (runit)

RUSTOS uses **runit** for service supervision - a simple, reliable init system with per-service logging and dependency management.

### runit Architecture

```mermaid
graph TD
    INIT[runit-init PID 1] --> STAGE1[Stage 1: /etc/runit/1]
    STAGE1 --> CORE[Core Services]
    CORE --> PSEUDO[pseudofs: /proc /sys /dev /run]
    CORE --> KMOD[kmods: kernel modules]
    CORE --> UDEV[udevd: device management]
    CORE --> FS[filesystems: mount /etc/fstab]
    CORE --> SWAP[swap: swapon -a]
    CORE --> SYSCTL[sysctl: kernel parameters]
    
    STAGE1 --> STAGE2[Stage 2: /etc/runit/2]
    STAGE2 --> RVSDIR[runsvdir /etc/runit/runsvdir/default]
    RVSDIR --> SVC[Services in /etc/sv/]
    
    SVC --> DHCP[dhcpcd]
    SVC --> CHRONY[chronyd]
    SVC --> SSHD[sshd]
    SVC --> ACPI[acpid]
    SVC --> UDEV2[udevd]
    SVC --> AGTTY[agetty-*]
    
    INIT --> STAGE3[Stage 3: /etc/runit/3]
    STAGE3 --> SHUTDOWN[Shutdown services]
```

### Service Directory Structure

```
/etc/sv/<service>/
├── run                 # Executable: starts the daemon (foreground!)
├── finish              # Optional: cleanup on stop
├── check               # Optional: health check
├── conf/               # Optional: environment files
│   └── env             # KEY=VALUE pairs
├── log/                # Optional: logging service
│   └── run             # Logger (usually svlogd)
└── supervise/          # Runtime (created by runsv)
    ├── control         # Control socket
    ├── lock            # Lock file
    ├── ok              # Service is up
    ├── pid             # PID of daemon
    ├── status          # Binary status
    └── stat            # Human-readable status
```

### Service Control (sv)

```bash
# Service status
sv status /etc/sv/dhcpcd
# run: dhcpcd: (pid 1234) 5s

# Start service
sv up /etc/sv/dhcpcd

# Stop service
sv down /etc/sv/dhcpcd

# Restart service
sv restart /etc/sv/dhcpcd

# Send signal
sv term /etc/sv/dhcpcd    # SIGTERM
sv kill /etc/sv/dhcpcd    # SIGKILL
sv hup /etc/sv/dhcpcd     # SIGHUP
sv usr1 /etc/sv/dhcpcd    # SIGUSR1
sv usr2 /etc/sv/dhcpcd    # SIGUSR2

# Enable service (persist across reboots)
ln -s /etc/sv/dhcpcd /etc/runit/runsvdir/default/

# Disable service
rm /etc/runit/runsvdir/default/dhcpcd

# List enabled services
ls -l /etc/runit/runsvdir/default/

# Check all services
sv status /etc/runit/runsvdir/default/*
```

### Creating a Service

```bash
# 1. Create service directory
mkdir -p /etc/sv/myapp/log

# 2. Create run script (MUST run in foreground!)
cat > /etc/sv/myapp/run << 'EOF'
#!/bin/sh
exec 2>&1
exec /usr/bin/myapp --foreground --config /etc/myapp/config.toml
EOF
chmod +x /etc/sv/myapp/run

# 3. Optional: log service
cat > /etc/sv/myapp/log/run << 'EOF'
#!/bin/sh
exec svlogd -tt /var/log/myapp
EOF
chmod +x /etc/sv/myapp/log/run
mkdir -p /var/log/myapp

# 4. Optional: environment
mkdir -p /etc/sv/myapp/conf
echo 'MYAPP_DEBUG=1' > /etc/sv/myapp/conf/env

# 5. Enable
ln -s /etc/sv/myapp /etc/runit/runsvdir/default/
```

### Service Dependencies

runit doesn't have built-in dependency management. Use **runit-rc** or shell logic:

```bash
# In run script - wait for dependency
#!/bin/sh
exec 2>&1

# Wait for network
while ! ip link show eth0 up >/dev/null 2>&1; do
    sleep 1
done

exec /usr/bin/myapp
```

Or use **s6-rc** style with `runit-services` helper package.

### Core Services Reference

| Service | Description | Run Command |
|---------|-------------|-------------|
| `dhcpcd` | DHCP client | `dhcpcd -B` |
| `chronyd` | NTP daemon | `chronyd -F 1` |
| `sshd` | SSH server | `sshd -D -e` |
| `udevd` | Device manager | `udevd` |
| `agetty-tty1` | Virtual console | `agetty --noclear 38400 tty1 linux` |
| `acpid` | ACPI events | `acpid -f` |
| `wpa_supplicant` | WiFi | `wpa_supplicant -B -i wlan0 -c /etc/wpa_supplicant.conf` |
| `iptables` | IPv4 firewall | `iptables-restore < /etc/iptables/rules.v4` |
| `ip6tables` | IPv6 firewall | `ip6tables-restore < /etc/iptables/rules.v6` |

---

## Device Management (eudev)

### udevd Architecture

```
Kernel Events (netlink) → udevd → Rules (/etc/udev/rules.d, /usr/lib/udev/rules.d)
                                    ↓
                            Device Nodes (/dev/)
                            Permissions/Ownership
                            Symlinks (/dev/disk/by-*)
                            Environment Variables
                            Run Programs (udev rules)
```

### Key Commands

```bash
# Monitor events
udevadm monitor --environment --kernel --udev

# Trigger events for existing devices
udevadm trigger

# Settle (wait for events to process)
udevadm settle

# Query device info
udevadm info /dev/nvme0n1
udevadm info -q all -n /dev/nvme0n1

# Test rule matching
udevadm test /sys/class/block/nvme0n1

# Reload rules
udevadm control --reload-rules

# Apply rules to existing devices
udevadm trigger --action=change
```

### Writing udev Rules

**File:** `/etc/udev/rules.d/99-custom.rules`

```udev
# Persistent naming for network interfaces
SUBSYSTEM=="net", ACTION=="add", DRIVERS=="?*", \
    ATTR{address}=="aa:bb:cc:dd:ee:ff", \
    NAME="eth0"

# Permissions for GPU
KERNEL=="renderD*", MODE="0666", GROUP="video"
KERNEL=="kfd", MODE="0666", GROUP="video"

# USB device permissions
SUBSYSTEM=="usb", ATTR{idVendor}=="1234", ATTR{idProduct}=="5678", \
    MODE="0666", GROUP="plugdev"

# Run script on device add
ACTION=="add", SUBSYSTEM=="block", ENV{ID_FS_TYPE}=="ext4", \
    RUN+="/usr/local/bin/auto-mount.sh %k"

# Set sysfs attributes
SUBSYSTEM=="block", KERNEL=="nvme*", ATTR{queue/scheduler}="none"
```

### Common Rules Locations

| Location | Purpose |
|----------|---------|
| `/usr/lib/udev/rules.d/` | Package-provided rules (don't edit) |
| `/etc/udev/rules.d/` | Local/admin rules (priority) |
| `/run/udev/rules.d/` | Runtime-generated rules |

---

## Network Configuration

### dhcpcd (Primary)

**Config:** `/etc/dhcpcd.conf`

```conf
# Static IP example
interface eth0
static ip_address=192.168.1.100/24
static routers=192.168.1.1
static domain_name_servers=1.1.1.1 8.8.8.8

# Disable IPv6
noipv6rs
ipv6only

# Hostname
hostname rustos
# or from DHCP
# hostname

# Persistent interface naming
# (udev handles this, but dhcpcd can too)
```

### Static Network (without dhcpcd)

```bash
# /etc/rc.local or custom service
ip link set eth0 up
ip addr add 192.168.1.100/24 dev eth0
ip route add default via 192.168.1.1
echo "nameserver 1.1.1.1" > /etc/resolv.conf
```

### WiFi (wpa_supplicant)

**Config:** `/etc/wpa_supplicant/wpa_supplicant.conf`

```conf
ctrl_interface=/run/wpa_supplicant
ctrl_interface_group=wheel
update_config=1

network={
    ssid="MyNetwork"
    psk="password123"
    priority=10
}

network={
    ssid="OpenNetwork"
    key_mgmt=NONE
    priority=5
}
```

**Generate PSK:**
```bash
wpa_passphrase "MyNetwork" "password123" >> /etc/wpa_supplicant/wpa_supplicant.conf
```

**Enable service:**
```bash
ln -s /etc/sv/wpa_supplicant /etc/runit/runsvdir/default/
```

### Network Tools Reference

| Tool | Purpose | Example |
|------|---------|---------|
| `ip` | Modern network config | `ip addr show`, `ip link set eth0 up` |
| `ss` | Socket statistics | `ss -tuln`, `ss -s` |
| `tc` | Traffic control | `tc qdisc add dev eth0 root fq_codel` |
| `ethtool` | Ethernet settings | `ethtool -i eth0`, `ethtool -k eth0` |
| `iw` | Wireless config | `iw dev wlan0 scan`, `iw phy` |
| `nft` | nftables firewall | `nft list ruleset` |
| `iptables` | Legacy firewall | `iptables -L -n -v` |
| `chronyc` | NTP control | `chronyc sources`, `chronyc tracking` |

### Firewall (nftables)

**Config:** `/etc/nftables.conf`

```nft
#!/usr/sbin/nft -f

flush ruleset

table inet filter {
    chain input {
        type filter hook input priority 0; policy drop;
        iif "lo" accept
        ct state established,related accept
        icmp type echo-request limit rate 5/second accept
        tcp dport { 22, 80, 443 } accept
        # Allow local network
        ip saddr 192.168.1.0/24 accept
    }
    
    chain forward {
        type filter hook forward priority 0; policy drop;
    }
    
    chain output {
        type filter hook output priority 0; policy accept;
    }
}

table ip nat {
    chain prerouting {
        type nat hook prerouting priority 0; policy accept;
    }
    chain postrouting {
        type nat hook postrouting priority 100; policy accept;
        oif "eth0" masquerade
    }
}
```

**Enable:**
```bash
ln -s /etc/sv/nftables /etc/runit/runsvdir/default/
# or for iptables
ln -s /etc/sv/iptables /etc/runit/runsvdir/default/
ln -s /etc/sv/ip6tables /etc/runit/runsvdir/default/
```

---

## System Maintenance

### Log Management

```bash
# View service logs (svlogd)
tail -f /var/log/dhcpcd/current
tail -f /var/log/sshd/current

# All service logs
ls /var/log/*/current

# Filter by time
svlogd -t /var/log/dhcpcd | grep "$(date '+%Y-%m-%d')"

# Kernel logs
dmesg -T
dmesg -T | grep -i error

# System logs (if syslog running)
tail -f /var/log/messages
```

### Scheduled Tasks (cron)

```bash
# Install cron
xbps-install -S cronie
ln -s /etc/sv/cron /etc/runit/runsvdir/default/

# Edit crontab
crontab -e

# System crontab
cat /etc/crontab
```

**Example crontab:**
```cron
# m h  dom mon dow   command
0 2 * * * /usr/bin/xbps-install -Su && /usr/bin/xbps-remove -Oo
0 3 * * 0 /usr/bin/fstrim -av
@reboot /usr/local/bin/startup-script.sh
```

### Disk Management

```bash
# Filesystem usage
df -h
df -i  # inodes

# Block devices
lsblk -f
blkid

# Mount/Unmount
mount /dev/nvme0n1p3 /mnt
umount /mnt

# fstab (auto-mount at boot)
# /etc/fstab
# UUID=xxxx  /  btrfs  defaults,noatime,compress=zstd  0  1
# UUID=yyyy  /boot  ext4  defaults  0  2
# UUID=zzzz  /boot/efi  vfat  defaults  0  2
# UUID=wwww  none  swap  sw  0  0

# LVM
lvs
vgs
pvs
lvcreate -L 10G -n data rustos
mkfs.ext4 /dev/rustos/data

# Btrfs
btrfs filesystem show /
btrfs subvolume list /
btrfs subvolume create /snapshots/@backup
btrfs send /snapshots/@backup | btrfs receive /mnt/backup
```

### User Management

```bash
# Add user
useradd -m -G wheel,video,audio,plugdev,network -s /bin/bash username
passwd username

# Modify user
usermod -a -G docker username
usermod -s /bin/zsh username

# Delete user
userdel -r username  # -r removes home dir

# Groups
groupadd docker
gpasswd -a username docker
groups username

# Sudo
xbps-install -S sudo
echo "%wheel ALL=(ALL:ALL) ALL" > /etc/sudoers.d/wheel
visudo  # validate syntax
```

### Kernel Parameters

**Runtime:**
```bash
# View
sysctl -a
sysctl vm.swappiness

# Set temporary
sysctl -w vm.swappiness=10

# Set permanent
echo "vm.swappiness=10" > /etc/sysctl.d/99-swappiness.conf
```

**Boot (GRUB):**
```bash
# /etc/default/grub
GRUB_CMDLINE_LINUX_DEFAULT="loglevel=4 quiet"
GRUB_CMDLINE_LINUX="rd.luks=1 rd.lvm=1"

# Update
update-grub
```

---

## Backup & Recovery

### System Backup

```bash
# Full system (exclude runtime)
tar --exclude=/proc --exclude=/sys --exclude=/dev \
    --exclude=/run --exclude=/tmp --exclude=/var/tmp \
    --exclude=/var/cache --exclude=/lost+found \
    -czf /mnt/backup/rustos-$(date +%F).tar.gz /

# Btrfs snapshot
btrfs subvolume snapshot / /snapshots/@$(date +%F)

# Configuration backup
tar -czf /mnt/backup/etc-$(date +%F).tar.gz /etc
```

### Disaster Recovery

```bash
# 1. Boot live ISO
# 2. Mount target
mount /dev/nvme0n1p2 /mnt
mount /dev/nvme0n1p1 /mnt/boot/efi

# 3. Chroot
for d in dev proc sys run; do mount --rbind /$d /mnt/$d; done
xchroot /mnt

# 4. Repair
# - Reinstall bootloader: grub-install ...
# - Regenerate initramfs: dracut --force --hostonly
# - Fix fstab
# - Reset root password: passwd

# 5. Reboot
exit
umount -R /mnt
reboot
```

---

## Performance Tuning

### CPU

```bash
# Governor
cpupower frequency-set -g performance
# or
echo performance | tee /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor

# Disable mitigations (if needed)
# GRUB_CMDLINE_LINUX_DEFAULT+=" mitigations=off"
```

### Memory

```bash
# Swappiness
sysctl -w vm.swappiness=10
sysctl -w vm.vfs_cache_pressure=50

# Transparent Huge Pages
echo never > /sys/kernel/mm/transparent_hugepage/enabled
```

### I/O

```bash
# NVMe scheduler
echo none > /sys/block/nvme0n1/queue/scheduler

# Read-ahead
blockdev --setra 2048 /dev/nvme0n1
```

---

## Quick Reference

### Service Management
```bash
sv status <service>      # Check status
sv up <service>          # Start
sv down <service>        # Stop
sv restart <service>     # Restart
sv term <service>        # SIGTERM
ln -s /etc/sv/<svc> /etc/runit/runsvdir/default/  # Enable
rm /etc/runit/runsvdir/default/<svc>              # Disable
```

### Network
```bash
ip addr show             # Show addresses
ip link set eth0 up      # Bring up
ip route show            # Show routes
ss -tuln                 # Listening ports
nft list ruleset         # Firewall rules
chronyc sources          # NTP sources
```

### System
```bash
dmesg -T                 # Kernel log
journalctl -f            # If systemd-journald
free -h                  # Memory
df -h                    # Disk
htop                     # Processes
```

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*