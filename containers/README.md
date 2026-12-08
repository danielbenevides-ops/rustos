# rustos Container Integration

Complete container infrastructure for rustos, integrating Podman, containerd, CRI-O, Buildah, and more with runit service supervision.

## Architecture Overview

```
┌─────────────────────────────────────────────────────────────────┐
│                      runit Service Supervision                   │
├─────────────────────────────────────────────────────────────────┤
│  fuse-overlayfs │ containerd │ podman │ crio │ registry │ ...   │
└─────────────────────────────────────────────────────────────────┘
                              │
        ┌─────────────────────┼─────────────────────┐
        ▼                     ▼                     ▼
   ┌─────────┐           ┌─────────┐           ┌─────────┐
   │  OCI    │           │  CRI    │           │  WASM   │
   │ Runtime │           │ Runtime │           │ Runtime │
   │ (crun/  │           │ (CRI-O) │           │(wasmtime)│
   │ youki)  │           │         │           │         │
   └─────────┘           └─────────┘           └─────────┘
        │                     │                     │
        └─────────────────────┼─────────────────────┘
                              ▼
                    ┌─────────────────┐
                    │  xbps-packages  │
                    │  (Void Linux)   │
                    └─────────────────┘
```

## Components

### 1. Podman/containerd Rootless Setup
- **containerd**: Rootless container runtime with CRI plugin
- **Podman**: Rootless container engine with Docker-compatible API
- **fuse-overlayfs**: Rootless overlay filesystem for storage

### 2. Quadlet (systemd-native) Service Definitions
- Adapted for runit supervision
- Socket activation for Podman API and Docker-compatible API
- Service dependencies managed by runit

### 3. OCI Image Builder (from xbps packages)
- Builds OCI-compliant images directly from Void Linux xbps packages
- Uses xbps-src for reproducible package builds
- Creates minimal distroless images

### 4. Distroless Base Images (musl + busybox)
- Minimal base image: ~5MB compressed
- musl libc + busybox only
- No shell, no package manager, no unnecessary binaries
- Optimized for security and size

### 5. Buildah Integration for xbps-src
- Build container images using xbps-src packages
- Integrates with existing Void Linux package workflow
- Supports multi-stage builds

### 6. Container Registry Server
- Distribution/Registry v2 implementation
- TLS termination with self-signed certs (configurable)
- Token-based authentication
- Webhook notifications
- Prometheus metrics

### 7. Image Signing/Verification (cosign)
- Sigstore/cosign integration
- Keyless signing with Fulcio/Re/Rekor
- SLSA provenance attestation
- Signature verification in CRI-O and Podman

### 8. Kubernetes CRI-O Integration
- CRI-O configured for rootless operation
- Compatible with Kubernetes kubelet
- Supports crun, youki, and wasmtime runtimes
- Image signature verification

### 9. WASM/WASI Support (wasmtime)
- wasmtime as OCI runtime for WebAssembly workloads
- Component model support
- WASI preview1/preview2
- Integration with containerd and CRI-O

### 10. Systemd-free Container Runtime (crun, youki)
- **crun**: Fast, lightweight OCI runtime (C)
- **youki**: Rust-based OCI runtime
- **runc**: Fallback reference implementation
- All configured for rootless, systemd-free operation

## Quick Start

### Prerequisites
- Linux kernel 5.15+ with user namespace support
- runit service supervision
- Void Linux (for xbps-src) or compatible distribution
- uid/gid mapping configured in `/etc/subuid` and `/etc/subgid`

### Installation

```bash
# Clone and setup
git clone https://github.com/rustos/containers.git
cd containers

# Run setup (requires root for runit service installation)
sudo ./scripts/container-manager.sh setup

# Enable all services
sudo ./scripts/container-manager.sh enable all

# Start all services
sudo ./scripts/container-manager.sh start all

# Check status
./scripts/container-manager.sh status all

# Health check
./scripts/container-manager.sh health
```

### Building Container Images

```bash
# Build distroless base image
./scripts/xbps-container-build.sh build-base

# Build image from xbps package
./scripts/xbps-container-build.sh build-package nginx

# Build custom image with multiple packages
./scripts/xbps-container-build.sh build-custom "nginx curl vim" myapp:latest

# Push and sign
./scripts/xbps-container-build.sh -p --sign build-package nginx registry.example.com/nginx:1.24
```

### Using the Container Runtime

```bash
# Podman (Docker-compatible)
podman --url unix:///run/user/1000/podman/podman.sock run -it rustos/distroless-musl-busybox:latest

# Buildah
buildah bud -t myapp:latest -f Containerfile .

# CRI-O (for Kubernetes)
crictl --runtime-endpoint unix:///run/user/1000/crio/crio.sock pull registry.rustos.local/nginx:latest

# Registry
curl https://registry.rustos.local:5000/v2/_catalog
```

## Configuration

### Main Configuration Files

