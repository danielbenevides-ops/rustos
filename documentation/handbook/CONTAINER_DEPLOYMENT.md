# Container Deployment

## Overview

This chapter covers container deployment on RUSTOS using **Podman** (daemonless, rootless containers), **Docker** (compatibility), **systemd-nspawn** (system containers), and **Distrobox** (development environments). RUSTOS provides first-class support for OCI containers with runit service integration.

### Container Runtime Comparison

| Runtime | Daemon | Rootless | Pod Support | systemd Integration | Use Case |
|---------|--------|----------|-------------|---------------------|----------|
| **Podman** | No | Yes | Yes | systemd units | Production, rootless |
| **Docker** | Yes | Limited | Yes | systemd units | Compatibility |
| **systemd-nspawn** | No (systemd) | No | No | Native | System containers |
| **Distrobox** | Uses Podman | Yes | No | User session | Development |
| **toolbx** | Uses Podman | Yes | No | User session | Development |

---

## Podman (Recommended)

### Installation

```bash
# Install Podman and tools
xbps-install -S podman podman-compose buildah skopeo crun

# Optional: Docker compatibility
xbps-install -S docker-cli docker-compose

# Verify installation
podman info
podman --version
```

### Rootless Configuration

```bash
# Enable user namespaces (required for rootless)
echo "user.max_user_namespaces=28633" | sudo tee /etc/sysctl.d/99-userns.conf
sudo sysctl -p /etc/sysctl.d/99-userns.conf

# Configure subuid/subgid (usually done by package)
# /etc/subuid: user:100000:65536
# /etc/subgid: user:100000:65536

# Verify
podman info --format '{{.Host.Security.Rootless}}'
```

### Basic Usage

```bash
# Pull image
podman pull docker.io/library/alpine:latest
podman pull docker.io/library/ubuntu:24.04

# Run container
podman run -it --rm alpine:latest sh
podman run -d --name web -p 8080:80 docker.io/library/nginx:alpine

# List containers
podman ps -a

# Inspect
podman inspect web

# Logs
podman logs -f web

# Execute in running container
podman exec -it web sh

# Stop/Remove
podman stop web
podman rm web
```

### Podman with runit Service

```bash
# Create service directory
sudo mkdir -p /etc/sv/myapp

# Run script
sudo cat > /etc/sv/myapp/run << 'EOF'
#!/bin/sh
exec 2>&1
# Run as specific user
exec chpst -u appuser:appuser \
    podman run --rm \
    --name myapp \
    -p 8080:8080 \
    -v /var/lib/myapp:/data \
    docker.io/myorg/myapp:latest
EOF
sudo chmod +x /etc/sv/myapp/run

# Log service
sudo mkdir -p /etc/sv/myapp/log
sudo cat > /etc/sv/myapp/log/run << 'EOF'
#!/bin/sh
exec svlogd -tt /var/log/myapp
EOF
sudo chmod +x /etc/sv/myapp/log/run
sudo mkdir -p /var/log/myapp
sudo chown appuser:appuser /var/log/myapp

# Enable service
sudo ln -s /etc/sv/myapp /etc/runit/runsvdir/default/
```

### Quadlet (systemd-style units for Podman)

```ini
# /etc/containers/systemd/myapp.container
# Podman Quadlet - managed by systemd (or runit via podman-systemd)

[Unit]
Description=My Application Container
After=network-online.target
Wants=network-online.target

[Container]
Image=docker.io/myorg/myapp:latest
PublishPort=8080:8080
Volume=/var/lib/myapp:/data:Z
Environment=APP_ENV=production
EnvironmentFile=/etc/myapp.env
Exec=/usr/bin/myapp --config /data/config.yaml
HealthCmd=/usr/bin/healthcheck
HealthInterval=30s
HealthTimeout=10s
HealthRetries=3

[Install]
WantedBy=default.target
```

```bash
# Generate systemd unit from quadlet
podman quadlet create /etc/containers/systemd/myapp.container

# Or use with runit (podman run --systemd=always)
# In run script:
# exec podman run --systemd=always --name myapp ...
```

### Rootless Podman with runit

```bash
# User service (runs as user, not root)
mkdir -p ~/.config/containers/systemd
cat > ~/.config/containers/systemd/myapp.container << 'EOF'
[Unit]
Description=My User Container

[Container]
Image=docker.io/myorg/myapp:latest
PublishPort=8080:8080
Volume=%h/myapp-data:/data:Z
Environment=APP_ENV=production

[Install]
WantedBy=default.target
EOF

# Enable user lingering for auto-start
loginctl enable-linger $USER

# Start via systemd user (if using systemd user services)
# systemctl --user enable --now myapp
```

