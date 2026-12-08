# RUSTOS Container Deployment — Video Tutorial Script (10 min)

---

## Metadata
- **Title:** Container Deployment on RUSTOS — Podman, Rootless, Quadlet
- **Duration:** 10 minutes
- **Target Audience:** DevOps, developers, sysadmins
- **Prerequisites:** RUSTOS installed, user in `wheel` group
- **Script Version:** 1.0

---

## Structure Overview
| Segment | Time | Content |
|---------|------|---------|
| 0:00–0:45 | Intro & Podman vs Docker |
| 0:45–2:00 | Podman/containerd Setup |
| 2:00–3:30 | Rootless Containers |
| 3:30–5:00 | Podman-Compose |
| 5:00–7:00 | Quadlet (systemd-native) |
| 7:00–8:30 | Podman Images & Registries |
| 8:30–10:00 | Production Tips & Troubleshooting |

---

## Segment 1: Introduction & Podman vs Docker (0:00–0:45)

### Narration
> "RUSTOS uses Podman — a daemonless, rootless-compatible container engine. No Docker daemon, no root required for containers. Podman CLI is Docker-compatible (`podman run`, `podman build`, `podman compose`). We'll set it up, run rootless containers, use podman-compose for multi-container apps, and deploy with Quadlet for systemd integration."

### Screen Recording Cues
- [ ] Show `podman --version`
- [ ] Show `podman info` — rootless, cgroups v2
- [ ] Compare: `docker` alias → `podman`
- [ ] Mention: containerd available but Podman recommended

### Commands to Run
```bash
# Install Podman
sudo xbps-install podman

# Verify
podman --version
podman info --format json | jq .host.security.rootless

# Alias docker -> podman (optional)
echo 'alias docker=podman' >> ~/.bashrc
source ~/.bashrc
```

### Expected Output
```
# podman --version
podman version 5.0.1

# podman info --format json | jq .host.security.rootless
true
```

### Troubleshooting Tips
- **Podman not found:** `sudo xbps-install podman`
- **Rootless not working:** Check `cat /proc/sys/kernel/unprivileged_userns_clone` = 1
- **cgroups v2:** RUSTOS uses cgroups v2 by default — required for rootless

---

## Segment 2: Podman/containerd Setup (0:45–2:00)

### Narration
> "Podman runs without daemon. Images stored in `~/.local/share/containers/storage/`. We'll configure registries, pull images, and run basic containers."

### Screen Recording Cues
- [ ] Show `/etc/containers/registries.conf` — add docker.io, ghcr.io, quay.io
- [ ] Pull image: `podman pull docker.io/library/alpine:latest`
- [ ] Run container: `podman run --rm alpine echo hello`
- [ ] List images: `podman images`
- [ ] List containers: `podman ps -a`
- [ ] Show containerd alternative: `sudo xbps-install containerd`, `ctr`

### Commands to Run
```bash
# Configure registries
sudo mkdir -p /etc/containers
cat > /etc/containers/registries.conf << 'EOF'
unqualified-search-registries = ["docker.io", "ghcr.io", "quay.io"]

[[registry]]
prefix = "docker.io"
location = "docker.io"

[[registry]]
prefix = "ghcr.io"
location = "ghcr.io"

[[registry]]
prefix = "quay.io"
location = "quay.io"
EOF

# Pull and run
podman pull alpine:latest
podman run --rm alpine echo "Hello from Podman on RUSTOS!"

# List
podman images
podman ps -a

# Inspect
podman inspect alpine:latest | jq .[0].Config.Cmd

# containerd (alternative)
# sudo xbps-install containerd
# sudo ln -s /etc/sv/containerd /var/service/
# sudo sv up containerd
# ctr images pull docker.io/library/alpine:latest
# ctr run --rm docker.io/library/alpine:latest hello echo hello
```

### Expected Output
```
# podman pull alpine:latest
Resolving "alpine" using unqualified-search-registries (/etc/containers/registries.conf)
Trying docker.io/library/alpine:latest
Getting image source signatures
Copying blob sha256:...
Copying config sha256:...
Writing manifest to image destination
Storing signatures

# podman run --rm alpine echo "Hello from Podman on RUSTOS!"
Hello from Podman on RUSTOS!

# podman images
REPOSITORY                      TAG      IMAGE ID      CREATED      SIZE
docker.io/library/alpine        latest   a1b2c3d4e5f6  2 weeks ago  7.8 MB
```

