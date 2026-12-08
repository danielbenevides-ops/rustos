# Security Hardening

## Overview

This chapter covers security hardening for RUSTOS, including **kernel parameters**, **filesystem permissions**, **service isolation**, **firewall configuration**, **mandatory access control (AppArmor)**, **audit logging**, **secure boot**, and **supply chain security**.

---

## Kernel Hardening

### Boot Parameters

```bash
# /etc/default/grub
GRUB_CMDLINE_LINUX_DEFAULT="loglevel=4 quiet \
    # Memory protection
    page_poison=1 slub_debug=FZP \
    # KPTI (Kernel Page Table Isolation)
    pti=on \
    # Spectre/Meltdown mitigations
    spectre_v2=on spec_store_bypass_disable=on \
    # L1TF mitigation
    l1tf=full,force \
    # MDS mitigation
    mds=full,nosmt \
    # TAA mitigation
    tsx_async_abort=full,nosmt \
    # Harden module loading
    module.sig_enforce=1 \
    # Lockdown mode (if using signed kernel)
    lockdown=confidentiality \
    # Restrict kernel logs
    loglevel=4 \
    # Disable debugfs
    debugfs=off \
    # KASLR
    kaslr \
    # Restrict perf
    perf_event_paranoid=3 \
    # Restrict kexec
    kexec_load_disabled=1 \
    # Restrict sysrq
    sysrq_always_enabled=0 \
    # IPMI
    ipmi_si.force_kipmi=0"

# Update GRUB
update-grub
```

### Runtime Kernel Parameters

```bash
# /etc/sysctl.d/99-hardening.conf

# Network hardening
net.ipv4.conf.all.rp_filter = 1
net.ipv4.conf.default.rp_filter = 1
net.ipv4.conf.all.accept_redirects = 0
net.ipv4.conf.default.accept_redirects = 0
net.ipv4.conf.all.secure_redirects = 0
net.ipv4.conf.default.secure_redirects = 0
net.ipv4.conf.all.send_redirects = 0
net.ipv4.conf.default.send_redirects = 0
net.ipv4.conf.all.accept_source_route = 0
net.ipv4.conf.default.accept_source_route = 0
net.ipv4.conf.all.log_martians = 1
net.ipv4.conf.default.log_martians = 1
net.ipv4.icmp_echo_ignore_broadcasts = 1
net.ipv4.icmp_ignore_bogus_error_responses = 1
net.ipv4.tcp_syncookies = 1
net.ipv4.tcp_rfc1337 = 1
net.ipv4.tcp_timestamps = 0
net.ipv6.conf.all.accept_redirects = 0
net.ipv6.conf.default.accept_redirects = 0
net.ipv6.conf.all.accept_source_route = 0
net.ipv6.conf.default.accept_source_route = 0

# Kernel hardening
kernel.kptr_restrict = 2
kernel.dmesg_restrict = 1
kernel.perf_event_paranoid = 3
kernel.yama.ptrace_scope = 2
kernel.kexec_load_disabled = 1
kernel.sysrq = 0
kernel.unprivileged_bpf_disabled = 1
kernel.unprivileged_userns_clone = 0

# Filesystem hardening
fs.protected_hardlinks = 1
fs.protected_symlinks = 1
fs.protected_fifos = 2
fs.protected_regular = 2

# Memory hardening
vm.mmap_rnd_bits = 32
vm.mmap_rnd_compat_bits = 16

# Apply
sysctl --system
```

### Module Blacklisting

```bash
# /etc/modprobe.d/blacklist-hardening.conf

# Uncommon filesystems
blacklist cramfs
blacklist freevxfs
blacklist jffs2
blacklist hfs
blacklist hfsplus
blacklist squashfs
blacklist udf

# Uncommon network protocols
blacklist dccp
blacklist sctp
blacklist rds
blacklist tipc

# Firewire
blacklist firewire-core
blacklist firewire-ohci
blacklist firewire-sbp2

# Bluetooth (if not needed)
# blacklist bluetooth
# blacklist btusb

# USB storage (if not needed)
# blacklist usb-storage

# Webcam (if not needed)
# blacklist uvcvideo
```

