# WireGuard VPN Integration for rustos

Complete WireGuard VPN solution with xbps packages, runit services, and management scripts.

## Components

### Core Packages

| Package | Description | Version |
|---------|-------------|---------|
| `wireguard-tools` | wg, wg-quick, wg-addconf utilities | 1.0.20240617 |
| `wireguard-dkms` | Kernel module via DKMS | 1.0.20240617 |
| `wireguard-go` | Userspace Go implementation | 0.0.20240617 |

### Web UI Packages

| Package | Description | Port |
|---------|-------------|------|
| `wg-dashboard` | Full-featured web dashboard | 10086 |
| `wg-gen-web` | Lightweight web admin | 8080 |
| `wg-easy` | Simple WireGuard management | 51821 |

### Management Scripts

| Script | Description |
|--------|-------------|
| `wg-keygen` | Key generation (genkey, pubkey, genpsk, genall) |
| `wg-peer` | Peer management (add, remove, list, enable, disable) |
| `wg-split-tunnel` | Split tunneling configuration |
| `wg-dns` | DNS integration (systemd-resolved, resolvconf) |
| `wg-firewall` | nftables firewall management |
| `wg-mobile` | Mobile configs & QR codes |
| `wg-keepalive` | Persistent keepalive & auto-reconnect |
| `wg-split-dns` | Per-peer split DNS |

## Installation

### Build Packages

```bash
cd /rustos/scripts/vpn

# Build all packages
for pkg in wireguard-tools wireguard-dkms wireguard-go wg-dashboard wg-gen-web wg-easy; do
  xbps-src pkg srcpkgs/$pkg
done

# Install locally
xi wireguard-tools wireguard-dkms wireguard-go
```

### Enable Services

```bash
# Kernel module (DKMS)
dkms add -m wireguard -v 1.0.20240617
dkms build -m wireguard -v 1.0.20240617
dkms install -m wireguard -v 1.0.20240617
modprobe wireguard

# WireGuard interface (runit)
ln -s /etc/runit/sv/wg-quick@ /etc/runit/runsvdir/default/wg-quick@wg0

# Web UIs (runit)
ln -s /etc/runit/sv/wg-dashboard /etc/runit/runsvdir/default/
ln -s /etc/runit/sv/wg-gen-web /etc/runit/runsvdir/default/
ln -s /etc/runit/sv/wg-easy /etc/runit/runsvdir/default/
```

## Quick Start

### 1. Generate Keys

```bash
# Server keys
wg-keygen genall server

# Client keys
wg-keygen genall client1
```

### 2. Create Server Config

```bash
# Copy example
cp configs/wg0.conf.example /etc/wireguard/wg0.conf

# Edit with your keys
vim /etc/wireguard/wg0.conf
```

### 3. Add Peers

```bash
# Persistent peer (saved in config)
wg-peer add wg0 client1 --allowed-ips 10.0.0.2/32 --persistent

# Dynamic peer (runtime only)
wg-peer add wg0 client2 --allowed-ips 10.0.0.3/32
```

### 4. Start Interface

```bash
# Using runit
sv up wg-quick@wg0

# Or using wg-quick directly
wg-quick up wg0
```

### 5. Generate Mobile Configs

```bash
# Generate .conf + QR code
wg-mobile genconfig wg0 client1 --name "My Phone" --endpoint vpn.example.com:51820
wg-mobile qrcode wg0 client1
```

### 6. Enable Firewall

```bash
wg-firewall enable wg0
wg-firewall nat wg0 eth0  # Replace eth0 with your WAN interface
```

### 7. Configure DNS

```bash
# Server-side DNS for clients
wg-dns push wg0 1.1.1.1,1.0.0.1

# Client-side DNS
wg-dns add wg0 1.1.1.1,1.0.0.1 --search internal.example.com
```

## Configuration Examples

### Server Config (`/etc/wireguard/wg0.conf`)

```ini
[Interface]
PrivateKey = SERVER_PRIVATE_KEY
Address = 10.0.0.1/24, fd00::1/64
ListenPort = 51820
MTU = 1420
DNS = 1.1.1.1, 1.0.0.1
PostUp = sysctl -w net.ipv4.ip_forward=1; iptables -A FORWARD -i %i -j ACCEPT; iptables -t nat -A POSTROUTING -o eth0 -j MASQUERADE
PreDown = iptables -D FORWARD -i %i -j ACCEPT; iptables -t nat -D POSTROUTING -o eth0 -j MASQUERADE

[Peer]
# client1
PublicKey = CLIENT1_PUBLIC_KEY
PresharedKey = PRESHARED_KEY
AllowedIPs = 10.0.0.2/32
PersistentKeepalive = 25
```

### Client Config (`/etc/wireguard/wg0.conf`)

```ini
[Interface]
PrivateKey = CLIENT_PRIVATE_KEY
Address = 10.0.0.2/32
DNS = 1.1.1.1

[Peer]
PublicKey = SERVER_PUBLIC_KEY
PresharedKey = PRESHARED_KEY
AllowedIPs = 0.0.0.0/0, ::/0
Endpoint = vpn.example.com:51820
PersistentKeepalive = 25
```

## Split Tunneling