### Troubleshooting Tips
- **Image pull fails:** Check `/etc/containers/registries.conf` syntax, network connectivity
- **Permission denied:** Rootless needs `user.max_user_namespaces` — `echo 28633 | sudo tee /proc/sys/user/max_user_namespaces`
- **Storage full:** `podman system prune -a` removes unused images/containers
- **containerd vs Podman:** Podman for dev/CI, containerd for Kubernetes CRI

---

## Segment 3: Rootless Containers (2:00–3:30)

### Narration
> "Rootless = containers run as your user, no sudo. Uses user namespaces for UID/GID mapping. We'll enable rootless, run containers as non-root, and handle port binding (<1024)."

### Screen Recording Cues
- [ ] Verify rootless: `podman info | grep rootless`
- [ ] Show UID mapping: `cat /etc/subuid`, `/etc/subgid`
- [ ] Run rootless: `podman run -d -p 8080:80 nginx:alpine`
- [ ] Show process: `ps aux | grep nginx` — runs as user
- [ ] Port <1024: `sysctl net.ipv4.ip_unprivileged_port_start=80` or use `podman run --cap-add=NET_BIND_SERVICE`

### Commands to Run
```bash
# Verify rootless setup
podman info --format "{{.Host.Security.Rootless}}"

# Check subuid/subgid (auto-configured by xbps)
cat /etc/subuid
cat /etc/subgid

# Should show: user:100000:65536

# Run rootless container
podman run -d --name web -p 8080:80 nginx:alpine

# Check process owner
ps aux | grep nginx

# Test
curl http://localhost:8080

# Bind privileged port (<1024) — two options:
# Option 1: sysctl (persistent)
echo 'net.ipv4.ip_unprivileged_port_start=80' | sudo tee /etc/sysctl.d/99-unprivileged-ports.conf
sudo sysctl --system

# Option 2: capability (per-container)
podman run -d --name web2 -p 80:80 --cap-add=NET_BIND_SERVICE nginx:alpine

# Rootless with systemd (user service)
systemctl --user enable --now podman.socket
podman --remote run -d --name web3 -p 8080:80 nginx:alpine
```

### Expected Output
```
# podman info --format "{{.Host.Security.Rootless}}"
true

# cat /etc/subuid
user:100000:65536

# ps aux | grep nginx
user      12345  0.0  0.1  123456  7890 ?        Sl   14:30   0:00 nginx: master process
user      12346  0.0  0.1  123456  7890 ?        Sl   14:30   0:00 nginx: worker process
# ^ Running as 'user', not root!

# curl http://localhost:8080
<!DOCTYPE html>
<html>
<head><title>Welcome to nginx!</title></head>
...
```

### Troubleshooting Tips
- **"Permission denied" on port 80:** Use `--cap-add=NET_BIND_SERVICE` or sysctl
- **UID mapping errors:** Ensure `/etc/subuid` and `/etc/subgid` have entry for your user
- **Rootless containers can't see host network:** Use `--network=host` or `--network=slirp4netns`
- **systemd --user:** Enable `podman.socket` for rootless systemd integration

---

## Segment 4: Podman-Compose (3:30–5:00)

### Narration
> "podman-compose brings docker-compose compatibility to Podman. Uses `compose.yaml` (or `docker-compose.yml`). We'll deploy a multi-container app: web + database + cache."

### Screen Recording Cues
- [ ] Install: `sudo xbps-install podman-compose`
- [ ] Create `compose.yaml` with services: web, db, redis
- [ ] Run: `podman-compose up -d`
- [ ] Show: `podman-compose ps`, `podman-compose logs`
- [ ] Scale: `podman-compose up -d --scale web=3`
- [ ] Stop: `podman-compose down`

### Commands to Run
```bash
# Install
sudo xbps-install podman-compose

# Create project
mkdir -p ~/myapp
cd ~/myapp

# compose.yaml
cat > compose.yaml << 'EOF'
version: "3.8"

services:
  web:
    image: nginx:alpine
    ports:
      - "8080:80"
    volumes:
      - ./html:/usr/share/nginx/html:ro
    depends_on:
      - db
      - redis
    environment:
      - DATABASE_URL=postgresql://user:pass@db:5432/myapp
      - REDIS_URL=redis://redis:6379

  db:
    image: postgres:16-alpine
    environment:
      - POSTGRES_DB=myapp
      - POSTGRES_USER=user
      - POSTGRES_PASSWORD=pass
    volumes:
      - db_data:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U user -d myapp"]
      interval: 10s
      timeout: 5s
      retries: 5

  redis:
    image: redis:7-alpine
    volumes:
      - redis_data:/data
    healthcheck:
      test: ["CMD", "redis-cli", "ping"]
      interval: 10s
      timeout: 5s
      retries: 5

volumes:
  db_data:
  redis_data:

networks:
  default:
    name: myapp_net
EOF

# Create simple HTML
mkdir -p html
echo '<h1>Hello from Podman Compose on RUSTOS!</h1>' > html/index.html

# Deploy
podman-compose up -d

# Check status
podman-compose ps
podman-compose logs -f

# Scale web
podman-compose up -d --scale web=3

# Stop
podman-compose down
# With volumes:
podman-compose down -v
```