---

## Building Images

### Containerfile (Dockerfile compatible)

```dockerfile
# Containerfile
# Multi-stage build for minimal image

# Build stage
FROM docker.io/library/rust:1.80 AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

# Runtime stage
FROM docker.io/library/debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates libssl3 && \
    rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/myapp /usr/local/bin/myapp

# Non-root user
RUN useradd -r -s /bin/false -u 1000 appuser
USER appuser

EXPOSE 8080
ENTRYPOINT ["myapp"]
```

```bash
# Build with Podman
podman build -t myapp:latest -f Containerfile .

# Build with Buildah (more control)
buildah bud -t myapp:latest -f Containerfile .

# Tag for registry
podman tag myapp:latest registry.example.com/myorg/myapp:v1.0.0

# Push to registry
podman login registry.example.com
podman push registry.example.com/myorg/myapp:v1.0.0
```

### Multi-Arch Builds

```bash
# Create manifest for multiple architectures
podman manifest create myapp:latest

# Build for each arch
podman build --arch=amd64 -t myapp:amd64 .
podman build --arch=arm64 -t myapp:arm64 .

# Add to manifest
podman manifest add myapp:latest myapp:amd64
podman manifest add myapp:latest myapp:arm64

# Push manifest
podman manifest push myapp:latest docker://registry.example.com/myorg/myapp:latest
```

---

## Podman Compose

### Compose File

```yaml
# compose.yaml
version: '3.8'

services:
  app:
    build: .
    image: myorg/myapp:latest
    container_name: myapp
    ports:
      - "8080:8080"
    environment:
      - APP_ENV=production
      - DATABASE_URL=postgresql://postgres:password@db:5432/myapp
      - REDIS_URL=redis://redis:6379
    volumes:
      - ./data:/data:Z
      - ./config:/config:Z
    depends_on:
      db:
        condition: service_healthy
      redis:
        condition: service_started
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost:8080/health"]
      interval: 30s
      timeout: 10s
      retries: 3
      start_period: 10s
    restart: unless-stopped
    networks:
      - app-network

  db:
    image: docker.io/library/postgres:16-alpine
    container_name: myapp-db
    environment:
      - POSTGRES_DB=myapp
      - POSTGRES_USER=postgres
      - POSTGRES_PASSWORD=password
    volumes:
      - postgres-data:/var/lib/postgresql/data:Z
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U postgres"]
      interval: 10s
      timeout: 5s
      retries: 5
    networks:
      - app-network

  redis:
    image: docker.io/library/redis:7-alpine
    container_name: myapp-redis
    volumes:
      - redis-data:/data:Z
    healthcheck:
      test: ["CMD", "redis-cli", "ping"]
      interval: 10s
      timeout: 5s
      retries: 5
    networks:
      - app-network

  nginx:
    image: docker.io/library/nginx:alpine
    container_name: myapp-nginx
    ports:
      - "80:80"
      - "443:443"
    volumes:
      - ./nginx.conf:/etc/nginx/nginx.conf:ro
      - ./certs:/etc/nginx/certs:ro
    depends_on:
      - app
    networks:
      - app-network

volumes:
  postgres-data:
  redis-data:

networks:
  app-network:
    driver: bridge
```

```bash
# Deploy with podman-compose
podman-compose -f compose.yaml up -d

# View logs
podman-compose -f compose.yaml logs -f

# Scale
podman-compose -f compose.yaml up -d --scale app=3

# Stop
podman-compose -f compose.yaml down

# Remove volumes
podman-compose -f compose.yaml down -v
```

---

## Distrobox (Development Environments)

### Installation

```bash
# Install Distrobox
xbps-install -S distrobox

# Or install from source
cargo install --git https://github.com/89luca89/distrobox
```

### Usage

```bash
# Create development environment
distrobox create --name dev-arch --image docker.io/archlinux:latest
distrobox create --name dev-ubuntu --image docker.io/ubuntu:24.04
distrobox create --name dev-fedora --image docker.io/fedora:40
distrobox create --name dev-debian --image docker.io/debian:bookworm

# List environments
distrobox list

# Enter environment
distrobox enter dev-arch

# Run command in environment
distrobox enter dev-arch -- cargo build --release

# Export applications to host
distrobox export --app code dev-arch
distrobox export --app cargo dev-arch
distrobox export --bin rustup dev-arch

# Remove environment
distrobox rm dev-arch
```

### Distrobox Configuration

