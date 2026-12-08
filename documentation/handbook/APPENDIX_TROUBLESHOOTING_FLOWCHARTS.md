# Appendix C: Troubleshooting Flowcharts

## Overview

Visual troubleshooting flowcharts for common RUSTOS issues. Each flowchart provides a step-by-step decision tree to diagnose and resolve problems.

---

## 1. Boot Issues Flowchart

```mermaid
flowchart TD
    A[System won't boot] --> B{GRUB menu appears?}
    B -->|No| C[Check BIOS/UEFI boot order]
    B -->|Yes| D{Select RUSTOS entry}
    D --> E{Kernel loads?}
    E -->|No| F[Check kernel/initrd paths in GRUB]
    E -->|Yes| G{Initrd loads?}
    G -->|No| H[Regenerate initramfs: dracut --force --hostonly]
    G -->|Yes| I{Root filesystem mounts?}
    I -->|No| J[Check root= parameter in GRUB]
    J --> K{Correct UUID/LABEL?}
    K -->|No| L[Update GRUB with correct root=]
    K -->|Yes| M[Check filesystem integrity]
    I -->|Yes| N{runit starts?}
    N -->|No| O[Check /sbin/init symlink]
    O --> P{Points to runit?}
    P -->|No| Q[Reinstall base-system]
    P -->|Yes| R[Check runit stage 1 scripts]
    N -->|Yes| S{Services start?}
    S -->|No| T[Check service logs: tail -f /var/log/*/current]
    S -->|Yes| U[System booted successfully!]
    
    style A fill:#f99
    style U fill:#9f9
    style C fill:#ff9
    style F fill:#ff9
    style H fill:#ff9
    style J fill:#ff9
    style L fill:#ff9
    style M fill:#ff9
    style O fill:#ff9
    style Q fill:#ff9
    style R fill:#ff9
    style T fill:#ff9
```

### Quick Commands

```bash
# At GRUB menu: press 'e' to edit
# Add to kernel line: loglevel=7 debug ignore_loglevel rd.debug

# Regenerate initramfs
dracut --force --hostonly --kver 6.12.11_1

# Check root UUID
blkid | grep -E "PARTLABEL|UUID"

# Check init symlink
ls -l /sbin/init

# View boot logs
dmesg -T | head -50
```

---

## 2. Network Issues Flowchart

```mermaid
flowchart TD
    A[No network connectivity] --> B{Interface exists?}
    B -->|No| C[Check hardware: lspci -k \| grep -A3 -i net]
    B -->|Yes| D{Interface UP?}
    D -->|No| E[ip link set eth0 up]
    D -->|Yes| F{IP address assigned?}
    F -->|No| G{dhcpcd running?}
    G -->|No| H[Start dhcpcd: sv up dhcpcd]
    G -->|Yes| I[Check dhcpcd logs: tail -f /var/log/dhcpcd/current]
    F -->|Yes| J{Default gateway?}
    J -->|No| K[Check dhcpcd config for static routes]
    J -->|Yes| L{DNS resolution works?}
    L -->|No| M[Check /etc/resolv.conf]
    M --> N{Nameservers correct?}
    N -->|No| O[Update resolv.conf or dhcpcd.conf]
    N -->|Yes| P[Test with dig @1.1.1.1 google.com]
    L -->|Yes| Q{Ping external IP?}
    Q -->|No| R[Check firewall: nft list ruleset]
    Q -->|Yes| S[Network working!]
    
    style A fill:#f99
    style S fill:#9f9
    style C fill:#ff9
    style E fill:#ff9
    style H fill:#ff9
    style I fill:#ff9
    style K fill:#ff9
    style O fill:#ff9
    style P fill:#ff9
    style R fill:#ff9
```

### Quick Commands

```bash
# Check interface
ip link show
ip addr show

# Start dhcpcd
sv up dhcpcd
dhcpcd -B eth0

# Check routes
ip route show

# Check DNS
cat /etc/resolv.conf
dig @1.1.1.1 google.com

# Check firewall
nft list ruleset
```

---

## 3. WiFi Issues Flowchart

```mermaid
flowchart TD
    A[WiFi not working] --> B{Wireless hardware detected?}
    B -->|No| C[lspci -k \| grep -i wireless]
    C --> D{Driver loaded?}
    D -->|No| E[modprobe driver_name]
    D -->|Yes| F[Check firmware: dmesg \| grep -i firmware]
    B -->|Yes| G{wpa_supplicant running?}
    G -->|No| H[Start wpa_supplicant service]
    G -->|Yes| I{Config correct?}
    I -->|No| J[Check /etc/wpa_supplicant/wpa_supplicant.conf]
    I -->|Yes| K{Can scan networks?}
    K -->|No| L[iw dev wlan0 scan]
    K -->|Yes| M{Can connect?}
    M -->|No| N[Check wpa_cli status]
    M -->|Yes| O{IP assigned?}
    O -->|No| P[Check dhcpcd on wlan0]
    O -->|Yes| Q[WiFi working!]
    
    style A fill:#f99
    style Q fill:#9f9
    style C fill:#ff9
    style E fill:#ff9
    style F fill:#ff9
    style H fill:#ff9
    style J fill:#ff9
    style L fill:#ff9
    style N fill:#ff9
    style P fill:#ff9
```