### Expected Output
```
# podman-compose up -d
[+] Running 4/4
 ✔ Network myapp_net        Created
 ✔ Volume "myapp_db_data"   Created
 ✔ Volume "myapp_redis_data" Created
 ✔ Container myapp-db-1     Started
 ✔ Container myapp-redis-1  Started
 ✔ Container myapp-web-1    Started

# podman-compose ps
NAME           IMAGE               COMMAND                  STATUS     PORTS
myapp-db-1     postgres:16-alpine  "docker-entrypoint.s…"  running    5432/tcp
myapp-redis-1  redis:7-alpine      "docker-entrypoint.s…"  running    6379/tcp
myapp-web-1    nginx:alpine        "/docker-entrypoint.…"  running    0.0.0.0:8080->80/tcp

# podman-compose up -d --scale web=3
[+] Running 2/2
 ✔ Container myapp-web-2  Started
 ✔ Container myapp-web-3  Started
```

### Troubleshooting Tips
- **podman-compose not found:** `sudo xbps-install podman-compose` (Python package)
- **Volume permissions:** Rootless maps UIDs — use `:Z` or `:z` SELinux labels if needed
- **Healthcheck failing:** Check container logs: `podman-compose logs db`
- **Network not found:** `podman network ls` — compose creates network automatically
- **Version mismatch:** Use `version: "3.8"` for best compatibility

---

## Segment 5: Quadlet — systemd-Native Containers (5:00–7:00)

### Narration
> "Quadlet runs containers as systemd units — no daemon, no compose. `.container`, `.volume`, `.network`, `.kube` files in `/etc/containers/systemd/` or `~/.config/containers/systemd/`. systemd handles dependencies, restart, logging. Best for production services."

### Screen Recording Cues
- [ ] Show Quadlet file types: `.container`, `.volume`, `.network`, `.kube`
- [ ] Create `web.container` with `[Container]`, `[Service]`, `[Install]` sections
- [ ] Create `db.volume` for persistent data
- [ ] Enable: `systemctl --user enable --now web.container`
- [ ] Show status: `systemctl --user status web.container`
- [ ] Show logs: `journalctl --user -u web.container -f`

### Commands to Run
```bash
# Quadlet files go in user config (rootless) or system config (root)
mkdir -p ~/.config/containers/systemd
cd ~/.config/containers/systemd

# Volume for database
cat > db.volume << 'EOF'
[Volume]
Label=app=myapp
EOF

# Network
cat > myapp.network << 'EOF'
[Network]
Label=app=myapp
Driver=bridge
EOF

# Database container
cat > db.container << 'EOF'
[Unit]
Description=PostgreSQL Database
After=network-online.target
Wants=network-online.target
Requires=db.volume myapp.network

[Container]
Image=postgres:16-alpine
Network=myapp.network
Volume=db.volume:/var/lib/postgresql/data:Z
Environment=POSTGRES_DB=myapp
Environment=POSTGRES_USER=user
Environment=POSTGRES_PASSWORD=pass
HealthCmd=pg_isready -U user -d myapp
HealthInterval=10s
HealthTimeout=5s
HealthRetries=5

[Service]
Restart=always
RestartSec=10

[Install]
WantedBy=default.target
EOF

# Redis container
cat > redis.container << 'EOF'
[Unit]
Description=Redis Cache
After=network-online.target
Wants=network-online.target
Requires=myapp.network

[Container]
Image=redis:7-alpine
Network=myapp.network
Volume=redis_data:/data:Z
HealthCmd=redis-cli ping
HealthInterval=10s
HealthTimeout=5s
HealthRetries=5

[Service]
Restart=always
RestartSec=10

[Install]
WantedBy=default.target
EOF

# Web container
cat > web.container << 'EOF'
[Unit]
Description=Web Server
After=network-online.target db.container redis.container
Wants=network-online.target db.container redis.container
Requires=myapp.network

[Container]
Image=nginx:alpine
Network=myapp.network
PublishPort=8080:80
Volume=./html:/usr/share/nginx/html:ro,Z
Environment=DATABASE_URL=postgresql://user:pass@db:5432/myapp
Environment=REDIS_URL=redis://redis:6379

[Service]
Restart=always
RestartSec=10

[Install]
WantedBy=default.target
EOF

# Enable and start
systemctl --user daemon-reload
systemctl --user enable --now web.container db.container redis.container

# Check status
systemctl --user status web.container
systemctl --user list-units '*.container'

# View logs
journalctl --user -u web.container -f
journalctl --user -u db.container -f

# Stop
systemctl --user stop web.container db.container redis.container
```

