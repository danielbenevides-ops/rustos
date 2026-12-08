# OCI Image Builder

A comprehensive toolchain for building OCI container images from xbps packages with full supply chain security.

## Features

- 🏗️ **Multi-stage Dockerfile Generation** - Build and runtime stages from xbps templates
- 📦 **Layer Caching** - Each xbps package becomes a reusable Docker layer
- 📋 **SBOM Generation** - CycloneDX, SPDX, and Syft formats via Syft
- 🔐 **Image Signing** - Cosign keyless and key-based signing with transparency logs
- 🔍 **Vulnerability Scanning** - Trivy and Grype integration with SARIF output
- 🏗️ **Multi-arch Manifests** - x86_64, aarch64, riscv64, ppc64le, s390x support
- 📦 **Distroless Images** - musl + busybox + app only, minimal attack surface
- ☸️ **Kubernetes Integration** - CRI-O/containerd configs, deployment templates
- 📤 **GHCR Push** - GitHub Container Registry with multi-arch and signing
- 🔄 **CI/CD Ready** - GitHub Actions workflow included

## Quick Start

```bash
# Build the tool
cd H:\rustos\scripts\oci
./build.sh --install

# Initialize a new project
oci-builder init --name myapp --dir ./myapp

# Build from template
oci-builder build --template package.yaml --arch x86_64 --tag myapp:1.0.0

# Generate Dockerfile
oci-builder generate-dockerfile --template package.yaml --output Dockerfile

# Scan for vulnerabilities
oci-builder scan --image myapp:1.0.0 --scanner trivy --severity high

# Sign image (keyless)
oci-builder sign --image myapp:1.0.0 --keyless

# Generate K8s manifests
oci-builder k8s-deploy --image myapp:1.0.0 --output ./k8s --production

# Push to GHCR
oci-builder push-ghcr --image myapp:1.0.0 --owner myorg --repo myapp --tags v1.0.0,latest
```

## Project Structure

```
oci/
├── Cargo.toml              # Rust project manifest
├── build.sh                # Unix build script
├── build.ps1               # Windows build script
├── README.md               # This file
├── src/
│   └── main.rs             # Main CLI entry point
├── templates/
│   └── package.yaml.template  # xbps package template
├── builders/
│   ├── layer_cache.rs      # Layer caching system
│   ├── multiarch.rs        # Multi-arch manifest builder
│   └── distroless.rs       # Distroless image builder
├── generators/
│   └── sbom.rs             # SBOM generator (CycloneDX/SPDX/Syft)
├── signers/
│   └── cosign.rs           # Cosign/Notation signing
├── scanners/
│   └── vuln.rs             # Vulnerability scanner (Trivy/Grype)
├── deploy/
│   ├── crio_containerd.rs  # CRI-O/containerd configs
│   └── k8s.rs              # Kubernetes deployment templates
└── registry/
    └── ghcr.rs             # GHCR push integration
```

## xbps Package Template

Create a `package.yaml` file based on the template:

```yaml
package:
  name: "myapp"
  version: "1.0.0"
  revision: "1"
  architecture:
    - "x86_64"
    - "aarch64"
    - "riscv64"
  maintainer: "Your Name <email@example.com>"
  license: "MIT"
  homepage: "https://example.com/myapp"
  description: "My application built from xbps"

dependencies:
  - name: "gcc"
    kind: "build"
  - name: "musl"
    kind: "runtime"
  - name: "ca-certificates"
    kind: "runtime"

build:
  build_style: "gnu-configure"
  configure_args:
    - "--prefix=/usr/local"
  make_args:
    - "-j$(nproc)"

runtime:
  entrypoint: ["/usr/local/bin/myapp"]
  cmd: ["--help"]
  exposed_ports: [8080]
  user: "appuser"

security:
  run_as_non_root: true
  read_only_root_fs: true
  drop_capabilities: ["ALL"]

metadata:
  labels:
    org.opencontainers.image.title: "myapp"
```