```ini
# ~/.config/distrobox/distrobox.ini
[dev-rustos]
image = docker.io/rustos/dev:latest
home = /home/user
additional_packages = "git vim neovim cargo rustup"
nvidia = false
root = false
volumes = "/var/run/docker.sock:/var/run/docker.sock"
environment = "TERM=xterm-256color"
```

---

## systemd-nspawn (System Containers)

### Installation

```bash
# systemd-nspawn is part of systemd, but RUSTOS uses runit
# Install machinectl tools
xbps-install -S systemd
```

### Usage

```bash
# Create container from tarball
mkdir -p /var/lib/machines/mycontainer
tar -xzf rootfs.tar.gz -C /var/lib/machines/mycontainer

# Or install from package manager
xchroot /var/lib/machines/mycontainer xbps-install -S base-system

# Configure container
cat > /var/lib/machines/mycontainer/etc/hostname << 'EOF'
mycontainer
EOF

# Network configuration
cat > /var/lib/machines/mycontainer/etc/dhcpcd.conf << 'EOF'
interface host0
static ip_address=192.168.100.10/24
static routers=192.168.100.1
EOF

# Run container
systemd-nspawn -D /var/lib/machines/mycontainer -b

# Run ephemeral container
systemd-nspawn -D /var/lib/machines/mycontainer --ephemeral

# Run with specific options
systemd-nspawn -D /var/lib/machines/mycontainer \
    --bind=/home/user:/home/user \
    --bind-ro=/etc/resolv.conf:/etc/resolv.conf \
    --network-veth \
    --capability=CAP_NET_ADMIN \
    /bin/bash
```

### runit Service for nspawn

```bash
# /etc/sv/nspawn-mycontainer/run
#!/bin/sh
exec 2>&1
exec systemd-nspawn -D /var/lib/machines/mycontainer \
    --boot \
    --network-veth \
    --bind=/home/user:/home/user \
    --bind-ro=/etc/resolv.conf:/etc/resolv.conf \
    --capability=CAP_NET_ADMIN \
    --capability=CAP_SYS_ADMIN
```

---

## Container Storage

### Storage Drivers

```bash
# Check storage driver
podman info --format '{{.Store.GraphDriverName}}'

# Configure storage (usually overlay)
cat > /etc/containers/storage.conf << 'EOF'
[storage]
driver = "overlay"
runroot = "/run/containers/storage"
graphroot = "/var/lib/containers/storage"

[storage.options]
overlay.mountopt = "nodev,metacopy=on"
EOF
```

### Volume Management

```bash
# Create named volume
podman volume create myapp-data

# List volumes
podman volume ls

# Inspect volume
podman volume inspect myapp-data

# Mount volume in container
podman run -v myapp-data:/data myapp

# Backup volume
podman run --rm -v myapp-data:/data -v $(pwd):/backup alpine \
    tar czf /backup/myapp-data-$(date +%F).tar.gz -C /data .

# Restore volume
podman run --rm -v myapp-data:/data -v $(pwd):/backup alpine \
    tar xzf /backup/myapp-data-2026-12-07.tar.gz -C /data
```

---

## Networking

### CNI Networks

```bash
# List networks
podman network ls

# Create custom network
podman network create --driver bridge --subnet 10.88.0.0/16 mynet

# Inspect network
podman network inspect mynet

# Connect container to network
podman network connect mynet mycontainer

# Disconnect
podman network disconnect mynet mycontainer
```

### Port Forwarding

```bash
# Publish ports
podman run -p 8080:80 -p 8443:443 myapp

# Publish to specific interface
podman run -p 127.0.0.1:8080:80 myapp

# Publish UDP
podman run -p 53:53/udp myapp

# Random host port
podman run -p 8080 myapp  # Maps to random host port
```

### Rootless Port Limitations

```bash
# Rootless containers cannot bind to ports < 1024
# Workaround: use port forwarding or authbind

# Option 1: Use high ports
podman run -p 8080:80 myapp

# Option 2: Configure sysctl for unprivileged port binding
echo "net.ipv4.ip_unprivileged_port_start=80" | sudo tee /etc/sysctl.d/99-unprivileged-ports.conf
sudo sysctl -p /etc/sysctl.d/99-unprivileged-ports.conf

# Option 3: Use setcap on binary (not recommended)
sudo setcap 'cap_net_bind_service=+ep' /usr/bin/podman
```

---

## Security

### Rootless Security

