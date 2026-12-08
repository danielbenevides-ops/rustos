# Network Configuration

## Overview

This chapter provides comprehensive network configuration for RUSTOS, covering **dhcpcd** (primary network manager), **static networking**, **WiFi**, **VPN**, **firewall** (nftables/iptables), **DNS**, **bonding/teaming**, **VLANs**, and **advanced routing**.

---

## dhcpcd (Primary Network Manager)

### Configuration File: `/etc/dhcpcd.conf`

```conf
# /etc/dhcpcd.conf
# dhcpcd configuration for RUSTOS

# ==================== GLOBAL OPTIONS ====================

# Hostname
hostname rustos
# hostname_short=true

# Disable IPv6 (if not needed)
# noipv6rs
# ipv6only

# ARP validation
# arp 1

# Disable IPv4LL (link-local)
# noipv4ll

# Wait for carrier
waitip 4
# waitip 6

# Persistent interface naming (udev handles this)
# But dhcpcd can also manage:
# interface_order=eth0 wlan0

# ==================== INTERFACE CONFIGURATION ====================

# Wired Ethernet (DHCP)
interface eth0
# Static IP example:
# static ip_address=192.168.1.100/24
# static routers=192.168.1.1
# static domain_name_servers=1.1.1.1 8.8.8.8
# static domain_search=local.example.com

# Wired Ethernet (Static)
# interface eth0
# static ip_address=192.168.1.100/24
# static routers=192.168.1.1
# static domain_name_servers=1.1.1.1 8.8.8.8

# Wireless (handled by wpa_supplicant)
# interface wlan0

# Bridge interface
# interface br0
# static ip_address=192.168.1.10/24
# static routers=192.168.1.1

# VLAN interface
# interface eth0.100
# static ip_address=10.0.100.10/24

# Bond interface
# interface bond0
# static ip_address=192.168.1.10/24

# ==================== ADVANCED OPTIONS ====================

# MTU
# interface eth0
# mtu 9000

# Custom routes
# interface eth0
# static routes=10.0.0.0/8 192.168.1.1

# Classless Static Routes (DHCP option 121)
# option classless_static_routes

# NTP servers via DHCP
# option ntp_servers

# Disable specific DHCP options
# nooption domain_name_servers
# nooption ntp_servers

# Custom script on events
# script /usr/local/bin/dhcpcd-hook.sh

# ==================== EXAMPLE: MULTI-HOMED SERVER ====================

# Primary interface (management)
interface eth0
static ip_address=192.168.1.10/24
static routers=192.168.1.1
static domain_name_servers=1.1.1.1 8.8.8.8
metric 100

# Secondary interface (data)
interface eth1
static ip_address=10.0.1.10/24
# No gateway on secondary
metric 200

# ==================== EXAMPLE: LAPTOP WITH WIRELESS ====================

# Wired (when connected)
interface eth0
static ip_address=192.168.1.50/24
static routers=192.168.1.1
static domain_name_servers=1.1.1.1 8.8.8.8
metric 100

# Wireless (handled by wpa_supplicant)
interface wlan0
metric 200

# ==================== HOOKS ====================

# Hook directory: /usr/lib/dhcpcd/dhcpcd-hooks/
# Custom hooks in: /etc/dhcpcd.enter-hook, /etc/dhcpcd.exit-hook

# Example: Update /etc/hosts with hostname
# /etc/dhcpcd.enter-hook:
# if [ "$reason" = "BOUND" ] || [ "$reason" = "REBOUND" ]; then
#     echo "$new_ip_address $new_host_name" >> /etc/hosts
# fi
```

### dhcpcd Service Management

```bash
# Enable dhcpcd service
sudo ln -s /etc/sv/dhcpcd /etc/runit/runsvdir/default/

# Start/Stop/Restart
sv up dhcpcd
sv down dhcpcd
sv restart dhcpcd

# Status
sv status dhcpcd

# View logs
tail -f /var/log/dhcpcd/current

# Force renewal
dhcpcd -n eth0  # Renew lease
dhcpcd -k eth0  # Release lease
```