### Expected Output
```
# systemctl --user enable --now web.container db.container redis.container
Created symlink /home/user/.config/systemd/user/default.target.wants/web.container → /home/user/.config/containers/systemd/web.container
Created symlink /home/user/.config/systemd/user/default.target.wants/db.container → /home/user/.config/containers/systemd/db.container
Created symlink /home/user/.config/systemd/user/default.target.wants/redis.container → /home/user/.config/containers/systemd/redis.container
web.container: Started
db.container: Started
redis.container: Started

# systemctl --user status web.container
● web.container - Web Server
     Loaded: loaded (/home/user/.config/containers/systemd/web.container; enabled; preset: disabled)
     Active: active (running) since Mon 2024-01-15 14:30:12 UTC; 5s ago
    Process: 12345 ExecStartPre=/usr/bin/podman pull nginx:alpine (code=exited, status=0/SUCCESS)
   Main PID: 12346 (podman)
      Tasks: 12 (limit: 4567)
     Memory: 45.2M
        CPU: 1.2s
     CGroup: /user.slice/user-1000.slice/user@1000.service/app.slice/web.container
             └─12346 /usr/bin/podman run --name=web --cidfile=...
```

### Troubleshooting Tips
- **Unit not found:** Run `systemctl --user daemon-reload` after creating/editing files
- **Container fails to start:** Check `journalctl --user -u <name>.container -f` for errors
- **Volume permissions:** Use `:Z` (private) or `:z` (shared) SELinux labels
- **Network not created:** Quadlet creates network from `.network` file — ensure `Requires=` includes it
- **Rootless vs system:** User units in `~/.config/containers/systemd/`, system in `/etc/containers/systemd/`

---

## Segment 6: Podman Images & Registries (7:00–8:30)

### Narration
> "Build custom images with `podman build` (or `buildah`), push to registries, and manage image lifecycle. We'll build a Rust app image, tag, push to GHCR, and scan for vulnerabilities."

### Commands to Run
```bash
# Build image from Containerfile (Dockerfile)
mkdir -p ~/myapp-rust
cd ~/myapp-rust

# Containerfile
cat > Containerfile << 'EOF'
# Multi-stage build for Rust
FROM rust:1.76-slim AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/myapp /usr/local/bin/myapp
EXPOSE 8080
USER 1000
CMD ["myapp"]
EOF

# Simple Rust app
mkdir -p src
cat > Cargo.toml << 'EOF'
[package]
name = "myapp"
version = "0.1.0"
edition = "2021"

[dependencies]
axum = "0.7"
tokio = { version = "1", features = ["full"] }
EOF

cat > src/main.rs << 'EOF'
use axum::{routing::get, Router};
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    let app = Router::new().route("/", get(|| async { "Hello from Rust on RUSTOS!" }));
    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    axum::Server::bind(&addr).serve(app.into_make_service()).await.unwrap();
}
EOF

# Build
podman build -t myapp:latest .

# Run locally
podman run -d --name myapp -p 8080:8080 myapp:latest
curl http://localhost:8080

# Tag for registry
podman tag myapp:latest ghcr.io/username/myapp:latest

# Login to GHCR
echo $GHCR_TOKEN | podman login ghcr.io -u username --password-stdin

# Push
podman push ghcr.io/username/myapp:latest

# Scan for vulnerabilities (grype)
podman run --rm -v /var/run/docker.sock:/var/run/docker.sock \
    anchore/grype ghcr.io/username/myapp:latest

# Clean up
podman rmi myapp:latest ghcr.io/username/myapp:latest
```

### Expected Output
```
# podman build -t myapp:latest .
STEP 1: FROM rust:1.76-slim AS builder
...
STEP 7: CMD ["myapp"]
COMMIT myapp:latest
--> a1b2c3d4e5f6

# podman run -d --name myapp -p 8080:8080 myapp:latest
a1b2c3d4e5f6...

# curl http://localhost:8080
Hello from Rust on RUSTOS!

# podman push ghcr.io/username/myapp:latest
Getting image source signatures
Copying blob sha256:...
Writing manifest to image destination
Storing signatures
```