---

## Filesystem Hardening

### Mount Options

```fstab
# /etc/fstab

# Root filesystem
UUID=xxxx  /          btrfs  defaults,noatime,compress=zstd,space_cache=v2  0  1

# Boot
UUID=yyyy  /boot      ext4   defaults,noatime,nosuid,nodev,noexec  0  2

# EFI
UUID=zzzz  /boot/efi  vfat   defaults,noatime,nosuid,nodev,noexec,uid=0,gid=0,fmask=0137,dmask=0027  0  2

# Home
UUID=aaaa  /home      btrfs  defaults,noatime,compress=zstd,space_cache=v2,nosuid,nodev  0  2

# Var
UUID=bbbb  /var       btrfs  defaults,noatime,compress=zstd,space_cache=v2,nosuid,nodev,noexec  0  2

# Tmp
tmpfs      /tmp       tmpfs  defaults,nosuid,nodev,noexec,size=2G,mode=1777  0  0

# Var/tmp
tmpfs      /var/tmp   tmpfs  defaults,nosuid,nodev,noexec,size=1G,mode=1777  0  0

# Shared memory
tmpfs      /dev/shm   tmpfs  defaults,nosuid,nodev,noexec,size=4G,mode=1777  0  0
```

### Secure /tmp and /var/tmp

```bash
# Systemd-tmpfiles (if using systemd)
# /etc/tmpfiles.d/tmp.conf
D /tmp 1777 root root 7d
D /var/tmp 1777 root root 30d

# Or with runit - create cleanup service
# /etc/sv/tmp-clean/run
#!/bin/sh
exec 2>&1
while true; do
    find /tmp -type f -atime +7 -delete 2>/dev/null
    find /var/tmp -type f -atime +30 -delete 2>/dev/null
    sleep 86400
done
```

---

## Service Hardening

### runit Service Isolation

```bash
# /etc/sv/secure-service/run
#!/bin/sh
exec 2>&1

# Drop privileges
exec chpst -u serviceuser:servicegroup \
    -P  # No new privileges
    -c 1000000  # Memory limit (bytes)
    -o 100      # Open files limit
    -p 50       # Processes limit
    /usr/bin/secure-service

# With capabilities
# exec chpst -u serviceuser:servicegroup \
#     --cap=CAP_NET_BIND_SERVICE \
#     --cap=CAP_DAC_OVERRIDE \
#     /usr/bin/secure-service
```

### System Services Hardening

```bash
# Disable unused services
# List enabled services
ls -l /etc/runit/runsvdir/default/

# Disable
rm /etc/runit/runsvdir/default/unused-service

# Common services to review:
# - acpid (if no laptop)
# - bluetoothd (if no bluetooth)
# - cupsd (if no printing)
# - avahi-daemon (if no mDNS)
# - saned (if no scanner)
```

### SSH Hardening

```ssh
# /etc/ssh/sshd_config

# Protocol
Protocol 2

# Authentication
PermitRootLogin no
PubkeyAuthentication yes
PasswordAuthentication no
PermitEmptyPasswords no
ChallengeResponseAuthentication no
UsePAM yes

# Network
Port 22
AddressFamily any
ListenAddress 0.0.0.0
# ListenAddress ::

# Hardening
MaxAuthTries 3
MaxSessions 2
LoginGraceTime 30
ClientAliveInterval 300
ClientAliveCountMax 2

# Crypto
Ciphers chacha20-poly1305@openssh.com,aes256-gcm@openssh.com,aes128-gcm@openssh.com
MACs hmac-sha2-512-etm@openssh.com,hmac-sha2-256-etm@openssh.com,hmac-sha2-512,hmac-sha2-256
KexAlgorithms curve25519-sha256,curve25519-sha256@libssh.org,diffie-hellman-group-exchange-sha256

# Logging
SyslogFacility AUTH
LogLevel VERBOSE

# Restrictions
AllowUsers user1 user2
# AllowGroups sshusers
DenyUsers root daemon bin sys sync games man lp mail news uucp proxy www-data backup list irc gnats nobody

# Banner
Banner /etc/ssh/banner.txt

# SFTP
Subsystem sftp internal-sftp
```

