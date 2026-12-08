# RUSTOS System Administration — Video Tutorial Script (10 min)

---

## Metadata
- **Title:** RUSTOS System Administration — runit, Network, Firewall & Backups
- **Duration:** 10 minutes
- **Target Audience:** System administrators, power users
- **Prerequisites:** RUSTOS installed, root/sudo access
- **Script Version:** 1.0

---

## Structure Overview
| Segment | Time | Content |
|---------|------|---------|
| 0:00–0:45 | Intro & runit Philosophy |
| 0:45–2:15 | runit Service Management |
| 2:15–3:30 | udevd Rules & Hardware |
| 3:30–5:00 | dhcpcd vs NetworkManager |
| 5:00–7:00 | Firewall (nftables) |
| 7:00–8:30 | Backup/Restore (xbps-pkgdb) |
| 8:30–10:00 | Logs, Monitoring & Troubleshooting |

---

## Segment 1: Introduction & runit Philosophy (0:00–0:45)

### Narration
> "RUSTOS uses runit — a simple, reliable init system and service supervisor. No systemd, no complex dependency graphs. Services are directories in `/etc/sv/`, enabled by symlinking to `/var/service/`. Each service has a `run` script. That's it. Let's master it."

### Screen Recording Cues
- [ ] Show `/etc/sv/` — list available services
- [ ] Show `/var/service/` — active services (symlinks)
- [ ] Show service structure: `/etc/sv/dhcpcd/run`, `log/run`, `finish`
- [ ] Explain: no daemon-reload, no enable/disable — just symlinks

### Commands to Run
```bash
# List available services
ls /etc/sv/

# List enabled services
ls /var/service/

# View a service run script
cat /etc/sv/dhcpcd/run
cat /etc/sv/dhcpcd/log/run
```

### Expected Output
```
# ls /etc/sv/
acpid      dbus       dhcpcd     nginx      sshd       udevd
agetty-tty1  dhcpcd-eth0  foot       nftables   syslogd    wpa_supplicant
...

# ls /var/service/
acpid  dbus  dhcpcd  nftables  sshd  syslogd  udevd

# cat /etc/sv/dhcpcd/run
#!/bin/sh
exec dhcpcd -f /etc/dhcpcd.conf -n

# cat /etc/sv/dhcpcd/log/run
#!/bin/sh
exec svlogd -tt /var/log/dhcpcd
```

### Troubleshooting Tips
- **Service not starting:** Check `sv status <service>` — shows pid, uptime, or error
- **Run script not executable:** `chmod +x /etc/sv/myservice/run`
- **Log not rotating:** Ensure `log/run` uses `svlogd` with `/var/log/<service>`

---

## Segment 2: runit Service Management (0:45–2:15)

### Narration
> "Core commands: `sv up`, `down`, `restart`, `status`, `once`. Services auto-restart on crash. Let's manage services, create a custom one, and handle dependencies."