```bash
# Run as non-root (default in rootless)
podman run --user 1000:1000 myapp

# Read-only root filesystem
podman run --read-only --tmpfs /run --tmpfs /tmp myapp

# Drop capabilities
podman run --cap-drop=ALL --cap-add=CAP_NET_BIND_SERVICE myapp

# No new privileges
podman run --security-opt no-new-privileges myapp

# Seccomp profile
podman run --security-opt seccomp=/path/to/profile.json myapp

# AppArmor profile
podman run --security-opt apparmor=myprofile myapp
```

### Image Signing and Verification

```bash
# Generate signing keys
podman image trust --type=gpg --key=key-id

# Sign image
cosign sign --key cosign.key registry.example.com/myapp:latest

# Verify signature
cosign verify --key cosign.pub registry.example.com/myapp:latest

# Configure policy
cat > /etc/containers/policy.json << 'EOF'
{
    "default": [
        {
            "type": "reject"
        }
    ],
    "transports": {
        "docker": {
            "registry.example.com": [
                {
                    "type": "signedBy",
                    "keyType": "GPGKeys",
                    "keyPath": "/etc/containers/keys/registry.gpg"
                }
            ]
        }
    }
}
EOF
```

### SELinux/AppArmor

```bash
# Check if AppArmor is enabled
cat /sys/module/apparmor/parameters/enabled

# Run with AppArmor profile
podman run --security-opt apparmor=docker-default myapp

# Custom profile
# /etc/apparmor.d/containers/myapp
# profile myapp flags=(attach_disconnected) {
#   #include <abstractions/base>
#   #include <abstractions/nameservice>
#   network inet stream,
#   file rw,
#   deny @{PROC}/sys/kernel/** r,
# }

# Load profile
sudo apparmor_parser -r /etc/apparmor.d/containers/myapp
```

---

## Monitoring and Logging

### Container Metrics

```bash
# Resource usage
podman stats --no-stream

# Continuous monitoring
podman stats

# Specific container
podman stats myapp
```

### Logging Drivers

```bash
# JSON file logging (default)
podman run --log-driver=json-file --log-opt max-size=10m --log-opt max-file=3 myapp

# Journald logging
podman run --log-driver=journald myapp

# Syslog
podman run --log-driver=syslog --log-opt syslog-address=udp://localhost:514 myapp

# None (disable logging)
podman run --log-driver=none myapp
```

### Log Rotation

```bash
# Configure log rotation for json-file
cat > /etc/containers/containers.conf << 'EOF'
[containers]
log_driver = "json-file"
log_size_max = "10m"
log_file_max = "3"
EOF
```

---

## CI/CD Integration

### GitHub Actions with Podman

```yaml
# .github/workflows/container.yml
name: Container Build

on:
  push:
    branches: [main]
  pull_request:
    branches: [main]

jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      
      - name: Install Podman
        run: |
          sudo apt update
          sudo apt install -y podman buildah skopeo
      
      - name: Build image
        run: podman build -t myapp:${{ github.sha }} .
      
      - name: Run tests
        run: |
          podman run --rm myapp:${{ github.sha }} cargo test
      
      - name: Push to registry
        if: github.event_name == 'push'
        run: |
          echo "${{ secrets.REGISTRY_PASSWORD }}" | podman login -u "${{ secrets.REGISTRY_USER }}" --password-stdin registry.example.com
          podman tag myapp:${{ github.sha }} registry.example.com/myorg/myapp:${{ github.sha }}
          podman push registry.example.com/myorg/myapp:${{ github.sha }}
```

---

## Troubleshooting

| Issue | Solution |
|-------|----------|
| `permission denied` on volumes | Use `:Z` or `:z` suffix, check SELinux/AppArmor |
| `cannot allocate memory` | Increase memory limit: `--memory=2g` |
| `port already in use` | Check `podman ps`, use different host port |
| `image not found` | Check registry authentication, `podman login` |
| `container exits immediately` | Check logs: `podman logs <container>`, ensure foreground process |
| `rootless: failed to create user namespace` | Check `/etc/subuid`, `/etc/subgid`, `user.max_user_namespaces` |
| `DNS not working in container` | Check `/etc/resolv.conf`, use `--dns=1.1.1.1` |
| `cannot pull image` | Check `podman search`, verify image name, check network |

---

## Resources

- [Podman Documentation](https://docs.podman.io/)
- [Buildah Documentation](https://buildah.io/)
- [Skopeo Documentation](https://github.com/containers/skopeo)
- [Distrobox Documentation](https://distrobox.privatedns.org/)
- [OCI Runtime Spec](https://github.com/opencontainers/runtime-spec)
- [RUSTOS System Administration](SYSTEM_ADMINISTRATION.md)

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*