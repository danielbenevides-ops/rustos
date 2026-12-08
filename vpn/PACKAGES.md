# WireGuard VPN Packages Created

## xbps Packages (in `void-packages/srcpkgs/`)

### 1. wireguard-tools
- **Location**: `void-packages/srcpkgs/wireguard-tools/`
- **Files**: template, update, files/wireguard/{run,finish}
- **Provides**: wg, wg-quick, bash completion
- **Dependencies**: openresolv

### 2. wireguard-dkms
- **Location**: `void-packages/srcpkgs/wireguard-dkms/`
- **Files**: template, update
- **Provides**: Kernel module via DKMS
- **Dependencies**: dkms, wireguard-tools, perl

### 3. wireguard-go
- **Location**: `void-packages/srcpkgs/wireguard-go/`
- **Files**: template, update
- **Provides**: Userspace WireGuard implementation in Go
- **Dependencies**: wireguard-tools

### 4. wireguard-management
- **Location**: `void-packages/srcpkgs/wireguard-management/`
- **Files**: template, files/ (20 scripts + 3 examples)
- **Provides**: Complete management CLI
- **Dependencies**: wireguard-tools, wireguard-go, qrencode, nftables, openresolv, iproute2

#### Management Scripts (in `/usr/bin/`):
- `wg-keygen` - Generate key pairs
- `wg-keyrotate` - Rotate keys
- `wg-keyrevoke` - Revoke peer access
- `wg-keyexport` - Export client config (with QR)
- `wg-peer-add` - Add peer
- `wg-peer-remove` - Remove peer
- `wg-peer-list` - List peers
- `wg-peer-show` - Show peer details
- `wg-peer-qr` - Show QR code
- `wg-split-tunnel` - Configure split tunneling
- `wg-route-add` - Add static route
- `wg-route-remove` - Remove static route
- `wg-route-list` - List routes

#### Helper Scripts (in `/usr/libexec/wireguard/`):
- `wg-dns-up` / `wg-dns-down` - DNS integration
- `wg-firewall-up` / `wg-firewall-down` - nftables firewall
- `wg-interface-up` / `wg-interface-down` - Full interface management

#### Config Templates (in `/usr/share/wireguard/examples/`):
- `server.conf` - Server config
- `client.conf` - Client config
- `split-tunnel.conf` - Split tunnel example

#### Firewall Config:
- `/etc/wireguard/wg-nftables.conf` - nftables rules

### 5. wireguard-meta
- **Location**: `void-packages/srcpkgs/wireguard-meta/`
- **Files**: template, update
- **Provides**: Meta-package for complete suite
- **Dependencies**: All above + wg-dashboard + wg-gen-web + qrencode

### 6. wg-dashboard
- **Location**: `void-packages/srcpkgs/wg-dashboard/`
- **Files**: template, update, files/{wgdashboard.ini.example, wg-dashboard.py}
- **Provides**: Web-based dashboard (WGDashboard)
- **Dependencies**: python3, flask, paramiko, qrcode, wireguard-tools
- **Config**: `/etc/wg-dashboard/wgdashboard.ini`
- **Service**: runit service at `runit/services/wg-dashboard/`

### 7. wg-gen-web
- **Location**: `void-packages/srcpkgs/wg-gen-web/`
- **Files**: template, update, files/{wg-gen-web.example.conf, wg-gen-web}
- **Provides**: Config generator with web UI
- **Dependencies**: wireguard-tools
- **Config**: `/etc/wg-gen-web/wg-gen-web.conf`
- **Service**: runit service at `runit/services/wg-gen-web/`

## runit Services (in `runit/services/`)

### wireguard
- `run` - Starts all configured interfaces, monitors them
- `finish` - Cleanly stops all interfaces
- **Config**: `WIREGUARD_INTERFACES` env var (default: wg0)

### wg-dashboard
- `run` - Starts WGDashboard on port 10086

### wg-gen-web
- `run` - Starts wg-gen-web on port 8080

## Installation Commands

```sh
# Build all packages
cd void-packages
./xbps-src pkg wireguard-tools wireguard-dkms wireguard-go wireguard-management wireguard-meta wg-dashboard wg-gen-web

# Install from local repo
xbps-install -S --repository=/path/to/repo wireguard-meta

# Enable services
ln -s /etc/runit/services/wireguard /var/service/
ln -s /etc/runit/services/wg-dashboard /var/service/
ln -s /etc/runit/services/wg-gen-web /var/service/
```

## Features Covered

✅ 1. wireguard-tools (wg, wg-quick)
✅ 2. wireguard-kernel module (dkms)
✅ 3. wireguard-go userspace implementation
✅ 4. systemd/runit service templates
✅ 5. Key management (generate, rotate, revoke)
✅ 6. Peer management (add, remove, list)
✅ 7. Split tunneling (AllowedIPs, routes)
✅ 8. DNS integration (systemd-resolved, resolvconf)
✅ 9. Firewall integration (nftables rules)
✅ 10. GUI/TUI manager (wg-dashboard, wg-gen-web)
✅ 11. Mobile config export (QR codes)

All as xbps packages with runit services.