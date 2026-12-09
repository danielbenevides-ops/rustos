#!/bin/bash
# RUSTOS Container Integration Setup Script
# Sets up all container components with runit supervision

set -euo pipefail

RUSTOS_ROOT="${RUSTOS_ROOT:-/opt/rustos}"
CONTAINERS_DIR="${RUSTOS_ROOT}/containers"
RUNIT_SV_DIR="${RUSTOS_ROOT}/runit/sv"
RUNIT_SERVICE_DIR="${RUSTOS_ROOT}/runit/service"

log() {
    echo "[$(date '+%Y-%m-%d %H:%M:%S')] $*"
}

error() {
    log "ERROR: $*" >&2
    exit 1
}

# Check if running as root (needed for some setup)
check_root() {
    if [[ $EUID -ne 0 ]]; then
        error "This script must be run as root for initial setup"
    fi
}

# Setup kernel modules and sysctl
setup_kernel() {
    log "Setting up kernel modules and sysctl..."

    # Load required modules
    for module in overlay br_netfilter vxlan nf_conntrack nf_nat; do
        modprobe "$module" 2>/dev/null || log "Warning: Failed to load $module"
    done

    # Configure sysctl
    cat > /etc/sysctl.d/99-rustos-containers.conf <<'EOF'
# RUSTOS Container Network Settings
net.ipv4.ip_forward = 1
net.ipv6.conf.all.forwarding = 1
net.bridge.bridge-nf-call-iptables = 1
net.bridge.bridge-nf-call-ip6tables = 1
net.ipv4.conf.all.rp_filter = 0
net.ipv4.conf.default.rp_filter = 0

# User namespaces
user.max_user_namespaces = 10000
kernel.unprivileged_userns_clone = 1

# Cgroup
kernel.cgroup_memory = 1
kernel.cgroup_memory_nodes = 1
EOF

    sysctl --system 2>/dev/null || log "Warning: sysctl reload failed"
}

# Setup subuid/subgid for rootless
setup_subuid_subgid() {
    log "Setting up subuid/subgid..."

    local uid=1000
    local gid=1000

    # Add subuid entry
    if ! grep -q "^${uid}:" /etc/subuid 2>/dev/null; then
        echo "${uid}:100000:65536" >> /etc/subuid
        log "Added subuid entry for UID ${uid}"
    fi

    # Add subgid entry
    if ! grep -q "^${gid}:" /etc/subgid 2>/dev/null; then
        echo "${gid}:100000:65536" >> /etc/subgid
        log "Added subgid entry for GID ${gid}"
    fi
}

# Setup CNI configuration
setup_cni() {
    log "Setting up CNI configuration..."

    mkdir -p /etc/cni/net.d /opt/cni/bin

    # Create default network config
    cat > /etc/cni/net.d/podman.conflist <<'EOF'
{
  "cniVersion": "0.4.0",
  "name": "podman",
  "plugins": [
    {
      "type": "bridge",
      "bridge": "cni0",
      "isGateway": true,
      "ipMasq": true,
      "ipam": {
        "type": "host-local",
        "subnet": "10.88.0.0/16",
        "routes": [
          { "dst": "0.0.0.0/0" }
        ]
      }
    },
    {
      "type": "portmap",
      "capabilities": { "portMappings": true }
    },
    {
      "type": "firewall"
    },
    {
      "type": "tuning"
    }
  ]
}
EOF

    # Create loopback config
    cat > /etc/cni/net.d/99-loopback.conf <<'EOF'
{
  "cniVersion": "0.4.0",
  "name": "lo",
  "type": "loopback"
}
EOF
}

# Setup container storage
setup_storage() {
    log "Setting up container storage..."

    mkdir -p /home/user/.local/share/containers/storage
    mkdir -p /run/user/1000/containers/storage
    mkdir -p /home/user/.local/share/containers/storage/overlay
    mkdir -p /home/user/.local/share/containers/storage/overlay-containers
    mkdir -p /home/user/.local/share/containers/storage/overlay-images

    chown -R 1000:1000 /home/user/.local/share/containers /run/user/1000/containers
}

