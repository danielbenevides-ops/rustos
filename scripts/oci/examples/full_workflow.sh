#!/bin/bash
# Full Workflow Example - OCI Image Builder
# Demonstrates all features in a complete pipeline

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORK_DIR="$SCRIPT_DIR/../work"
mkdir -p "$WORK_DIR"

echo "========================================"
echo "OCI Image Builder - Full Workflow Demo"
echo "========================================"

# Configuration
APP_NAME="rustos-demo"
VERSION="1.0.0"
ARCHS=("x86_64" "aarch64" "riscv64")
REGISTRY="ghcr.io"
OWNER="rustos"
REPO="rustos-demo"

# Step 1: Create package template
echo ""
echo "Step 1: Creating package template..."
cat > "$WORK_DIR/package.yaml" << 'EOF'
package:
  name: "rustos-demo"
  version: "1.0.0"
  revision: "1"
  architecture:
    - "x86_64"
    - "aarch64"
    - "riscv64"
  maintainer: "RustOS Team <team@rustos.org>"
  license: "MIT"
  homepage: "https://github.com/rustos/rustos-demo"
  description: "Demo application for OCI Image Builder"

dependencies:
  - name: "gcc"
    kind: "build"
  - name: "make"
    kind: "build"
  - name: "pkg-config"
    kind: "build"
  - name: "musl-devel"
    kind: "build"
  - name: "musl"
    kind: "runtime"
  - name: "ca-certificates"
    kind: "runtime"
  - name: "tzdata"
    kind: "runtime"

build:
  build_style: "gnu-configure"
  configure_args:
    - "--prefix=/usr/local"
    - "--disable-static"
    - "--enable-shared"
  make_args:
    - "-j$(nproc)"
  install_args:
    - "DESTDIR=/build/destdir"

runtime:
  entrypoint: ["/usr/local/bin/rustos-demo"]
  cmd: ["--help"]
  env:
    RUST_LOG: "info"
    APP_ENV: "production"
  exposed_ports:
    - 8080
    - 8443
  volumes:
    - "/data"
    - "/config"
  user: "appuser"
  workdir: "/app"

security:
  run_as_non_root: true
  read_only_root_fs: true
  drop_capabilities:
    - "ALL"
  add_capabilities: []
  seccomp_profile: "runtime/default"
  apparmor_profile: "runtime/default"

metadata:
  created: "2026-01-01T00:00:00Z"
  labels:
    org.opencontainers.image.title: "rustos-demo"
    org.opencontainers.image.description: "Demo application for OCI Image Builder"
    org.opencontainers.image.version: "1.0.0"
    org.opencontainers.image.authors: "RustOS Team <team@rustos.org>"
    org.opencontainers.image.licenses: "MIT"
    org.opencontainers.image.source: "https://github.com/rustos/rustos-demo"
    org.opencontainers.image.vendor: "RustOS"
    org.opencontainers.image.base.name: "voidlinux/voidlinux"
  annotations:
    io.github.rustos.builder: "oci-builder"
    io.github.rustos.version: "0.1.0"
EOF

# Step 2: Generate multi-stage Dockerfile
echo ""
echo "Step 2: Generating multi-stage Dockerfile..."
oci-builder generate-dockerfile \
  --template "$WORK_DIR/package.yaml" \
  --output "$WORK_DIR/Dockerfile.multi" \
  --multi-stage true \
  --distroless false

echo "Dockerfile generated at $WORK_DIR/Dockerfile.multi"

# Step 3: Build for each architecture
echo ""
echo "Step 3: Building images for each architecture..."
for ARCH in "${ARCHS[@]}"; do
    echo "Building for $ARCH..."
    oci-builder build \
      --template "$WORK_DIR/package.yaml" \
      --arch "$ARCH" \
      --tag "${APP_NAME}:${VERSION}-${ARCH}" \
      --multi-stage true \
      --sbom true \
      --sbom-format cyclonedx \
      --sign false \
      --scan true \
      --scanner trivy \
      --severity high \
      --distroless false \
      --cache true