### Screen Recording Cues
- [ ] Start/stop service: `sv up nginx`, `sv down nginx`
- [ ] Check status: `sv status nginx`
- [ ] Restart: `sv restart nginx`
- [ ] Enable permanently: `ln -s /etc/sv/nginx /var/service/`
- [ ] Disable: `rm /var/service/nginx`
- [ ] Create custom service: `/etc/sv/myscript/run`
- [ ] Show dependency ordering: `touch /etc/sv/nginx/down` (don't start), `sv up nginx` after deps

### Commands to Run
```bash
# Service control
sv up nginx
sv down nginx
sv restart nginx
sv status nginx
sv once nginx          # run once, don't supervise

# Enable/disable (symlink)
ln -s /etc/sv/nginx /var/service/    # enable
rm /var/service/nginx                # disable

# Check all services
sv status /var/service/*

# Create custom service
cat > /etc/sv/myapp/run << 'EOF'
#!/bin/sh
exec 2>&1
exec /usr/bin/myapp --config /etc/myapp/config.toml
EOF
chmod +x /etc/sv/myapp/run

# Optional: log service
mkdir -p /etc/sv/myapp/log
cat > /etc/sv/myapp/log/run << 'EOF'
#!/bin/sh
exec svlogd -tt /var/log/myapp
EOF
chmod +x /etc/sv/myapp/log/run

# Enable
ln -s /etc/sv/myapp /var/service/
```

### Expected Output
```
# sv status nginx
run: nginx: (pid 1234) 45s; run: log: (pid 1235) 45s

# sv status /var/service/*
run: acpid: (pid 567) 1h; run: log: (pid 568) 1h
run: dbus: (pid 789) 1h; run: log: (pid 790) 1h
run: dhcpcd: (pid 101) 1h; run: log: (pid 102) 1h
down: nginx: 0s; normally up
run: sshd: (pid 202) 1h; run: log: (pid 203) 1h
```

### Troubleshooting Tips
- **Service flapping (restart loop):** Check `run` script — must `exec` the daemon, not fork. Use `exec 2>&1` to capture stderr.
- **Dependency not ready:** Use `sv wait <dep>` in `run` script, or order symlinks in `/var/service/` (runit starts in parallel, no ordering)
- **Service hangs on stop:** Add `finish` script for cleanup: `cat /etc/sv/mysvc/finish`
- **Log directory missing:** `mkdir -p /var/log/mysvc` before enabling

---

## Segment 3: udevd Rules & Hardware (2:15–3:30)

### Narration
> "udevd manages device nodes and triggers. RUSTOS uses eudev (udev fork). Custom rules go in `/etc/udev/rules.d/`. We'll write rules for USB devices, set permissions, and trigger scripts."

### Screen Recording Cues
- [ ] Show `/etc/udev/rules.d/` — existing rules
- [ ] Create rule for YubiKey: `SUBSYSTEM=="usb", ATTR{idVendor}=="1050", TAG+="uaccess"`
- [ ] Create rule for custom device: `ACTION=="add", RUN+="/usr/bin/myscript.sh"`
- [ ] Reload rules: `udevadm control --reload-rules && udevadm trigger`
- [ ] Test: `udevadm test /sys/class/tty/ttyUSB0`

### Commands to Run
```bash
# List current rules
ls /etc/udev/rules.d/

# Create custom rule (e.g., for Arduino)
cat > /etc/udev/rules.d/99-arduino.rules << 'EOF'
# Arduino Uno
SUBSYSTEM=="tty", ATTRS{idVendor}=="2341", ATTRS{idProduct}=="0043", MODE="0666", GROUP="dialout", SYMLINK+="arduino"
EOF

# Reload and trigger
udevadm control --reload-rules
udevadm trigger

# Test rule match
udevadm test /sys/class/tty/ttyACM0

# Monitor events in real-time
udevadm monitor -u

# List device properties
udevadm info -a -n /dev/ttyACM0
```

### Expected Output
```
# udevadm test /sys/class/tty/ttyACM0
calling: test
version 256
This program is for debugging only, it does not run any program
specified by a RUN key. It may show incorrect results, because
some values may be different, or not available at a simulation run.

=== trie on-disk ===
tool version:          256
file size:         6.78 MB
header size:          80 bytes
strings:            1.84 MB
nodes:              4.56 MB

load module index: 0
...
ID_UDEV_RULE: 99-arduino.rules
ID_VENDOR_ID: 2341
ID_MODEL_ID: 0043
SYMLINK: arduino
MODE: 0666
GROUP: dialout
```

### Troubleshooting Tips
- **Rule not applying:** Check syntax with `udevadm test`, ensure file ends in `.rules`
- **Permission denied:** Add user to group: `usermod -aG dialout $USER`, re-login
- **RUN script not executing:** RUN only works for short scripts — use systemd-style `SYSTEMD_WANTS` or trigger a service instead
- **Persistent naming:** Use `SYMLINK+=` for stable device names (e.g., `/dev/arduino`)

---

## Segment 4: dhcpcd vs NetworkManager (3:30–5:00)

### Narration
> "RUSTOS defaults to `dhcpcd` — lightweight, daemonless DHCP client. `NetworkManager` is available for complex Wi-Fi, VPN, mobile broadband. We'll configure both and show when to use which."

### Screen Recording Cues
- [ ] Show dhcpcd config: `/etc/dhcpcd.conf` — static IP, hostname, fallback
- [ ] Enable dhcpcd: `ln -s /etc/sv/dhcpcd /var/service/`
- [ ] Show NetworkManager: `nmtui` TUI, `nmcli` CLI
- [ ] Show conflict: both managing same interface — disable one
- [ ] Demonstrate Wi-Fi with nmcli: `nmcli dev wifi connect "SSID" password "pass"`

### Commands to Run
```bash
# dhcpcd config
cat /etc/dhcpcd.conf

# Example static IP config
cat >> /etc/dhcpcd.conf << 'EOF'
interface eth0
static ip_address=192.168.1.100/24
static routers=192.168.1.1
static domain_name_servers=1.1.1.1 8.8.8.8
EOF

# Enable dhcpcd
ln -s /etc/sv/dhcpcd /var/service/
sv up dhcpcd

# NetworkManager (if installed)
sudo xbps-install NetworkManager networkmanager-qt
ln -s /etc/sv/NetworkManager /var/service/
sv up NetworkManager

# nmcli examples
nmcli device status
nmcli connection show
nmcli dev wifi list
nmcli dev wifi connect "MyWiFi" password "secret123"
nmcli con mod "MyWiFi" ipv4.method manual ipv4.addresses 192.168.1.50/24 ipv4.gateway 192.168.1.1 ipv4.dns "1.1.1.1"

# Disable dhcpcd if using NetworkManager
sv down dhcpcd
rm /var/service/dhcpcd
```

### Expected Output
```
# nmcli device status
DEVICE  TYPE      STATE         CONNECTION
eth0    ethernet  connected     Wired connection 1
wlan0   wifi      disconnected  --

# nmcli dev wifi connect "MyWiFi" password "secret123"
Device 'wlan0' successfully activated with 'abc12345-6789-...'.
```

### Troubleshooting Tips
- **Both managing interface:** `ip link` shows two IPs — disable one service
- **dhcpcd not getting IPv6:** Add `ipv6rs` to interface config, or `slaac private`
- **NetworkManager Wi-Fi not showing:** `rfkill list` — unblock with `rfkill unblock wifi`
- **DNS not working:** Check `/etc/resolv.conf` — dhcpcd and NM both manage it, last writer wins
- **VPN:** Use NetworkManager — `nmcli con import type wireguard file wg0.conf`

---

## Segment 5: Firewall (nftables) (5:00–7:00)

### Narration
> "RUSTOS uses nftables — the modern Linux firewall. Rules in `/etc/nftables.conf`. We'll create a secure default-deny policy, allow SSH, HTTP/HTTPS, and custom ports."

### Screen Recording Cues
- [ ] Show default `/etc/nftables.conf`
- [ ] Explain tables, chains, rules
- [ ] Create custom config: input policy drop, allow established, allow SSH (22), HTTP (80), HTTPS (443)
- [ ] Test: `nft list ruleset`
- [ ] Enable nftables service
- [ ] Show `nft monitor trace` for debugging

### Commands to Run
```bash
# View current ruleset
nft list ruleset

# Edit config
nvim /etc/nftables.conf

# Test config syntax
nft -c /etc/nftables.conf

# Apply rules
nft -f /etc/nftables.conf

# Enable service
ln -s /etc/sv/nftables /var/service/
sv up nftables

# Monitor packets
nft monitor trace
```

### Expected Output — /etc/nftables.conf
```bash
#!/usr/sbin/nft -f

# RUSTOS nftables configuration
# Default deny, explicit allow

flush ruleset

# Table for IPv4/IPv6
table inet filter {
    # Input chain - incoming to host
    chain input {
        type filter hook input priority 0; policy drop;

        # Allow loopback
        iif "lo" accept

        # Allow established/related
        ct state established,related accept

        # Allow ICMP (ping, etc.)
        ip protocol icmp accept
        ip6 nexthdr icmpv6 accept

        # Allow SSH (rate limited)
        tcp dport 22 ct state new limit rate 5/minute accept

        # Allow HTTP/HTTPS
        tcp dport { 80, 443 } accept

        # Allow custom services (edit as needed)
        # tcp dport 8080 accept   # Custom web
        # udp dport 51820 accept  # WireGuard

        # Log dropped packets (optional)
        # log prefix "nft-drop: " level info
    }

    # Forward chain - for routing/containers
    chain forward {
        type filter hook forward priority 0; policy drop;

        # Allow established/related
        ct state established,related accept

        # Allow container traffic (podman)
        iifname "cni-*" accept
        oifname "cni-*" accept
    }

    # Output chain - outgoing from host
    chain output {
        type filter hook output priority 0; policy accept;
    }
}

# Table for NAT (if routing)
table ip nat {
    chain prerouting {
        type nat hook prerouting priority 0; policy accept;
    }
    chain postrouting {
        type nat hook postrouting priority 100; policy accept;
        # Masquerade for containers
        oifname != "lo" ip saddr 10.88.0.0/16 masquerade
    }
}
```

### Expected Output — Verification
```
# nft list ruleset
table inet filter {
    chain input {
        type filter hook input priority 0; policy drop;
        iif "lo" accept
        ct state established,related accept
        ip protocol icmp accept
        ip6 nexthdr icmpv6 accept
        tcp dport 22 ct state new limit rate 5/minute accept
        tcp dport { 80, 443 } accept
    }
    chain forward { ... }
    chain output { ... }
}
table ip nat { ... }
```

### Troubleshooting Tips
- **Locked out via SSH:** Ensure `tcp dport 22` rule exists before enabling. Test with `nft -c` first.
- **Container networking broken:** Add `cni-*` interface rules to forward chain
- **Rules not persisting:** nftables service loads `/etc/nftables.conf` on boot — verify `sv status nftables`
- **Debug drops:** Add `log prefix "nft-drop: "` rule before policy drop, check `dmesg` or `journalctl -k`
- **Rate limiting:** Adjust `limit rate` for SSH based on threat model

---

## Segment 6: Backup/Restore (xbps-pkgdb) (7:00–8:30)

### Narration
> "RUSTOS package database (`/var/db/xbps/`) is the source of truth. `xbps-pkgdb` audits, repairs, and backs it up. We'll backup installed packages, config files, and restore to a fresh system."

### Screen Recording Cues
- [ ] Audit database: `xbps-pkgdb -a`
- [ ] List installed packages: `xbps-query -l > packages.txt`
- [ ] Backup config: `tar -czf etc-backup.tar.gz /etc`
- [ ] Backup package database: `cp -r /var/db/xbps ~/xbps-db-backup`
- [ ] Restore on new system: `xbps-install -S $(cat packages.txt)`
- [ ] Verify: `xbps-pkgdb -a`

### Commands to Run
```bash
# Audit package database
xbps-pkgdb -a

# List explicitly installed packages (manual)
xbps-query -m manual > ~/packages-manual.txt

# List all packages
xbps-query -l > ~/packages-all.txt

# Backup /etc
sudo tar -czf ~/etc-backup-$(date +%F).tar.gz /etc

# Backup package database
sudo cp -r /var/db/xbps ~/xbps-db-backup-$(date +%F)

# Full system backup (excluding runtime)
sudo tar -czf ~/rustos-backup-$(date +%F).tar.gz \
    --exclude=/proc --exclude=/sys --exclude=/dev \
    --exclude=/run --exclude=/tmp --exclude=/var/cache \
    --exclude=/var/tmp --exclude=/home/*/.cache \
    /etc /var/db/xbps /home /root /opt /usr/local 2>/dev/null

# Restore packages on new system
sudo xbps-install -S $(cat ~/packages-manual.txt)

# Verify restore
xbps-pkgdb -a
```

### Expected Output
```
# xbps-pkgdb -a
[*] Auditing package database...
[*] 2847 packages audited, 0 errors, 0 warnings

# xbps-query -m manual (first 10)
alsa-utils
bash
coreutils
docker
foot
git
neovim
niri
rust
waybar

# Restore
[*] Installing 247 packages from ~/packages-manual.txt...
[*] Downloading...
[*] Installing...
[*] Done.
```

### Troubleshooting Tips
- **Database corruption:** `xbps-pkgdb -a` shows errors — `xbps-install -f <pkg>` to fix individual, or restore from backup
- **Config files not tracked:** xbps only tracks package-owned files — backup `/etc` separately
- **Package list too long:** Use `xbps-query -m manual` for explicit installs only (smaller, faster restore)
- **Version mismatch on restore:** Packages upgrade to latest in repo — pin with `xbps-install -m hold` if needed

---

## Segment 7: Logs, Monitoring & Troubleshooting (8:30–10:00)

### Narration
> "runit logs via svlogd in `/var/log/<service>/`. Kernel logs via `dmesg`. We'll cover log viewing, log rotation, and essential troubleshooting commands."

### Screen Recording Cues
- [ ] Show `/var/log/` structure
- [ ] View service log: `tail -f /var/log/nginx/current`
- [ ] Show svlogd format: `@4000000065a1b2c3...`
- [ ] Convert timestamp: `tai64nlocal < /var/log/nginx/current`
- [ ] Kernel logs: `dmesg -T`, `journalctl -k` (if systemd-journald installed)
- [ ] Process inspection: `ps aux`, `pstree`, `sv status`
- [ ] Disk space: `df -h`, `du -sh /var/log/*`

### Commands to Run
```bash
# Service logs
tail -f /var/log/dhcpcd/current
tail -f /var/log/sshd/current

# Convert svlogd timestamps
tai64nlocal < /var/log/nginx/current

# Kernel logs
dmesg -T | tail -20
# If journald installed:
journalctl -k -f

# All logs
ls -la /var/log/

# Disk usage
df -h /
du -sh /var/log/*

# Process tree
pstree -p

# runit status
sv status /var/service/*

# Network connections
ss -tulpn

# Open files
lsof -p <pid>
```

### Expected Output
```
# tai64nlocal < /var/log/dhcpcd/current
2024-01-15 14:30:12.123 dhcpcd[123]: eth0: leased 192.168.1.42 for 86400 seconds
2024-01-15 14:30:12.456 dhcpcd[123]: eth0: adding route to 192.168.1.0/24
2024-01-15 14:30:12.789 dhcpcd[123]: eth0: adding default route via 192.168.1.1

# pstree -p
runit(1)─┬─acpid(567)
         ├─dbus-daemon(789)
         ├─dhcpcd(101)
         ├─nginx(1234)─┬─nginx(1235)
         │             └─nginx(1236)
         ├─sshd(202)
         ├─svlogd(568)───svlogd(569)
         └─udevd(303)
```

### Troubleshooting Tips
- **Log rotation:** svlogd rotates automatically (default 100MB, 10 files). Configure in `log/run`: `exec svlogd -tt -s 10000000 -n 20 /var/log/mysvc`
- **No logs:** Check service has `log/run` with `svlogd`, and `/var/log/<service>` exists
- **High disk usage:** `du -sh /var/log/*` — clean old logs or reduce rotation size
- **Service won't start:** `sv status <svc>` shows error — check `run` script, run manually to debug
- **Network issues:** `ss -tulpn` shows listening ports, `ip route` shows routes, `ping`/`tracepath` for connectivity

---

## Post-Video Resources

### Links to Show in Description
- runit Documentation: http://smarden.org/runit/
- eudev Rules: https://github.com/gentoo/eudev/tree/master/docs
- dhcpcd Manual: https://roy.marples.name/projects/dhcpcd/
- NetworkManager: https://networkmanager.dev/docs/api/latest/
- nftables Wiki: https://wiki.nftables.org/
- xbps-pkgdb Manual: https://man.voidlinux.org/xbps-pkgdb.8

### Common Issues FAQ
1. **"Service not starting"** — Check `sv status`, run `run` script manually to see error
2. **"Network not working after install"** — Enable `dhcpcd` or `NetworkManager` service
3. **"Firewall blocking SSH"** — Ensure nftables rule for port 22 before enabling service
4. **"Package database locked"** — `rm /var/db/xbps/lock` (if no xbps running)
5. **"Log timestamps unreadable"** — Pipe through `tai64nlocal`

---

## Production Notes
- **B-roll:** Terminal showing `sv status` color output, `nft monitor trace` live
- **Graphics:** runit service state diagram (down → run → finish → down)
- **Callouts:** "⚡ runit: no daemon-reload, ever" on service management
- **Chapters:** YouTube timestamps per subsystem
- **Thumbnail:** "RUSTOS Sysadmin" + terminal + gear + firewall shield