### Per-Interface Control

```bash
# Start dhcpcd for specific interface
dhcpcd -B eth0

# Run in foreground for debugging
dhcpcd -d -B eth0

# Stop specific interface
dhcpcd -x eth0

# Show interface status
dhcpcd -U eth0
```

---

## Static Network Configuration (Without dhcpcd)

### Using ip Commands

```bash
# /etc/rc.local or custom runit service

# Bring up interface
ip link set eth0 up

# Add IP address
ip addr add 192.168.1.100/24 dev eth0

# Add default gateway
ip route add default via 192.168.1.1

# Add additional routes
ip route add 10.0.0.0/8 via 192.168.1.1
ip route add 172.16.0.0/12 via 192.168.1.1

# DNS
echo "nameserver 1.1.1.1" > /etc/resolv.conf
echo "nameserver 8.8.8.8" >> /etc/resolv.conf
echo "search local.example.com" >> /etc/resolv.conf
```

### Persistent Static Config (runit service)

```bash
# /etc/sv/static-network/run
#!/bin/sh
exec 2>&1

INTERFACE=eth0
IP=192.168.1.100/24
GATEWAY=192.168.1.1
DNS1=1.1.1.1
DNS2=8.8.8.8

# Wait for interface
while ! ip link show "$INTERFACE" up >/dev/null 2>&1; do
    sleep 1
done

# Configure
ip addr add "$IP" dev "$INTERFACE" 2>/dev/null || true
ip route add default via "$GATEWAY" 2>/dev/null || true

# DNS
cat > /etc/resolv.conf << EOF
nameserver $DNS1
nameserver $DNS2
EOF

# Keep running
exec sleep infinity
```

---

## WiFi Configuration

### wpa_supplicant

```conf
# /etc/wpa_supplicant/wpa_supplicant.conf
ctrl_interface=/run/wpa_supplicant
ctrl_interface_group=wheel
update_config=1
ap_scan=1

# Network 1: Home WiFi
network={
    ssid="MyHomeWiFi"
    psk="supersecretpassword"
    priority=10
    # For hidden SSID:
    # scan_ssid=1
}

# Network 2: Work WiFi (WPA2-Enterprise)
network={
    ssid="CorporateWiFi"
    key_mgmt=WPA-EAP
    eap=PEAP
    identity="username"
    password="password"
    phase2="auth=MSCHAPV2"
    ca_cert="/etc/ssl/certs/ca-certificates.crt"
    priority=5
}

# Network 3: Open WiFi
network={
    ssid="PublicWiFi"
    key_mgmt=NONE
    priority=1
}

# Network 4: WPA3
network={
    ssid="ModernWiFi"
    sae_password="wpa3password"
    key_mgmt=SAE
    priority=15
}
```

### Generate PSK Securely

```bash
# Generate PSK from passphrase (don't store plaintext)
wpa_passphrase "MyHomeWiFi" "supersecretpassword" >> /etc/wpa_supplicant/wpa_supplicant.conf

# Output:
# network={
#     ssid="MyHomeWiFi"
#     #psk="supersecretpassword"
#     psk=abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890
# }
```

### wpa_supplicant Service

```bash
# Enable service
sudo ln -s /etc/sv/wpa_supplicant /etc/runit/runsvdir/default/

# Start with specific interface
# /etc/sv/wpa_supplicant/run:
# #!/bin/sh
# exec 2>&1
# exec wpa_supplicant -B -i wlan0 -c /etc/wpa_supplicant/wpa_supplicant.conf

# Control with wpa_cli
wpa_cli -i wlan0 status
wpa_cli -i wlan0 scan
wpa_cli -i wlan0 scan_results
wpa_cli -i wlan0 list_networks
wpa_cli -i wlan0 select_network 0
wpa_cli -i wlan0 enable_network 0
wpa_cli -i wlan0 disable_network 0
```

### WiFi Tools

```bash
# Scan for networks
iw dev wlan0 scan | grep SSID

# Show link quality
iw dev wlan0 link

# Show wireless info
iw phy

# Configure power management
iw dev wlan0 set power_save off

# Monitor mode
ip link set wlan0 down
iw dev wlan0 set type monitor
ip link set wlan0 up
```

