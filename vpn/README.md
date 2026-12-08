# RUSTOS WireGuard VPN Integration

Complete WireGuard VPN solution for RUSTOS, packaged as xbps packages with runit services.

## Packages

### Core Packages
| Package | Description |
|---------|-------------|
| `wireguard-tools` | Userland tools (wg, wg-quick) |
| `wireguard-dkms` | Kernel module (DKMS) for Linux ≤ 5.5 |
| `wireguard-go` | Userspace Go implementation |
| `wireguard-management` | Management scripts (keys, peers, routes, DNS, firewall) |
| `wireguard-meta` | Meta-package pulling all components |

### Web UI Packages
| Package | Description |
|---------|-------------|
| `wg-dashboard` | Web-based dashboard (WGDashboard) |
| `wg-gen-web` | Configuration generator with web UI |

## Installation

```sh
# Install complete suite
xbps-install -S wireguard-meta

# Or install individual components
xbps-install -S wireguard-tools wireguard-dkms wireguard-go wireguard-management
xbps-install -S wg-dashboard wg-gen-web
```

## Quick Start

### 1. Generate Server Keys
```sh
wg-keygen wg0
```

### 2. Create Server Configuration
```sh
cp /usr/share/wireguard/examples/server.conf /etc/wireguard/wg0.conf
# Edit /etc/wireguard/wg0.conf with your PrivateKey
```

### 3. Add Peers
```sh
# Generate client keys
wg-keygen phone

# Add peer to server
wg-peer-add wg0 phone <CLIENT_PUBLIC_KEY> 10.0.0.2/32

# Export client config with QR code
wg-keyexport wg0 phone --qr
```

### 4. Start Services
```sh
# Enable and start WireGuard (runit)
ln -s /etc/runit/services/wireguard /var/service/

# Enable web UIs (optional)
ln -s /etc/runit/services/wg-dashboard /var/service/
ln -s /etc/runit/services/wg-gen-web /var/service/
```

## Management Commands

### Key Management
| Command | Description |
|---------|-------------|
| `wg-keygen <interface>` | Generate new key pair |
| `wg-keyrotate <interface> [--apply]` | Rotate keys |
| `wg-keyrevoke <interface> <pubkey>` | Revoke peer access |
| `wg-keyexport <interface> <peer> [--qr]` | Export client config |

### Peer Management
| Command | Description |
|---------|-------------|
| `wg-peer-add <iface> <name> <pubkey> <allowed_ips> [endpoint] [psk]` | Add peer |
| `wg-peer-remove <iface> <pubkey\|name>` | Remove peer |
| `wg-peer-list <iface>` | List all peers |
| `wg-peer-show <iface> <pubkey\|name>` | Show peer details |
| `wg-peer-qr <iface> <peer>` | Show QR code for peer |

### Split Tunneling
| Command | Description |
|---------|-------------|
| `wg-split-tunnel <iface> add <networks...>` | Add networks to AllowedIPs |
| `wg-split-tunnel <iface> remove <networks...>` | Remove networks |
| `wg-split-tunnel <iface> list` | Show current AllowedIPs |
| `wg-split-tunnel <iface> enable` | Enable split tunnel |
| `wg-split-tunnel <iface> disable` | Disable split tunnel (full tunnel) |

### Routing
| Command | Description |
|---------|-------------|
| `wg-route-add <iface> <network> [gateway]` | Add static route |
| `wg-route-remove <iface> <network> [gateway]` | Remove static route |
| `wg-route-list <iface>` | List all routes |

## DNS Integration

Automatic DNS configuration via:
- **systemd-resolved** (preferred) - per-interface DNS
- **resolvconf** - Debian/Ubuntu style
- **Direct /etc/resolv.conf** - fallback

Configure in `/etc/wireguard/wg0.conf`:
```ini
[Interface]
DNS = 1.1.1.1, 8.8.8.8
```

## Firewall Integration (nftables)

Automatic firewall rules via `wg-firewall-up`/`wg-firewall-down`:
- Allows WireGuard UDP port
- Allows traffic from WireGuard interfaces
- Configures masquerading for gateway mode
- Per-interface rules in `inet wireguard` table

Custom rules in `/etc/wireguard/wg-nftables.conf`

## Web UIs

### WGDashboard (wg-dashboard)
- Port: 10086 (configurable)
- Config: `/etc/wg-dashboard/wgdashboard.ini`
- Features: Peer management, QR codes, config export

### wg-gen-web
- Port: 8080 (configurable)
- Config: `/etc/wg-gen-web/wg-gen-web.conf`
- Features: Config generation, REST API, multi-user

## Configuration Examples

See `/usr/share/wireguard/examples/`:
- `server.conf` - Server configuration
- `client.conf` - Client configuration
- `split-tunnel.conf` - Split tunnel example

## File Locations

| Path | Description |
|------|-------------|
| `/etc/wireguard/` | Main config directory |
| `/etc/wireguard/keys/` | Private keys (mode 700) |
| `/etc/wireguard/peers/` | Peer configurations |
| `/usr/share/wireguard/examples/` | Example configs |
| `/usr/libexec/wireguard/` | Helper scripts |
| `/var/lib/wg-dashboard/` | Dashboard database |
| `/var/lib/wg-gen-web/` | wg-gen-web database |
| `/var/log/wg-dashboard/` | Dashboard logs |
| `/var/log/wg-gen-web/` | wg-gen-web logs |

## Service Management (runit)

```sh
# Start/stop/restart
sv start wireguard
sv stop wireguard
sv restart wireguard

# Check status
sv status wireguard

# View logs
sv log wireguard
```

## Mobile Client Setup

1. Install WireGuard app (iOS/Android)
2. Run `wg-keyexport wg0 myphone --qr`
3. Scan QR code in WireGuard app
4. Activate tunnel

## Security Notes

- Private keys stored in `/etc/wireguard/keys/` with mode 600
- Pre-shared keys for additional security (optional)
- Firewall rules restrict access to WireGuard port only
- PersistentKeepalive for NAT traversal
- Regular key rotation recommended (`wg-keyrotate`)

## Troubleshooting

```sh
# Check interface status
wg show wg0

# Check routes
wg-route-list wg0

# Check DNS
resolvectl status wg0

# Check firewall
nft list table inet wireguard

# Debug connection
wg-quick down wg0 && wg-quick up wg0
```