## Distroless Images

Build minimal images with only your app and runtime dependencies:

```bash
# From a compiled binary
oci-builder distroless \
  --binary ./target/x86_64-unknown-linux-musl/release/myapp \
  --name myapp \
  --version 1.0.0 \
  --base busybox-musl \
  --ca-certs --tzdata

# For Rust projects (static musl)
oci-builder distroless \
  --binary ./target/x86_64-unknown-linux-musl/release/myapp \
  --name myapp \
  --version 1.0.0 \
  --base scratch
```

## Multi-Architecture Builds

```bash
# Build for multiple architectures
oci-builder build --template package.yaml --arch x86_64 --tag myapp:v1.0.0
oci-builder build --template package.yaml --arch aarch64 --tag myapp:v1.0.0
oci-builder build --template package.yaml --arch riscv64 --tag myapp:v1.0.0

# Create and push multi-arch manifest
oci-builder manifest --image myapp:v1.0.0 --arches x86_64,aarch64,riscv64 --push
```

## Supply Chain Security

### SBOM Generation

```bash
# Generate all formats
oci-builder generate-sbom --image myapp:latest --format cyclonedx --output sbom.cdx.json
oci-builder generate-sbom --image myapp:latest --format spdx --output sbom.spdx.json
oci-builder generate-sbom --image myapp:latest --format syft --output sbom.syft.json
```

### Image Signing

```bash
# Keyless signing (uses OIDC identity)
oci-builder sign --image myapp:latest --keyless

# Key-based signing
oci-builder sign --image myapp:latest --key cosign.key

# Verify signatures
oci-builder verify --image myapp:latest --identity user@domain.com --issuer https://token.actions.githubusercontent.com
```

### Vulnerability Scanning

```bash
# Scan with Trivy (default)
oci-builder scan --image myapp:latest --scanner trivy --severity high --format sarif --output results.sarif

# Scan with Grype
oci-builder scan --image myapp:latest --scanner grype --severity critical

# Scan with both and merge results
oci-builder scan --image myapp:latest --scanner both --severity medium
```

## Kubernetes Deployment

```bash
# Basic deployment
oci-builder k8s-deploy --image myapp:latest --output ./k8s --namespace production

# Production-ready with HPA, PDB, NetworkPolicy
oci-builder k8s-deploy --image myapp:latest --output ./k8s --production --replicas 5
```

Generated manifests include:
- Deployment with security contexts
- Service (ClusterIP/LoadBalancer)
- Ingress (optional)
- HorizontalPodAutoscaler (production)
- PodDisruptionBudget (production)
- NetworkPolicy (production)
- Kustomization.yaml

## CRI-O / containerd Configuration

```bash
# Generate CRI-O config
oci-builder gen-crio-config --output /etc/crio/crio.conf --cgroup-v2

# Generate containerd config
oci-builder gen-containerd-config --output /etc/containerd/config.toml --systemd-cgroup
```

## GitHub Container Registry

```bash
# Push with multiple tags
oci-builder push-ghcr \
  --image myapp:latest \
  --owner myorg \
  --repo myapp \
  --tags v1.0.0,latest \
  --token $GHCR_TOKEN
```

## CI/CD Integration

The tool includes a GitHub Actions workflow template:

```yaml
# .github/workflows/build.yml
# Generated with: oci-builder init --name myapp
```

Features:
- Multi-arch builds (amd64, arm64)
- Buildx caching
- SBOM generation
- Cosign signing
- Trivy scanning with SARIF upload
- Multi-arch manifest creation

## Requirements

- Rust 1.75+
- Docker 24+ with Buildx
- Cosign 2.0+
- Syft 0.80+
- Trivy 0.45+ / Grype 0.70+
- kubectl (for K8s deployments)
- gh CLI (for GHCR operations)

## License

MIT OR Apache-2.0