| Component | Config File | Description |
|-----------|-------------|-------------|
| containerd | `/etc/containerd/config.toml` | Rootless containerd config |
| Podman | `/etc/containers/containers.conf` | Rootless Podman config |
| CRI-O | `/etc/crio/crio.conf` | Kubernetes CRI runtime config |
| Registry | `/etc/registry/config.yml` | Distribution registry config |
| wasmtime | `/etc/wasmtime/config.toml` | WASM runtime config |
| Runtimes | `/etc/containers/runtimes.conf` | crun/youki/runc config |

### Runit Services

Services are installed to `/etc/runit/sv/containers/` and linked to `/etc/runit/runsvdir/default/`:

```
containers/
├── fuse-overlayfs    # Overlay filesystem daemon
├── containerd        # Containerd runtime
├── podman            # Podman REST API socket
├── podman-docker     # Podman Docker-compatible socket
├── crio              # CRI-O Kubernetes runtime
├── registry          # Container registry
├── buildah           # Buildah environment
└── wasmtime          # WASM runtime
```

### Service Management

```bash
# Start specific services
sudo ./scripts/container-manager.sh start containerd podman

# Stop services
sudo ./scripts/container-manager.sh stop registry

# Restart services
sudo ./scripts/container-manager.sh restart crio

# View logs
./scripts/container-manager.sh logs containerd
```

## Rootless Configuration

### User Namespace Setup

```bash
# /etc/subuid
user:100000:65536

# /etc/subgid
user:100000:65536
```

### Kernel Parameters

```bash
# /etc/sysctl.d/99-containers.conf
user.max_user_namespaces=28633
kernel.unprivileged_userns_clone=1
```

## Image Signing

### Generate Keys

```bash
./cosign/cosign.sh generate-key
```

### Sign Images

```bash
./cosign/cosign.sh sign -i registry.rustos.local/nginx:latest
```

### Verify Images

```bash
./cosign/cosign.sh verify -i registry.rustos.local/nginx:latest
```

## WASM/WASI Workloads

```bash
# Build WASM module
rustup target add wasm32-wasi
cargo build --target wasm32-wasi --release

# Run with wasmtime
wasmtime run target/wasm32-wasi/release/app.wasm

# Run as container (requires containerd with wasmtime runtime)
nerdctl --address /run/user/1000/containerd/containerd.sock \
    run --runtime=io.containerd.wasmtime.v1 \
    --platform=wasi/wasm32 \
    my-wasm-app:latest
```

## Kubernetes Integration

### Configure kubelet for CRI-O

```yaml
# /var/lib/kubelet/config.yaml
containerRuntimeEndpoint: "unix:///run/user/1000/crio/crio.sock"
imageServiceEndpoint: "unix:///run/user/1000/crio/crio.sock"
```

### RuntimeClass for WASM

```yaml
apiVersion: node.k8s.io/v1
kind: RuntimeClass
metadata:
  name: wasmtime
handler: wasmtime
```

## Security Features

- **Rootless**: All services run as non-root user
- **User Namespaces**: Full UID/GID mapping isolation
- **Seccomp**: Default deny profiles for all runtimes
- **Capabilities**: Minimal capability sets
- **Read-only RootFS**: Distroless images are immutable
- **Image Signing**: Cosign/Sigstore verification
- **No systemd**: Pure runit supervision

## Directory Structure

```
/home/user/rustos/containers/
├── config/              # Configuration files
│   ├── containerd.toml
│   ├── podman-containers.conf
│   └── ...
├── quadlet/             # Quadlet service definitions
├── oci-builder/         # OCI image builder scripts
├── distroless/          # Distroless base images
├── buildah/             # Buildah integration
├── registry/            # Registry server config
├── cosign/              # Image signing scripts
├── crio/                # CRI-O config
├── wasm/                # WASM/WASI config
├── runtimes/            # Runtime configs (crun, youki)
├── runit-services/      # Runit service definitions
├── scripts/             # Management scripts
└── README.md
```

## Troubleshooting

### Check Service Status

```bash
./scripts/container-manager.sh status all
./scripts/container-manager.sh health
```

### View Logs

```bash
# Service logs via svlogd
tail -f /etc/runit/sv/containers/containerd/log/main/current

# Or via container-manager
./scripts/container-manager.sh logs containerd
```

### Common Issues

1. **fuse-overlayfs not starting**: Check kernel FUSE support and user permissions
2. **containerd socket missing**: Verify fuse-overlayfs is running first
3. **Permission denied**: Check `/etc/subuid` and `/etc/subgid` mappings
4. **Registry TLS errors**: Regenerate certificates or configure CA trust

## Development

### Adding New Runtimes

1. Add runtime config to `runtimes/runtimes.conf`
2. Create runit service in `runit-services/`
3. Register with containerd/CRI-O in their configs
4. Run `container-manager.sh setup` to install

### Extending Base Images

Edit `distroless/Dockerfile.musl-busybox` or use `oci-builder/build-oci-image.sh` with custom packages.

## License

MIT License - see LICENSE file for details.

## Contributing

1. Fork the repository
2. Create feature branch
3. Make changes with tests
4. Submit pull request

## Support

- Issues: https://github.com/rustos/containers/issues
- Documentation: https://docs.rustos.local/containers