### Troubleshooting Tips
- **Build fails:** Check `Containerfile` syntax, ensure Rust dependencies cached
- **Push denied:** Verify GHCR token has `write:packages` scope
- **Image too large:** Use multi-stage build, `slim`/`alpine` bases, `.containerignore`
- **Rootless push:** `podman login` stores auth in `~/.config/containers/auth.json`

---

## Segment 7: Production Tips & Troubleshooting (8:30–10:00)

### Narration
> "Production hardening: resource limits, health checks, log management, updates. We'll cover Quadlet resource limits, auto-updates with `podman auto-update`, and common issues."

### Screen Recording Cues
- [ ] Add resource limits to `.container`: `MemoryLimit=512M`, `CPUQuota=50%`
- [ ] Enable auto-update: `systemctl --user enable --now podman-auto-update.timer`
- [ ] Label images: `io.containers.autoupdate=registry`
- [ ] Log rotation: `journald` handles container logs via systemd
- [ ] Backup: `podman save -o backup.tar.gz myapp:latest`
- [ ] Troubleshoot: `podman top`, `podman exec`, `podman inspect`

### Commands to Run
```bash
# Add resource limits to web.container
cat >> ~/.config/containers/systemd/web.container << 'EOF'

[Service]
MemoryLimit=512M
CPUQuota=50%
MemorySwapMax=1G
LimitNOFILE=65536
EOF

# Reload and restart
systemctl --user daemon-reload
systemctl --user restart web.container

# Enable auto-update (checks daily)
systemctl --user enable --now podman-auto-update.timer

# Label image for auto-update
podman image inspect myapp:latest --format '{{.Labels}}'
# Add label: podman image tag myapp:latest myapp:latest --label "io.containers.autoupdate=registry"

# Backup image
podman save -o myapp-backup-$(date +%F).tar.gz myapp:latest

# Restore
podman load -i myapp-backup-2024-01-15.tar.gz

# Troubleshooting commands
podman top myapp
podman exec -it myapp sh
podman inspect myapp | jq .[0].NetworkSettings
podman logs myapp --tail 50
podman stats --no-stream

# System prune (clean unused)
podman system prune -a
```

### Expected Output
```
# systemctl --user enable --now podman-auto-update.timer
Created symlink /home/user/.config/systemd/user/timers.target.wants/podman-auto-update.timer → /usr/lib/systemd/user/podman-auto-update.timer

# podman stats --no-stream
ID           NAME      CPU%     MEM%     MEM USAGE / LIMIT     NET IO       BLOCK IO
a1b2c3d4e5f6  web      0.12%    2.3%     12.5MiB / 512MiB      1.2MB / 500KB  0B / 0B
```

### Troubleshooting Tips
- **Container OOM killed:** Increase `MemoryLimit` or optimize app memory usage
- **Auto-update not working:** Check `podman-auto-update.timer` status, ensure image has `io.containers.autoupdate` label
- **Logs filling disk:** Configure `journald` rate limiting in `/etc/systemd/journald.conf`
- **Permission denied on volumes:** Check `:Z`/`:z` labels, UID mapping in `/etc/subuid`
- **Network conflicts:** Use unique network names per project in `.network` files

---

## Post-Video Resources

### Links to Show in Description
- Podman Documentation: https://docs.podman.io/
- Quadlet Reference: https://docs.podman.io/en/latest/markdown/podman-systemd.unit.5.html
- podman-compose: https://github.com/containers/podman-compose
- Rootless Podman: https://rootlesscontaine.rs/
- Containerfile Reference: https://docs.docker.com/engine/reference/builder/
- GHCR: https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry
- Grype Scanner: https://github.com/anchore/grype

### Common Issues FAQ
1. **"Container can't resolve hostnames"** — Check `/etc/resolv.conf` in container, use `--dns` flag
2. **Rootless containers can't bind port 80** — Use `--cap-add=NET_BIND_SERVICE` or sysctl
3. **Quadlet unit fails silently** — Check `journalctl --user -u <name>.container`
4. **podman-compose volumes not persisting** — Ensure volume declared in `volumes:` section
5. **Image pull rate limited** — Authenticate with registry, use mirrors

---

## Production Notes
- **B-roll:** Terminal showing `systemctl --user status` tree, `podman stats` live
- **Graphics:** Quadlet unit dependency diagram (web → db, redis, network)
- **Callouts:** "🚀 Quadlet = systemd-native, no compose daemon" on Quadlet segment
- **Chapters:** YouTube timestamps per tool
- **Thumbnail:** "Podman on RUSTOS" + container + Podman logo + systemd logo