### Quick Commands

```bash
# Check hardware
lspci -k | grep -A3 -i wireless
lsusb | grep -i wireless

# Check driver
dmesg -T | grep -i firmware

# Configure WiFi
wpa_passphrase "SSID" "password" >> /etc/wpa_supplicant/wpa_supplicant.conf

# Start service
sv up wpa_supplicant

# Check status
wpa_cli -i wlan0 status
wpa_cli -i wlan0 scan_results

# Get IP
dhcpcd -B wlan0
```

---

## 4. Package Manager (XBPS) Issues Flowchart

```mermaid
flowchart TD
    A[XBPS error] --> B{Signature verification failed?}
    B -->|Yes| C[Refresh keys: xbps-install -S]
    C --> D[Still fails?]
    D -->|Yes| E[Remove keys: rm -rf /var/db/xbps/keys/* && xbps-install -S]
    B -->|No| F{Transaction lock held?}
    F -->|Yes| G[Check running: ps aux \| grep xbps]
    G --> H{No xbps running?}
    H -->|Yes| I[Remove lock: rm /var/db/xbps/lock]
    F -->|No| J{Broken dependencies?}
    J -->|Yes| K[Fix: xbps-pkgdb -d && xbps-install -f $(xbps-query -l \| awk '{print $2}')]
    J -->|No| L{Repository metadata corrupted?}
    L -->|Yes| M[Clean: rm -rf /var/db/xbps/repo-* && xbps-install -S]
    L -->|No| N{Package not found?}
    N -->|Yes| O[Update repos: xbps-install -S && xbps-query -Rs package]
    N -->|No| P{Conflicting packages?}
    P -->|Yes| Q[Check: xbps-query -C && remove conflict]
    P -->|No| R{Disk full?}
    R -->|Yes| S[Clean: xbps-remove -Oo && rm -rf /var/cache/xbps/*]
    R -->|No| T[Check logs: /var/log/xbps.log]
    
    style A fill:#f99
    style C fill:#ff9
    style E fill:#ff9
    style G fill:#ff9
    style I fill:#ff9
    style K fill:#ff9
    style M fill:#ff9
    style O fill:#ff9
    style Q fill:#ff9
    style S fill:#ff9
    style T fill:#ff9
```

### Quick Commands

```bash
# Refresh keys
xbps-install -S

# Fix broken deps
xbps-pkgdb -d
xbps-install -f $(xbps-query -l | awk '{print $2}')

# Clean repo metadata
rm -rf /var/db/xbps/repo-*
xbps-install -S

# Search package
xbps-query -Rs package-name

# Check conflicts
xbps-query -C

# Clean cache
xbps-remove -Oo
rm -rf /var/cache/xbps/*
```

---

## 5. Service (runit) Issues Flowchart

```mermaid
flowchart TD
    A[Service not working] --> B{Service enabled?}
    B -->|No| C[Enable: ln -s /etc/sv/svc /etc/runit/runsvdir/default/]
    B -->|Yes| D{Service status?}
    D -->|down| E[Check logs: tail -f /var/log/svc/current]
    E --> F{Error in logs?}
    F -->|Yes| G[Fix error and restart]
    F -->|No| H[Run manually: /etc/sv/svc/run]
    H --> I{Error shown?}
    I -->|Yes| J[Fix error]
    I -->|No| K[Check dependencies]
    D -->|run| L{Restarting repeatedly?}
    L -->|Yes| M[Check finish script]
    M --> N{OOM killer?}
    N -->|Yes| O[dmesg \| grep -i 'out of memory']
    N -->|No| P[Check exit code in sv status]
    L -->|No| Q{Service responding?}
    Q -->|No| R[Check port/listener]
    Q -->|Yes| S[Service working!]
    
    style A fill:#f99
    style S fill:#9f9
    style C fill:#ff9
    style E fill:#ff9
    style G fill:#ff9
    style H fill:#ff9
    style J fill:#ff9
    style K fill:#ff9
    style M fill:#ff9
    style O fill:#ff9
    style P fill:#ff9
    style R fill:#ff9
```

### Quick Commands

```bash
# Check status
sv status /etc/sv/svc

# View logs
tail -f /var/log/svc/current

# Run manually for debugging
/etc/sv/svc/run

# Restart
sv restart svc

# Check all services
sv status /etc/runit/runsvdir/default/*

# Enable service
ln -s /etc/sv/svc /etc/runit/runsvdir/default/

# Disable service
rm /etc/runit/runsvdir/default/svc
```