---

## VPN Configuration

### WireGuard

```bash
# Install
xbps-install -S wireguard-tools

# Generate keys
wg genkey | tee privatekey | wg pubkey > publickey

# Server config: /etc/wireguard/wg0.conf
[Interface]
PrivateKey = <server-private-key>
Address = 10.0.0.1/24
ListenPort = 51820
PostUp = iptables -A FORWARD -i wg0 -j ACCEPT; iptables -A FORWARD -o wg0 -j ACCEPT; iptables -t nat -A POSTROUTING -o eth0 -j MASQUERADE
PostDown = iptables -D FORWARD -i wg0 -j ACCEPT; iptables -D FORWARD -o wg0 -j ACCEPT; iptables -t nat -D POSTROUTING -o eth0 -j MASQUERADE

[Peer]
# Client 1
PublicKey = <client1-public-key>
AllowedIPs = 10.0.0.2/32

[Peer]
# Client 2
PublicKey = <client2-public-key>
AllowedIPs = 10.0.0.3/32
```

```bash
# Client config: /etc/wireguard/wg0.conf
[Interface]
PrivateKey = <client-private-key>
Address = 10.0.0.2/24
DNS = 1.1.1.1

[Peer]
PublicKey = <server-public-key>
Endpoint = vpn.example.com:51820
AllowedIPs = 0.0.0.0/0, ::/0
PersistentKeepalive = 25
```

```bash
# WireGuard service
# /etc/sv/wireguard/run
#!/bin/sh
exec 2>&1
exec wg-quick up wg0

# /etc/sv/wireguard/finish
#!/bin/sh
exec wg-quick down wg0

# Enable
sudo ln -s /etc/sv/wireguard /etc/runit/runsvdir/default/
```

### OpenVPN

```bash
# Install
xbps-install -S openvpn

# Client config: /etc/openvpn/client.conf
client
dev tun
proto udp
remote vpn.example.com 1194
resolv-retry infinite
nobind
persist-key
persist-tun
remote-cert-tls server
cipher AES-256-GCM
auth SHA256
verb 3

# Certificates
ca /etc/openvpn/ca.crt
cert /etc/openvpn/client.crt
key /etc/openvpn/client.key
tls-auth /etc/openvpn/ta.key 1
```

---

## Firewall (nftables)

### Basic Configuration

```nft
# /etc/nftables.conf
#!/usr/sbin/nft -f

flush ruleset

# ==================== TABLES ====================

table inet filter {
    # Input chain
    chain input {
        type filter hook input priority filter; policy drop;
        
        # Allow loopback
        iifname "lo" accept
        
        # Allow established/related
        ct state established,related accept
        
        # ICMP (ping)
        ip protocol icmp accept
        ip6 nexthdr icmpv6 accept
        
        # SSH
        tcp dport 22 accept
        
        # HTTP/HTTPS
        tcp dport { 80, 443 } accept
        
        # Custom services
        # tcp dport 8080 accept
        
        # Local network
        ip saddr 192.168.1.0/24 accept
        ip saddr 10.0.0.0/8 accept
        
        # Log dropped packets
        # log prefix "nft-drop: " level info
    }
    
    # Forward chain
    chain forward {
        type filter hook forward priority filter; policy drop;
        
        # Allow forwarding for VPN
        iifname "wg0" oifname "eth0" accept
        iifname "eth0" oifname "wg0" ct state established,related accept
    }
    
    # Output chain
    chain output {
        type filter hook output priority filter; policy accept;
    }
}

# ==================== NAT ====================

table ip nat {
    chain prerouting {
        type nat hook prerouting priority dstnat; policy accept;
        # Port forwarding example
        # tcp dport 8080 dnat to 192.168.1.100:80
    }
    
    chain postrouting {
        type nat hook postrouting priority srcnat; policy accept;
        
        # Masquerade VPN traffic
        oifname "eth0" ip saddr 10.0.0.0/24 masquerade
        
        # Masquerade all (if needed)
        # oifname "eth0" masquerade
    }
}

# ==================== IPv6 ====================

table ip6 nat {
    chain postrouting {
        type nat hook postrouting priority srcnat; policy accept;
        oifname "eth0" masquerade
    }
}
```