```bash
# Generate strong host keys
ssh-keygen -t ed25519 -f /etc/ssh/ssh_host_ed25519_key -N ""
ssh-keygen -t rsa -b 4096 -f /etc/ssh/ssh_host_rsa_key -N ""

# Remove weak keys
rm /etc/ssh/ssh_host_dsa_key*
rm /etc/ssh/ssh_host_ecdsa_key*

# Test config
sshd -t

# Restart
sv restart sshd
```

---

## Firewall Hardening

### Default Deny Policy

```nft
# /etc/nftables.conf
#!/usr/sbin/nft -f

flush ruleset

# Define variables
define INET_IFACE = eth0
define VPN_IFACE = wg0
define LOCAL_NET = 192.168.1.0/24
define ADMIN_IP = 192.168.1.100

table inet filter {
    # Input chain - default drop
    chain input {
        type filter hook input priority filter; policy drop;
        
        # Allow loopback
        iifname "lo" accept
        
        # Allow established/related
        ct state established,related accept
        
        # ICMP - rate limited
        ip protocol icmp icmp type { echo-request, destination-unreachable, time-exceeded, parameter-problem } limit rate 5/second accept
        ip6 nexthdr icmpv6 icmpv6 type { echo-request, destination-unreachable, time-exceeded, parameter-problem, nd-router-advert, nd-neighbor-solicit, nd-neighbor-advert } limit rate 5/second accept
        
        # SSH - only from admin IP with rate limiting
        ip saddr $ADMIN_IP tcp dport 22 ct state new limit rate 3/minute accept
        
        # HTTP/HTTPS - if running web server
        # tcp dport { 80, 443 } accept
        
        # VPN traffic
        iifname $VPN_IFACE accept
        
        # Local network services
        ip saddr $LOCAL_NET tcp dport { 53, 67, 68, 123, 5353 } accept
        ip saddr $LOCAL_NET udp dport { 53, 67, 68, 123, 5353 } accept
        
        # Log dropped packets
        log prefix "FW-DROP-IN: " level info
    }
    
    # Forward chain - default drop
    chain forward {
        type filter hook forward priority filter; policy drop;
        
        # VPN to internet
        iifname $VPN_IFACE oifname $INET_IFACE accept
        iifname $INET_IFACE oifname $VPN_IFACE ct state established,related accept
        
        # Log dropped
        log prefix "FW-DROP-FWD: " level info
    }
    
    # Output chain - default accept (restrict if needed)
    chain output {
        type filter hook output priority filter; policy accept;
        
        # Block outgoing to known bad IPs (using set)
        # ip daddr @blocklist drop
    }
}

table ip nat {
    chain postrouting {
        type nat hook postrouting priority srcnat; policy accept;
        
        # Masquerade VPN
        oifname $INET_IFACE ip saddr 10.0.0.0/24 masquerade
    }
}

# Sets for dynamic blocking
table inet filter {
    set blocklist {
        type ipv4_addr
        flags dynamic,timeout
        elements = { 1.2.3.4 timeout 1h, 5.6.7.8 timeout 30m }
    }
}
```

### Port Knocking

```nft
# Port knocking sequence: 1000 -> 2000 -> 3000 -> open SSH
table inet filter {
    set knock_phase1 {
        type ipv4_addr
        flags dynamic,timeout
        timeout 10s
    }
    set knock_phase2 {
        type ipv4_addr
        flags dynamic,timeout
        timeout 10s
    }
    set knock_phase3 {
        type ipv4_addr
        flags dynamic,timeout
        timeout 30s
    }
    
    chain input {
        # Phase 1
        tcp dport 1000 add @knock_phase1 { ip saddr }
        
        # Phase 2 (must have phase1)
        tcp dport 2000 ip saddr @knock_phase1 add @knock_phase2 { ip saddr }
        
        # Phase 3 (must have phase2)
        tcp dport 3000 ip saddr @knock_phase2 add @knock_phase3 { ip saddr }
        
        # Allow SSH if phase3 complete
        tcp dport 22 ip saddr @knock_phase3 accept
    }
}
```