---

## 6. Desktop Environment (niri/Wayland) Issues Flowchart

```mermaid
flowchart TD
    A[niri/Wayland issue] --> B{niri starts?}
    B -->|No| C[Check Wayland session: echo $WAYLAND_DISPLAY]
    C --> D{GPU driver loaded?}
    D -->|No| E[lspci -k \| grep -A3 -i vga]
    E --> F[Install firmware: xbps-install -S linux-firmware]
    D -->|Yes| G[Start niri manually for logs]
    G --> H{Error in output?}
    H -->|Yes| I[Fix reported error]
    H -->|No| J[Check dmesg for DRM errors]
    B -->|Yes| K{waybar not showing?}
    K -->|Yes| L[Test config: waybar -c config -s style.css]
    L --> M{Syntax error?}
    M -->|Yes| N[Fix JSON/CSS syntax]
    M -->|No| O[Check module config]
    K -->|No| P{Apps not themed?}
    P -->|Yes| Q[Check GTK_THEME env var]
    Q --> R{GTK apps?}
    R -->|Yes| S[Run gtk3-demo/gtk4-demo]
    R -->|No| T[Check QT_QPA_PLATFORMTHEME=qt6ct]
    T --> U[Run qt6ct]
    P -->|No| V{yamiwall not changing?}
    V -->|Yes| W[Check wallpaper dir exists]
    W --> X[Check IPC socket]
    X --> Y[Run in foreground for logs]
    V -->|No| Z[Check fonts: fc-cache -fv]
    
    style A fill:#f99
    style Z fill:#9f9
    style C fill:#ff9
    style E fill:#ff9
    style F fill:#ff9
    style G fill:#ff9
    style I fill:#ff9
    style J fill:#ff9
    style L fill:#ff9
    style N fill:#ff9
    style O fill:#ff9
    style Q fill:#ff9
    style S fill:#ff9
    style T fill:#ff9
    style U fill:#ff9
    style W fill:#ff9
    style X fill:#ff9
    style Y fill:#ff9
```

### Quick Commands

```bash
# Check niri
niri --version
niri 2>&1 | head -20

# Check waybar
waybar -c ~/.config/waybar/config -s ~/.config/waybar/style.css

# Check yamiwall
yamiwall-ctl get

# Reload niri config
niri msg action reload-config

# Check fonts
fc-cache -fv
fc-list | grep -i jetbrains

# Check GTK theme
gtk3-demo
gtk4-demo

# Check Qt theme
qt6ct
```

---

## 7. Audio Issues Flowchart

```mermaid
flowchart TD
    A[No audio] --> B{PipeWire running?}
    B -->|No| C[Start: systemctl --user start pipewire wireplumber]
    B -->|Yes| D{Devices detected?}
    D -->|No| E[wpctl status]
    E --> F{ALSA devices exist?}
    F -->|No| G[lspci -k \| grep -i audio]
    G --> H[Check kernel modules: snd_hda_intel, snd_usb_audio]
    F -->|Yes| I[Check WirePlumber logs]
    D -->|Yes| J{Default sink set?}
    J -->|No| K[wpctl set-default <id>]
    J -->|Yes| L{Muted or volume 0?}
    L -->|Yes| M[wpctl set-volume @DEFAULT_AUDIO_SINK@ 50%]
    M --> N[wpctl set-mute @DEFAULT_AUDIO_SINK@ 0]
    L -->|No| O{Correct output device?}
    O -->|No| P[wpctl set-default <correct_device>]
    O -->|Yes| Q[Test: speaker-test -c 2 -t wav]
    
    style A fill:#f99
    style Q fill:#9f9
    style C fill:#ff9
    style E fill:#ff9
    style G fill:#ff9
    style H fill:#ff9
    style I fill:#ff9
    style K fill:#ff9
    style M fill:#ff9
    style N fill:#ff9
    style P fill:#ff9
```

### Quick Commands

```bash
# Check PipeWire
systemctl --user status pipewire wireplumber

# List devices
wpctl status

# Set default sink
wpctl set-default 42

# Volume
wpctl set-volume @DEFAULT_AUDIO_SINK@ 50%
wpctl set-mute @DEFAULT_AUDIO_SINK@ 0

# Test
speaker-test -c 2 -t wav

# Restart
systemctl --user restart pipewire wireplumber
```

---

## 8. Container (Podman) Issues Flowchart