### nftables Service

```bash
# Enable nftables service
sudo ln -s /etc/sv/nftables /etc/runit/runsvdir/default/

# Or for iptables compatibility
sudo ln -s /etc/sv/iptables /etc/runit/runsvdir/default/
sudo ln -s /etc/sv/ip6tables /etc/runit/runsvdir/default/
```

### Management Commands

```bash
# List rules
nft list ruleset
nft list table inet filter

# Add rule dynamically
nft add rule inet filter input tcp dport 8080 accept

# Delete rule
nft delete rule inet filter input handle 5

# Flush table
nft flush table inet filter

# Save current rules
nft list ruleset > /etc/nftables.conf

# Test syntax
nft -c /etc/nftables.conf
```

### Common Rules

```bash
# Allow port range
nft add rule inet filter input tcp dport 3000-3100 accept

# Allow specific IP
nft add rule inet filter input ip saddr 192.168.1.50 accept

# Block IP
nft add rule inet filter input ip saddr 192.168.1.100 drop

# Rate limit SSH
nft add rule inet filter input tcp dport 22 limit rate 5/minute accept

# Block country (using ipset)
nft add rule inet filter input ip saddr @blocked_countries drop

# Port knocking
nft add rule inet filter input tcp dport 1234 add @knockers { ip saddr }
nft add rule inet filter input tcp dport 22 ip saddr @knockers accept
```

---

## DNS Configuration

### resolv.conf

```conf
# /etc/resolv.conf
# Generated by dhcpcd or manually

nameserver 1.1.1.1
nameserver 8.8.8.8
nameserver 9.9.9.9

search local.example.com example.com

options timeout:2 attempts:3 rotate single-request-reopen
options edns0 trust-ad
```

### systemd-resolved (Alternative)

```bash
# Install
xbps-install -S systemd-resolved

# Enable service
sudo ln -s /etc/sv/systemd-resolved /etc/runit/runsvdir/default/

# Configure
# /etc/systemd/resolved.conf
[Resolve]
DNS=1.1.1.1 8.8.8.8 9.9.9.9
DNSOverTLS=yes
DNSSEC=yes
Cache=yes
LLMNR=no
MulticastDNS=no
```

### Local DNS with dnsmasq

```bash
# Install
xbps-install -S dnsmasq

# Configure: /etc/dnsmasq.conf
domain-needed
bogus-priv
no-resolv
server=1.1.1.1
server=8.8.8.8
cache-size=1000
listen-address=127.0.0.1
listen-address=192.168.1.1
bind-interfaces
expand-hosts
domain=local
local=/local/

# Custom hosts
addn-hosts=/etc/dnsmasq.hosts

# DHCP (if needed)
# dhcp-range=192.168.1.100,192.168.1.200,12h
```

---

## Advanced Networking

### Bonding (Link Aggregation)

```bash
# Install
xbps-install -S ifenslave

# Kernel module
echo "bonding" | sudo tee /etc/modules-load.d/bonding.conf

# Configuration via ip
ip link add name bond0 type bond mode 802.3ad miimon 100
ip link set eth0 master bond0
ip link set eth1 master bond0
ip link set bond0 up

# Or via dhcpcd (in dhcpcd.conf)
# interface bond0
# static ip_address=192.168.1.10/24
# master eth0 eth1
```

### VLANs

```bash
# Create VLAN interface
ip link add link eth0 name eth0.100 type vlan id 100
ip link set eth0.100 up
ip addr add 10.0.100.10/24 dev eth0.100

# Multiple VLANs
for vlan in 10 20 30; do
    ip link add link eth0 name eth0.$vlan type vlan id $vlan
    ip link set eth0.$vlan up
done
```

### Bridge (for VMs/Containers)