```bash
# Enable split tunnel (only route specific networks)
wg-split-tunnel enable wg0

# Add networks to route through VPN
wg-split-tunnel add wg0 10.0.0.0/24 192.168.1.0/24

# Or set all at once
wg-split-tunnel set wg0 10.0.0.0/24 192.168.1.0/24

# Disable split tunnel (route all traffic)
wg-split-tunnel disable wg0
```

## Per-Peer Split DNS

```bash
# Add split DNS rule for peer
wg-split-dns add wg0 client1 internal.example.com 10.0.0.1 --search internal.example.com

# Enable for peer (adds to PostUp/PreDown)
wg-split-dns enable wg0 client1

# Push to peer config
wg-split-dns push wg0 client1
```

## Persistent Keepalive & Auto-Reconnect

```bash
# Set keepalive for peer
wg-keepalive set wg0 client1 25

# Enable (default 25s)
wg-keepalive enable wg0 client1

# Monitor connections
wg-keepalive monitor wg0 10

# Run watchdog daemon (auto-reconnect)
wg-keepalive watchdog wg0 --interval 60 --timeout 120 --reconnect
```

## Firewall Management

```bash
# Enable all WireGuard rules
wg-firewall enable wg0

# Allow input on custom port
wg-firewall allow-input wg0 51820

# Enable NAT
wg-firewall nat wg0 eth0

# Check status
wg-firewall status wg0

# List all rules
wg-firewall list
```

## Web UI Access

| UI | URL | Default Credentials |
|----|-----|---------------------|
| WGDashboard | http://server:10086 | admin / admin (change on first login) |
| wg-gen-web | http://server:8080 | admin / admin |
| WG-Easy | http://server:51821 | Set PASSWORD_HASH in /etc/wg-easy/wg-easy.env |

## Mobile Clients

### iOS / Android

1. Install WireGuard app
2. Scan QR code from `wg-mobile qrcode`
3. Or import `.conf` file from `wg-mobile export`

### QR Code Generation

```bash
# Terminal QR code
wg-mobile qrcode wg0 client1

# PNG file
wg-mobile genconfig wg0 client1 --format png

# Batch generate for all peers
wg-mobile batch wg0
```

## Key Management

```bash
# Generate new key pair
wg-keygen genkey
wg-keygen pubkey < private.key

# Generate preshared key
wg-keygen genpsk

# Generate full key set
wg-keygen genall peer_name

# Show existing keys
wg-keygen show peer_name

# Rotate keys (backups old keys)
wg-keygen rotate peer_name
```

## Peer Management

```bash
# List all peers
wg-peer list wg0

# Show peer config
wg-peer show wg0 client1

# Enable/disable peer on running interface
wg-peer enable wg0 client1
wg-peer disable wg0 client1

# Export peer config
wg-peer export wg0 client1 /tmp/client1.conf

# Sync config with running interface
wg-peer sync wg0
```

## Directory Structure

```
/etc/wireguard/           # Main configs
├── wg0.conf              # Interface config
├── keys/                 # Generated keys (private)
│   ├── server.private
│   ├── server.public
│   └── server.psk
├── peers/                # Peer configs
│   └── wg0/
│       ├── client1.conf
│       └── client2.conf
├── split-dns/            # Split DNS rules
│   └── wg0/
│       └── client1/
│           └── internal.example.com.conf
└── clients/              # Mobile client configs (wg-easy)

/etc/runit/sv/            # Runit services
├── wg-quick@/
├── wg-dashboard/
├── wg-gen-web/
└── wg-easy/

/var/lib/
├── wg-dashboard/         # Dashboard database
├── wg-gen-web/           # wg-gen-web database
└── wg-easy/              # WG-Easy database

/opt/
├── wg-dashboard/         # Dashboard application
└── wg-easy/              # WG-Easy application
```

## Troubleshooting

### Interface Won't Start

```bash
# Check kernel module
lsmod | grep wireguard
modprobe wireguard

# Check config syntax
wg-quick strip /etc/wireguard/wg0.conf

# Check logs
journalctl -u wg-quick@wg0
# or for runit
sv status wg-quick@wg0
```

### No Handshake

```bash
# Check endpoint reachability
ping vpn.example.com
nc -uv vpn.example.com 51820

# Check firewall
wg-firewall status wg0
nft list table inet wireguard

# Check keys match
wg show wg0
```

### DNS Not Working

```bash
# Check systemd-resolved
systemd-resolve --status wg0

# Check resolvconf
resolvconf -l

# Manual DNS test
dig @1.1.1.1 example.com
```

### Mobile Can't Connect

```bash
# Verify client config
wg-mobile export wg0 client1

# Check server peer config
wg-peer show wg0 client1

# Verify endpoint
wg show wg0 endpoints
```

## Security Notes

1. **Private Keys**: Stored in `/etc/wireguard/keys/` with 600 permissions
2. **Preshared Keys**: Optional but recommended for post-quantum resistance
3. **Firewall**: Default deny, explicit allow for WireGuard traffic
4. **Web UIs**: Change default passwords, enable TLS in production
5. **Keepalive**: 25s recommended for NAT traversal

## License

GPL-2.0-only (WireGuard tools), MIT (web UIs), GPL-2.0-only (scripts)