```bash
# Client knock sequence
for port in 1000 2000 3000; do
    nmap -p $port --host-timeout 100ms target-host
done
ssh target-host
```

---

## AppArmor (Mandatory Access Control)

### Installation

```bash
# Install AppArmor
xbps-install -S apparmor apparmor-profiles apparmor-utils

# Enable kernel parameter
# GRUB_CMDLINE_LINUX_DEFAULT+=" apparmor=1 security=apparmor"

# Enable service
sudo ln -s /etc/sv/apparmor /etc/runit/runsvdir/default/

# Check status
aa-status
```

### Profiles

```bash
# List profiles
aa-status --verbose

# Enforce mode
aa-enforce /etc/apparmor.d/*

# Complain mode (for development)
aa-complain /etc/apparmor.d/*

# Disable profile
ln -s /etc/apparmor.d/profile.name /etc/apparmor.d/disable/
apparmor_parser -R /etc/apparmor.d/profile.name
```

### Custom Profile Example

```apparmor
# /etc/apparmor.d/usr.bin.myapp
#include <tunables/global>

/usr/bin/myapp {
    #include <abstractions/base>
    #include <abstractions/nameservice>
    
    capability net_bind_service,
    capability setuid,
    capability setgid,
    
    # Network
    network inet stream,
    network inet6 stream,
    
    # Files
    /etc/myapp/** r,
    /var/lib/myapp/** rw,
    /var/log/myapp/** w,
    /tmp/myapp/** rw,
    
    # Deny
    deny /etc/shadow r,
    deny /etc/passwd w,
    deny /root/** rw,
    deny /home/** rw,
    
    # Exec
    /usr/bin/myapp ix,
    /usr/bin/bash ix,
    
    # DBus (if needed)
    # dbus (send, receive) bus=system,
    # dbus (send, receive) bus=session,
}
```

### Profile Generation

```bash
# Generate profile from running process
aa-genprof /usr/bin/myapp

# Or use aa-logprof to update from logs
aa-logprof
```

---

## Audit Logging

### Auditd Configuration

```bash
# Install
xbps-install -S audit

# /etc/audit/auditd.conf
log_file = /var/log/audit/audit.log
log_format = RAW
log_group = root
priority_boost = 4
flush = INCREMENTAL_ASYNC
freq = 50
num_logs = 5
disp_qos = lossy
dispatcher = /sbin/audispd
name_format = HOSTNAME
max_log_file = 50
max_log_file_action = ROTATE
space_left = 75
space_left_action = SYSLOG
action_mail_acct = root
admin_space_left = 50
admin_space_left_action = SUSPEND
disk_full_action = SUSPEND
disk_error_action = SUSPEND
use_libwrap = yes
tcp_listen_port = 60
tcp_listen_queue = 5
tcp_max_per_addr = 1
use_kerberos = no
krb5_principal = auditd
distribute_network = no
q_depth = 1000
overflow_action = SYSLOG
max_restarts = 10
plugin_dir = /etc/audit/plugins.d
end_of_event_timeout = 2.000
```

### Audit Rules

```bash
# /etc/audit/rules.d/hardening.rules

# Delete all existing rules
-D

# Buffer size
-b 8192

# Failure mode
-f 1

# Monitor file access
-w /etc/passwd -p wa -k passwd_changes
-w /etc/group -p wa -k group_changes
-w /etc/shadow -p wa -k shadow_changes
-w /etc/sudoers -p wa -k sudoers_changes
-w /etc/ssh/sshd_config -p wa -k sshd_config_changes
-w /etc/nftables.conf -p wa -k firewall_changes

# Monitor authentication
-w /var/log/auth.log -p wa -k auth_log
-w /var/log/lastlog -p wa -k lastlog
-w /var/log/faillog -p wa -k faillog

# Monitor privilege escalation
-a always,exit -F arch=b64 -S execve -F uid=0 -k root_exec
-a always,exit -F arch=b64 -S setuid,setgid,setreuid,setregid -F success=1 -k priv_esc

# Monitor system calls
-a always,exit -F arch=b64 -S mount,umount2 -k mount
-a always,exit -F arch=b64 -S unlink,unlinkat,rename,renameat -F success=1 -k file_delete
-a always,exit -F arch=b64 -S chmod,fchmod,fchmodat -F success=1 -k chmod

# Monitor kernel modules
-w /sbin/insmod -p x -k module_load
-w /sbin/rmmod -p x -k module_unload
-w /sbin/modprobe -p x -k module_probe
-a always,exit -F arch=b64 -S init_module,delete_module -k module_ops

# Monitor network
-a always,exit -F arch=b64 -S socket,connect,accept,bind -k network

# Make configuration immutable
-e 2
```