# Setup container registries
setup_registries() {
    log "Setting up container registries..."

    mkdir -p /etc/containers

    cat > /etc/containers/registries.conf <<'EOF'
# RUSTOS Container Registries Configuration

unqualified-search-registries = ["docker.io", "ghcr.io", "quay.io", "registry.rustos.local"]

[[registry]]
prefix = "docker.io"
location = "docker.io"

[[registry]]
prefix = "ghcr.io"
location = "ghcr.io"

[[registry]]
prefix = "quay.io"
location = "quay.io"

[[registry]]
prefix = "registry.rustos.local"
location = "registry.rustos.local"
insecure = true
EOF

    cat > /etc/containers/policy.json <<'EOF'
{
    "default": [
        {
            "type": "insecureAcceptAnything"
        }
    ],
    "transports": {
        "docker-daemon": {
            "": [{"type": "insecureAcceptAnything"}]
        },
        "docker": {
            "registry.rustos.local": [{"type": "insecureAcceptAnything"}]
        }
    }
}
EOF
}

# Setup storage.conf
setup_storage_conf() {
    log "Setting up storage.conf..."

    cat > /etc/containers/storage.conf <<'EOF'
[storage]
driver = "overlay"
graphroot = "/home/user/.local/share/containers/storage"
runroot = "/run/user/1000/containers/storage"

[storage.options.overlay]
mount_program = "/usr/bin/fuse-overlayfs"
mountopt = "nodev,metacopy=on"
EOF
}

# Install runit services
install_runit_services() {
    log "Installing runit services..."

    local services=(
        "network"
        "storage"
        "containerd"
        "crun"
        "youki"
        "podman"
        "crio"
        "registry"
        "buildah"
        "wasmtime"
    )

    for service in "${services[@]}"; do
        local src="${CONTAINERS_DIR}/runit-services/${service}"
        local dst="${RUNIT_SV_DIR}/rustos-${service}"

        if [[ -d "${src}" ]]; then
            mkdir -p "${dst}"
            cp -r "${src}"/* "${dst}/"

            # Make scripts executable
            chmod +x "${dst}/run"
            chmod +x "${dst}/finish"
            chmod +x "${dst}/log/run"

            # Enable service
            ln -sf "${dst}" "${RUNIT_SERVICE_DIR}/rustos-${service}"
            log "Installed runit service: rustos-${service}"
        else
            log "Warning: Service directory not found: ${src}"
        fi
    done
}

# Generate quadlet files (for systemd compatibility)
generate_quadlet_files() {
    log "Generating quadlet files..."

    local quadlet_dir="/etc/containers/systemd"
    mkdir -p "${quadlet_dir}"

    for quadlet in "${CONTAINERS_DIR}/quadlet"/*.service; do
        if [[ -f "${quadlet}" ]]; then
            cp "${quadlet}" "${quadlet_dir}/"
            log "Installed quadlet: $(basename "${quadlet}")"
        fi
    done
}

# Setup container images
setup_images() {
    log "Setting up base container images..."

    # Pull distroless base image
    if command -v podman &>/dev/null; then
        podman pull rustos/distroless-musl-busybox:latest 2>/dev/null || log "Warning: Failed to pull distroless image"
    fi
}

# Main setup
main() {
    log "Starting RUSTOS Container Integration Setup"

    check_root
    setup_kernel
    setup_subuid_subgid
    setup_cni
    setup_storage
    setup_registries
    setup_storage_conf
    install_runit_services
    generate_quadlet_files
    setup_images

    log "RUSTOS Container Integration Setup Complete!"
    log ""
    log "Services installed:"
    log "  - rustos-network"
    log "  - rustos-storage"
    log "  - rustos-containerd"
    log "  - rustos-crun"
    log "  - rustos-youki"
    log "  - rustos-podman"
    log "  - rustos-crio"
    log "  - rustos-registry"
    log "  - rustos-buildah"
    log "  - rustos-wasmtime"
    log ""
    log "Start services with: sv up rustos-*"
    log "Check status with: sv status rustos-*"
}

main "$@"