```bash
# Install
xbps-install -S bridge-utils

# Create bridge
ip link add name br0 type bridge
ip link set br0 up

# Add interfaces
ip link set eth0 master br0
ip link set eth1 master br0

# Configure bridge IP
ip addr add 192.168.1.10/24 dev br0
```

### Traffic Control (QoS)

```bash
# Install
xbps-install -S iproute2

# Basic QoS: prioritize SSH
tc qdisc add dev eth0 root handle 1: htb default 12
tc class add dev eth0 parent 1: classid 1:1 htb rate 1000mbit
tc class add dev eth0 parent 1:1 classid 1:10 htb rate 100mbit ceil 1000mbit prio 1
tc class add dev eth0 parent 1:1 classid 1:12 htb rate 900mbit ceil 1000mbit prio 2

# SSH filter
tc filter add dev eth0 protocol ip parent 1:0 prio 1 u32 match ip dport 22 0xffff flowid 1:10

# Show
tc qdisc show dev eth0
tc class show dev eth0
tc filter show dev eth0
```

---

## Network Monitoring

### Tools

```bash
# Interface statistics
ip -s link show
ip -s addr show

# Connection tracking
ss -tuln          # Listening ports
ss -tuap          # All connections with PIDs
ss -s             # Summary

# Bandwidth
iftop -i eth0
nethogs eth0
bmon

# Packet capture
tcpdump -i eth0 -n
tcpdump -i eth0 -n port 80
tcpdump -i eth0 -w capture.pcap

# Network topology
arp -n
ip neigh show

# Routing
ip route show
ip route get 8.8.8.8
```

### Continuous Monitoring

```bash
# Bandwidth monitoring
vnstat -i eth0

# Or use iftop/nload
nload eth0

# Connection monitoring
watch -n 1 'ss -tuln'

# Log network changes
# /etc/dhcpcd.enter-hook:
# logger -t network "Interface $interface: $reason $new_ip_address"
```

---

## Troubleshooting

| Issue | Diagnosis | Solution |
|-------|-----------|----------|
| No IP address | `ip addr show`, `dhcpcd -d eth0` | Check cable, restart dhcpcd |
| No internet | `ping 8.8.8.8`, `ping google.com` | Check gateway, DNS, firewall |
| Slow DNS | `dig @1.1.1.1 google.com` | Change DNS servers |
| WiFi not connecting | `wpa_cli status`, `dmesg | grep wlan` | Check wpa_supplicant, firmware |
| VPN not routing | `ip route show`, `traceroute` | Check AllowedIPs, firewall |
| Port not accessible | `ss -tuln`, `nft list ruleset` | Check firewall, service binding |
| MTU issues | `ping -s 1472 -M do 8.8.8.8` | Reduce MTU: `ip link set eth0 mtu 1400` |

---

## Quick Reference

### Common Commands

```bash
# Interface management
ip link set eth0 up/down
ip addr add 192.168.1.100/24 dev eth0
ip addr del 192.168.1.100/24 dev eth0

# Routing
ip route add default via 192.168.1.1
ip route add 10.0.0.0/8 via 192.168.1.1
ip route del default

# DNS
cat /etc/resolv.conf
echo "nameserver 1.1.1.1" > /etc/resolv.conf

# Firewall
nft list ruleset
nft add rule inet filter input tcp dport 80 accept

# WiFi
wpa_cli -i wlan0 scan
wpa_cli -i wlan0 scan_results
wpa_cli -i wlan0 status

# VPN
wg show
wg-quick up/down wg0

# Monitoring
ss -tuln
ip -s link
tcpdump -i eth0
```

---

## Resources

- [dhcpcd Manual](https://roy.marples.name/projects/dhcpcd/)
- [wpa_supplicant Documentation](https://w1.fi/wpa_supplicant/)
- [WireGuard Documentation](https://www.wireguard.com/)
- [nftables Wiki](https://wiki.nftables.org/)
- [iproute2 Documentation](https://man7.org/linux/man-pages/man8/ip.8.html)
- [RUSTOS System Administration](SYSTEM_ADMINISTRATION.md)

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*