```bash
# Load rules
augenrules --load

# Check status
auditctl -s

# View logs
ausearch -k passwd_changes
ausearch -k root_exec
aureport --auth
aureport --file
```

---

## Secure Boot

### Setup

```bash
# Install tools
xbps-install -S sbsigntools efitools

# Generate keys
openssl req -new -x509 -newkey rsa:4096 -subj "/CN=RUSTOS Platform Key/" -keyout PK.key -out PK.crt -days 3650 -nodes -sha256
openssl req -new -x509 -newkey rsa:4096 -subj "/CN=RUSTOS Key Exchange Key/" -keyout KEK.key -out KEK.crt -days 3650 -nodes -sha256
openssl req -new -x509 -newkey rsa:4096 -subj "/CN=RUSTOS Signature Database/" -keyout db.key -out db.crt -days 3650 -nodes -sha256

# Convert to DER
openssl x509 -in PK.crt -outform der -out PK.cer
openssl x509 -in KEK.crt -outform der -out KEK.cer
openssl x509 -in db.crt -outform der -out db.cer

# Enroll in firmware (requires UEFI shell or vendor tool)
# KeyTool.efi or vendor-specific utility
```

### Sign Kernel and Modules

```bash
# Sign kernel
sbsign --key db.key --cert db.crt --output vmlinuz-signed vmlinuz

# Sign modules
for module in /lib/modules/$(uname -r)/kernel/drivers/**/*.ko; do
    sbsign --key db.key --cert db.crt --output "$module" "$module"
done

# Configure kernel
# CONFIG_MODULE_SIG_KEY="db.key"
# CONFIG_MODULE_SIG_CERT="db.crt"
```

---

## Supply Chain Security

### Package Verification

```bash
# Verify all installed packages
xbps-pkgdb -a

# Check for modified files
xbps-pkgdb -f

# Verify repository signatures
xbps-install -S

# Pin package versions
xbps-pkgdb -m hold critical-package
```

### Reproducible Builds

```bash
# Build with SOURCE_DATE_EPOCH
export SOURCE_DATE_EPOCH=$(date +%s)

# Use build isolation
./xbps-src -C pkg mypackage

# Verify build output
diff <(xbps-query -f pkg1) <(xbps-query -f pkg2)
```

### Binary Transparency

```bash
# Verify binary hashes
sha256sum /usr/bin/critical-binary

# Compare with known good
# Store hashes in secure location
cat > /etc/rustos/hashes.sha256 << 'EOF'
sha256:abcdef...  /usr/bin/xbps-install
sha256:123456...  /sbin/init
EOF

# Verify periodically
sha256sum -c /etc/rustos/hashes.sha256
```

---

## User Hardening

### Password Policy

```bash
# /etc/login.defs
PASS_MAX_DAYS   90
PASS_MIN_DAYS   1
PASS_MIN_LEN    12
PASS_WARN_AGE   7

# /etc/security/pwquality.conf
minlen = 12
dcredit = -1
ucredit = -1
ocredit = -1
lcredit = -1
minclass = 4
maxrepeat = 3
maxclassrepeat = 2
difok = 8
enforce_for_root
```

### User Limits

```bash
# /etc/security/limits.d/99-hardening.conf

# Core dumps
* hard core 0
* soft core 0

# File size
* hard fsize 100000

# Open files
* hard nofile 1024
* soft nofile 512

# Processes
* hard nproc 100
* soft nproc 50

# Memory
* hard as 1000000
* soft as 500000

# Locks
* hard locks 100
* soft locks 50
```