done

# Step 4: Create multi-arch manifest
echo ""
echo "Step 4: Creating multi-arch manifest..."
MANIFEST_TAGS=()
for ARCH in "${ARCHS[@]}"; do
    MANIFEST_TAGS+=("${APP_NAME}:${VERSION}-${ARCH}")
done

oci-builder manifest \
  --image "${APP_NAME}:${VERSION}" \
  --arches "${ARCHS[@]}" \
  --push false

# Step 5: Generate SBOMs for final image
echo ""
echo "Step 5: Generating SBOMs..."
oci-builder generate-sbom \
  --image "${APP_NAME}:${VERSION}" \
  --format cyclonedx \
  --output "$WORK_DIR/sbom.cdx.json"

oci-builder generate-sbom \
  --image "${APP_NAME}:${VERSION}" \
  --format spdx \
  --output "$WORK_DIR/sbom.spdx.json"

# Step 6: Sign the multi-arch image
echo ""
echo "Step 6: Signing image (keyless)..."
oci-builder sign \
  --image "${APP_NAME}:${VERSION}" \
  --keyless true

# Step 7: Vulnerability scan
echo ""
echo "Step 7: Running vulnerability scans..."
oci-builder scan \
  --image "${APP_NAME}:${VERSION}" \
  --scanner trivy \
  --severity high \
  --format sarif \
  --output "$WORK_DIR/trivy-results.sarif"

oci-builder scan \
  --image "${APP_NAME}:${VERSION}" \
  --scanner grype \
  --severity high \
  --format json \
  --output "$WORK_DIR/grype-results.json"

# Step 8: Generate Kubernetes manifests
echo ""
echo "Step 8: Generating Kubernetes deployment manifests..."
oci-builder k8s-deploy \
  --image "${APP_NAME}:${VERSION}" \
  --output "$WORK_DIR/k8s" \
  --namespace "production" \
  --replicas 3 \
  --production true

# Step 9: Generate CRI-O and containerd configs
echo ""
echo "Step 9: Generating container runtime configs..."
oci-builder gen-crio-config \
  --output "$WORK_DIR/crio.conf" \
  --cgroup-v2 true

oci-builder gen-containerd-config \
  --output "$WORK_DIR/containerd.toml" \
  --systemd-cgroup true \
  --sandbox-image "registry.k8s.io/pause:3.9"

# Step 10: Push to GHCR (if token provided)
if [ -n "${GHCR_TOKEN:-}" ]; then
    echo ""
    echo "Step 10: Pushing to GHCR..."
    oci-builder push-ghcr \
      --image "${APP_NAME}:${VERSION}" \
      --owner "$OWNER" \
      --repo "$REPO" \
      --tags "${VERSION},latest" \
      --token "$GHCR_TOKEN"
else
    echo ""
    echo "Step 10: Skipping GHCR push (no GHCR_TOKEN provided)"
    echo "To push: export GHCR_TOKEN=your_token && $0"
fi

# Summary
echo ""
echo "========================================"
echo "Workflow Complete!"
echo "========================================"
echo ""
echo "Generated artifacts:"
echo "  - Dockerfile: $WORK_DIR/Dockerfile.multi"
echo "  - Images: ${MANIFEST_TAGS[*]}"
echo "  - Multi-arch manifest: ${APP_NAME}:${VERSION}"
echo "  - SBOMs: $WORK_DIR/sbom.cdx.json, $WORK_DIR/sbom.spdx.json"
echo "  - Scan results: $WORK_DIR/trivy-results.sarif, $WORK_DIR/grype-results.json"
echo "  - K8s manifests: $WORK_DIR/k8s/"
echo "  - CRI-O config: $WORK_DIR/crio.conf"
echo "  - containerd config: $WORK_DIR/containerd.toml"
echo ""
echo "To deploy to Kubernetes:"
echo "  kubectl apply -k $WORK_DIR/k8s/"
echo ""
echo "To run locally:"
echo "  docker run -p 8080:8080 ${APP_NAME}:${VERSION}"