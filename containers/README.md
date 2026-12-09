# RUSTOS Container Integration

Comprehensive container infrastructure for RUSTOS with runit service supervision.

## Components

### 1. Rootless Container Support (`crates/rootless`)
- User namespace management
- Cgroup v2 delegation
- Rootless networking (CNI, Netavark, Pasta, slirp4netns)
- Storage drivers (overlay, vfs, btrfs, zfs)
- Runit service integration

### 2. Containerd (`containerd/`)
- Rootless containerd configuration
- CRI plugin for Kubernetes
- Multiple runtime support (runc, crun, youki, wasmtime)
- Quadlet service definitions

### 3. Podman (`podman/`)
- Rootless Podman configuration
- Buildah integration
- CNI networking
- Quadlet service definitions

### 4. CRI-O (`crio/`)
- Kubernetes Container Runtime Interface implementation
- Multiple runtime support (crun, youki, wasmtime)
- Sandbox and container management
- Metrics and monitoring
- Runit service integration

### 5. OCI Image Builder (`crates/oci-builder`)
- Build OCI images from xbps packages
- Multi-architecture support (x86_64, aarch64)
- Layer and manifest management
- Runit service integration

### 6. Distroless Base Images (`crates/distroless`)
- musl + busybox (minimal)
- glibc + busybox (compatibility)
- Static binary support (scratch-based)
- ARM64 variants

### 7. Buildah (`crates/buildah`)
- xbps-src integration
- Containerfile generation
- Registry push support

### 8. Container Registry (`crates/registry`)
- OCI Distribution Spec compliant
- Authentication (token, htpasswd)
- Webhook notifications
- Prometheus metrics
- TLS support

### 9. Cosign (`crates/cosign`)
- Image signing and verification
- Keyless signing (OIDC)
- Hardware security module support
- SLSA provenance attestation
- SBOM generation

### 10. WASM/WASI (`crates/wasmtime`)
- Wasmtime OCI runtime integration
- Component model support
- WASI preview1/preview2
- Runit service integration

### 11. Alternative Runtimes
- **crun** (`runtimes/crun`) - Fast C-based OCI runtime
- **youki** (`runtimes/youki`) - Rust-based OCI runtime

### 12. Runit Service Supervision (`runit-services/`)
All components integrate with runit:
- `rustos-containerd` - Containerd daemon
- `rustos-podman` - Podman API service
- `rustos-crio` - CRI-O Kubernetes runtime
- `rustos-registry` - Container registry
- `rustos-buildah` - Build environment
- `rustos-wasmtime` - WASM runtime
- `rustos-crun` - crun runtime environment
- `rustos-youki` - youki runtime environment
- `rustos-network` - Container networking
- `rustos-storage` - Container storage
- `rustos-cosign` - Signing/verification
- `rustos-oci-builder` - Image builder

### 13. Quadlet Definitions (`quadlet/`)
Systemd-native service definitions adapted for runit:
- `containerd.service`
- `podman.service`
- `crio.service`
- `registry.service`
- `buildah.service`
- `wasmtime.service`
- `crun.service`
- `youki.service`

## Quick Start

### 1. Setup (run as root)
```bash
./scripts/setup-containers.sh
```

### 2. Start Services
```bash
# Start all container services
sv up rustos-*

# Check status
sv status rustos-*
```

### 3. Build an Image
```bash
# Using OCI builder from xbps packages
oci-builder build myapp nginx curl

# Using Buildah with xbps-src
xbps-buildah.sh nginx myapp:latest
```

### 4. Run Containers
```bash
# With Podman
podman run -it rustos/distroless-musl-busybox:latest

# With CRI-O (Kubernetes)
crictl pull rustos/distroless-musl-busybox:latest
crictl run pod.yaml container.yaml
```

### 5. Sign and Verify Images
```bash
# Sign an image
cosign sign --key /etc/cosign/keys/cosign.key registry.rustos.local/myapp:latest

# Verify an image
cosign verify --key /etc/cosign/keys/cosign.pub registry.rustos.local/myapp:latest
```

### 6. Run WASM Workloads
```bash
# Run a WASM module
wasmtime run --dir /:/ myapp.wasm

# Or via container runtime
podman run --runtime=wasmtime --annotation module.wasm.image/variant=wasm myapp.wasm
```

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    RUSTOS Container Stack                    │
├─────────────────────────────────────────────────────────────┤
│  Orchestration: Kubernetes (CRI-O) / Podman / Buildah       │
├─────────────────────────────────────────────────────────────┤
│  Runtime: containerd → crun / youki / wasmtime              │
├─────────────────────────────────────────────────────────────┤
│  Images: OCI Builder (xbps) → Registry → Cosign             │
├─────────────────────────────────────────────────────────────┤
│  Base: Distroless (musl/glibc/scratch)                      │
├─────────────────────────────────────────────────────────────┤
│  Network: CNI / Netavark / Pasta                            │
│  Storage: OverlayFS (fuse-overlayfs)                        │
│  Supervision: runit                                         │
└─────────────────────────────────────────────────────────────┘
```

## Configuration

All components are configured via TOML/YAML files in `config/`:

- `containerd.toml` - containerd configuration
- `podman-containers.conf` - Podman configuration
- `registry.yml` - Registry configuration
- `wasmtime.toml` - Wasmtime configuration
- `cosign.yaml` - Cosign configuration
- `oci-builder.toml` - OCI builder configuration

## Building from Source

```bash
# Build all components
cargo build --release --workspace

# Build specific component
cargo build --release -p rustos-oci-builder
cargo build --release -p rustos-crio
cargo build --release -p rustos-wasmtime
```

## Testing

```bash
# Run unit tests
cargo test --workspace

# Run integration tests (requires root)
sudo ./scripts/test-containers.sh
```

## Directory Structure

```
containers/
├── config/                 # Configuration files
├── quadlet/               # Quadlet service definitions
├── runit-services/        # Runit service definitions
├── scripts/               # Setup and utility scripts
├── distroless/            # Distroless Dockerfiles
├── oci-builder/           # OCI builder scripts
├── buildah/               # Buildah integration scripts
├── wasm/                  # Wasmtime configuration
├── cosign/                # Cosign configuration
├── crio/                  # CRI-O implementation
├── runtimes/
│   ├── crun/              # crun integration
│   └── youki/             # youki integration
└── crates/
    ├── rootless/          # Rootless container support
    ├── oci-builder/       # OCI image builder
    ├── distroless/        # Distroless base images
    ├── buildah/           # Buildah integration
    ├── registry/          # Container registry
    ├── cosign/            # Image signing
    └── wasmtime/          # WASM runtime
```

## Security Features

- **Rootless by default** - All containers run without root privileges
- **User namespaces** - UID/GID mapping for isolation
- **Cgroup v2** - Resource limits and delegation
- **Seccomp profiles** - Syscall filtering
- **Image signing** - Cosign with keyless and key-based signing
- **SBOM generation** - Software Bill of Materials
- **SLSA provenance** - Supply chain attestation
- **TLS everywhere** - Registry, API, and inter-service communication

## License

Apache-2.0 OR MIT