```mermaid
flowchart TD
    A[Container issue] --> B{Image pulls?}
    B -->|No| C[Check registry auth: podman login]
    C --> D[Check network connectivity]
    B -->|Yes| E{Container starts?}
    E -->|No| F[Check logs: podman logs container]
    F --> G{Exit code?}
    G -->|125| H[Image error - check architecture]
    G -->|126| I[Command not found in image]
    G -->|127| J[Command not executable]
    G -->|137| K[SIGKILL - OOM or timeout]
    G -->|139| L[SIGSEGV - app crash]
    G -->|0| M[Exited cleanly - check cmd]
    E -->|Yes| N{Port accessible?}
    N -->|No| O[Check port mapping: -p host:container]
    O --> P[Check firewall: nft list ruleset]
    N -->|Yes| Q{Volume mount works?}
    Q -->|No| R[Check SELinux/AppArmor: :Z or :z suffix]
    Q -->|Yes| R2{Performance OK?}
    R2 -->|No| S[Check resources: podman stats]
    R2 -->|Yes| T[Container working!]
    
    style A fill:#f99
    style T fill:#9f9
    style C fill:#ff9
    style D fill:#ff9
    style F fill:#ff9
    style H fill:#ff9
    style I fill:#ff9
    style J fill:#ff9
    style K fill:#ff9
    style L fill:#ff9
    style M fill:#ff9
    style O fill:#ff9
    style P fill:#ff9
    style R fill:#ff9
    style S fill:#ff9
```

### Quick Commands

```bash
# Login to registry
podman login registry.example.com

# Check logs
podman logs -f container_name

# Check resource usage
podman stats

# Port mapping
podman run -p 8080:80 nginx

# Volume with SELinux
podman run -v /host/path:/container/path:Z nginx

# Check container
podman inspect container_name
```

---

## 9. Kernel/Module Issues Flowchart

```mermaid
flowchart TD
    A[Kernel/module issue] --> B{Module loads?}
    B -->|No| C[Check exists: ls /lib/modules/$(uname -r)/kernel/drivers/]
    C --> D{Exists?}
    D -->|No| E[Reinstall kernel: xbps-install -f linux6.12]
    D -->|Yes| F[modprobe module_name]
    F --> G{Error?}
    G -->|Yes| H[Check deps: modinfo module_name]
    G -->|No| I[Module loaded!]
    B -->|Yes| J{Hardware detected?}
    J -->|No| K[lspci -nn \| grep -i device]
    K --> L[Check kernel config: zcat /proc/config.gz \| grep CONFIG]
    J -->|Yes| M[Check dmesg for errors]
    
    style A fill:#f99
    style I fill:#9f9
    style C fill:#ff9
    style E fill:#ff9
    style F fill:#ff9
    style H fill:#ff9
    style K fill:#ff9
    style L fill:#ff9
    style M fill:#ff9
```

### Quick Commands

```bash
# Load module
modprobe module_name

# Check module info
modinfo module_name

# Check kernel config
zcat /proc/config.gz | grep CONFIG_MODULE_NAME

# Check hardware
lspci -nn
lsusb -t

# View kernel log
dmesg -T | grep -i module_name
```

---

## 10. Performance Issues Flowchart

```mermaid
flowchart TD
    A[System slow] --> B{High CPU?}
    B -->|Yes| C[htop - identify process]
    C --> D{System process?}
    D -->|Yes| E[Check service logs]
    D -->|No| F[User process - investigate]
    B -->|No| G{High memory?}
    G -->|Yes| H[free -h && ps aux --sort=-%mem \| head]
    H --> I{Swap usage high?}
    I -->|Yes| J[Reduce swappiness: sysctl vm.swappiness=10]
    I -->|No| K[Check for memory leaks]
    B -->|No| L{Slow disk I/O?}
    L -->|Yes| M[iotop - identify process]
    M --> N{High wait %?}
    N -->|Yes| O[Check disk health: smartctl -a]
    N -->|No| P[Check filesystem: fsck]
    B -->|No| Q{Slow network?}
    Q -->|Yes| R[iftop/nethogs - identify traffic]
    Q -->|No| S[Check for runaway processes]
    
    style A fill:#f99
    style S fill:#9f9
    style C fill:#ff9
    style E fill:#ff9
    style F fill:#ff9
    style H fill:#ff9
    style J fill:#ff9
    style K fill:#ff9
    style M fill:#ff9
    style O fill:#ff9
    style P fill:#ff9
    style R fill:#ff9
```

### Quick Commands

```bash
# CPU
htop
top

# Memory
free -h
ps aux --sort=-%mem | head

# Swappiness
sysctl vm.swappiness=10

# Disk I/O
iotop
iostat -x 1

# Network
iftop -i eth0
nethogs eth0

# Disk health
smartctl -a /dev/nvme0n1
```

---

## Emergency Recovery Procedures

### Single User Mode

```bash
# At GRUB menu:
# 1. Press 'e' on boot entry
# 2. Add to kernel line: single
# 3. Press Ctrl+x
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

---

## Log Collection Script

```bash
#!/bin/bash
# collect-logs.sh - Run before reporting issues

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