### Sudo Hardening

```sudoers
# /etc/sudoers.d/hardening
Defaults requiretty
Defaults !visiblepw
Defaults logfile="/var/log/sudo.log"
Defaults log_input, log_output
Defaults iolog_dir="/var/log/sudo-io"
Defaults passwd_tries=3
Defaults timestamp_timeout=5
Defaults umask=0077

# Only allow specific commands
%wheel ALL=(ALL) ALL
# user ALL=(ALL) NOPASSWD: /usr/bin/systemctl restart nginx
```

---

## Monitoring and Alerting

### Log Monitoring

```bash
# /etc/logwatch/conf/logwatch.conf
LogDir = /var/log
TmpDir = /var/cache/logwatch
MailTo = root
MailFrom = logwatch@rustos
Print = No
Save = /var/log/logwatch
Range = yesterday
Detail = Med
Service = All
Format = html
Encode = base64
```

### Intrusion Detection

```bash
# Install AIDE
xbps-install -S aide

# Initialize database
aide --init
mv /var/lib/aide/aide.db.new /var/lib/aide/aide.db

# Check daily
# /etc/cron.daily/aide
#!/bin/sh
aide --check | mail -s "AIDE Report" root

# Or with runit
# /etc/sv/aide-check/run
#!/bin/sh
exec 2>&1
while true; do
    aide --check
    sleep 86400
done
```

### Rootkit Detection

```bash
# Install rkhunter
xbps-install -S rkhunter

# Update
rkhunter --update
rkhunter --propupd

# Scan
rkhunter --check --skip-keypress

# Or chkrootkit
xbps-install -S chkrootkit
chkrootkit
```

---

## Incident Response

### Compromise Checklist

```bash
# 1. Isolate system
# - Disconnect network
# - Preserve evidence

# 2. Collect evidence
# - Memory dump: LiME or AVML
# - Disk image: dd
# - Logs: /var/log/*, journalctl, audit logs

# 3. Analyze
# - Check for rootkits
# - Review audit logs
# - Check running processes
# - Check network connections
# - Review cron jobs
# - Check SSH keys

# 4. Contain
# - Kill malicious processes
# - Block malicious IPs
# - Disable compromised accounts

# 5. Eradicate
# - Remove malware
# - Restore from clean backup
# - Reinstall if necessary

# 6. Recover
# - Verify system integrity
# - Update credentials
# - Implement additional controls

# 7. Lessons learned
# - Document incident
# - Update procedures
# - Improve defenses
```

---

## Quick Reference

### Hardening Checklist

- [ ] Kernel boot parameters hardened
- [ ] Runtime sysctl parameters applied
- [ ] Unused kernel modules blacklisted
- [ ] Filesystem mount options secure
- [ ] Unused services disabled
- [ ] SSH hardened
- [ ] Firewall default-deny policy
- [ ] AppArmor profiles enforced
- [ ] Audit logging configured
- [ ] Secure Boot enabled
- [ ] Package verification enabled
- [ ] Password policy enforced
- [ ] User limits configured
- [ ] Sudo hardened
- [ ] Log monitoring configured
- [ ] Intrusion detection active

### Emergency Commands

```bash
# Lock down system quickly
# 1. Block all network
nft add rule inet filter input drop
nft add rule inet filter output drop

# 2. Kill all user processes except root
pkill -u $(whoami)

# 3. Disable SSH
sv down sshd

# 4. Check for rootkits
rkhunter --check

# 5. Audit
aureport --auth --summary
```

---

## Resources

- [Linux Kernel Hardening](https://kernel.org/doc/html/latest/admin-guide/hardening.html)
- [AppArmor Documentation](https://gitlab.com/apparmor/apparmor/-/wikis/home)
- [Auditd Documentation](https://linux.die.net/man/8/auditd)
- [Nftables Wiki](https://wiki.nftables.org/)
- [Secure Boot](https://wiki.archlinux.org/title/Unified_Extensible_Firmware_Interface/Secure_Boot)
- [RUSTOS System Administration](SYSTEM_ADMINISTRATION.md)

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*