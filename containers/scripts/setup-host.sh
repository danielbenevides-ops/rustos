#!/bin/bash
# Host System Setup for rustos Container Integration
# Configures kernel, user namespaces, and prerequisites for rootless containers

set -euo pipefail

USER_NAME="${SUDO_USER:-$(logname)}"
USER_UID=$(id -u "${USER_NAME}")
USER_GID=$(id -g "${USER_NAME}")

log() {
    echo "[$(date '+%Y-%m-%d %H:%M:%S')] $*"
}

error() {
    log "ERROR: $*" >&2
    exit 1
}

check_root() {
    if [[ $EUID -ne 0 ]]; then
        error "This script must be run as root"
    fi
}

setup_kernel_params() {
    log "Configuring kernel parameters for rootless containers..."
    
    cat > /etc/sysctl.d/99-containers.conf <<'SYSCTL'
# User namespace support
user.max_user_namespaces = 28633
kernel.unprivileged_userns_clone = 1

# Network settings
net.ipv4.ip_forward = 1
net.ipv6.conf.all.forwarding = 1
net.bridge.bridge-nf-call-iptables = 1
net.bridge.bridge-nf-call-ip6tables = 1

# Container limits
fs.inotify.max_user_instances = 8192
fs.inotify.max_user_watches = 524288
fs.file-max = 1048576

# Memory management
vm.max_map_count = 262144
vm.overcommit_memory = 1
SYSCTL
    
    sysctl --system || log "Warning: Some sysctl parameters may not apply"
}

setup_subuid_subgid() {
    log "Configuring user namespace mappings..."
    
    # Add subuid mapping
    if ! grep -q "^${USER_NAME}:" /etc/subuid 2>/dev/null; then
        echo "${USER_NAME}:100000:65536" >> /etc/subuid
        log "Added subuid mapping for ${USER_NAME}"
    else
        log "subuid mapping already exists for ${USER_NAME}"
    fi
    
    # Add subgid mapping
    if ! grep -q "^${USER_NAME}:" /etc/subgid 2>/dev/null; then
        echo "${USER_NAME}:100000:65536" >> /etc/subgid
        log "Added subgid mapping for ${USER_NAME}"
    else
        log "subgid mapping already exists for ${USER_NAME}"
    fi
}

setup_fuse() {
    log "Configuring FUSE for fuse-overlayfs..."
    
    # Enable user_allow_other
    if ! grep -q "^user_allow_other" /etc/fuse.conf 2>/dev/null; then
        echo "user_allow_other" >> /etc/fuse.conf
        log "Enabled user_allow_other in /etc/fuse.conf"
    fi
    
    # Load fuse module
    modprobe fuse || log "Warning: Could not load fuse module"
    
    # Ensure fuse group exists and user is member
    groupadd -f fuse
    usermod -a -G fuse "${USER_NAME}"
}

setup_cgroups() {
    log "Configuring cgroups v2..."
    
    # Check if cgroups v2 is mounted
    if ! mountpoint -q /sys/fs/cgroup; then
        log "Warning: cgroups v2 not mounted at /sys/fs/cgroup"
    fi
    
    # Enable delegation for user
    mkdir -p /etc/systemd/system/user@.service.d/
    cat > /etc/systemd/system/user@.service.d/delegate.conf <<'DELEGATE'
[Service]
Delegate=cpu cpuset io memory pids
DELEGATE
    
    # For runit systems, ensure cgroup hierarchy exists
    mkdir -p /sys/fs/cgroup/user.slice/user-${USER_UID}.slice
    chown -R "${USER_UID}:${USER_GID}" /sys/fs/cgroup/user.slice/user-${USER_UID}.slice
}

setup_xdg_runtime() {
    log "Configuring XDG_RUNTIME_DIR..."
    
    # Ensure pam_systemd or equivalent creates XDG_RUNTIME_DIR
    # For runit, we'll create it manually in the service
    mkdir -p /run/user/${USER_UID}
    chown "${USER_UID}:${USER_GID}" /run/user/${USER_UID}
    chmod 700 /run/user/${USER_UID}
}

setup_podman_registries() {
    log "Setting up Podman registries configuration..."
    
    mkdir -p /etc/containers/registries.conf.d
    
    cat > /etc/containers/registries.conf.d/00-rustos.conf <<'REGISTRIES'
[registries.search]
registries = ["docker.io", "ghcr.io", "quay.io", "registry.rustos.local"]

[registries.insecure]
registries = ["registry.rustos.local"]

[registries.block]
registries = []
REGISTRIES
}

setup_network() {
    log "Setting up CNI network configuration..."
    
    mkdir -p /etc/cni/net.d
    
    # Copy podman network config
    cp /home/user/rustos/containers/config/10-podman.conflist /etc/cni/net.d/ 2>/dev/null || true
    
    # Ensure CNI plugins are available
    mkdir -p /opt/cni/bin
    mkdir -p /usr/libexec/cni
}

setup_runit() {
    log "Setting up runit service directories..."
    
    mkdir -p /etc/runit/sv
    mkdir -p /etc/runit/runsvdir/default
    
    # Ensure runit is running
    if ! pgrep -x runsvdir >/dev/null; then
        log "Warning: runsvdir not running. Start runit to manage services."
    fi
}

install_dependencies() {
    log "Installing required packages (Void Linux xbps)..."
    
    # This assumes Void Linux - adjust for other distributions
    if command -v xbps-install &>/dev/null; then
        xbps-install -Sy \
            podman \
            containerd \
            crio \
            buildah \
            crun \
            youki \
            runc \
            fuse-overlayfs \
            slirp4netns \
            conmon \
            cni-plugins \
            container-network-stack \
            runit \
            xbps-src \
            cosign \
            wasmtime \
            || log "Warning: Some packages may not be available"
    else
        log "xbps-install not found. Please install dependencies manually for your distribution."
    fi
}

create_xbps_src() {
    log "Setting up xbps-src for package building..."
    
    if [[ ! -d /home/user/void-packages ]]; then
        sudo -u "${USER_NAME}" git clone https://github.com/void-linux/void-packages.git /home/user/void-packages
        cd /home/user/void-packages
        sudo -u "${USER_NAME}" ./xbps-src binary-bootstrap
        log "xbps-src bootstrapped"
    else
        log "xbps-src already exists"
    fi
}

generate_registry_certs() {
    log "Generating self-signed certificates for registry..."
    
    mkdir -p /etc/registry/certs
    
    if [[ ! -f /etc/registry/certs/registry.crt ]]; then
        openssl req -x509 -newkey rsa:4096 -keyout /etc/registry/certs/registry.key \
            -out /etc/registry/certs/registry.crt -days 365 -nodes \
            -subj "/CN=registry.rustos.local" \
            -addext "subjectAltName=DNS:registry.rustos.local,DNS:localhost,IP:127.0.0.1"
        
        chmod 644 /etc/registry/certs/registry.crt
        chmod 600 /etc/registry/certs/registry.key
        
        log "Registry certificates generated"
    else
        log "Registry certificates already exist"
    fi
    
    # Create CA bundle for trust
    cp /etc/registry/certs/registry.crt /etc/registry/certs/ca.crt
}

setup_cosign() {
    log "Setting up cosign for image signing..."
    
    sudo -u "${USER_NAME}" mkdir -p /home/user/.sigstore
    
    # Install cosign if not present
    if ! command -v cosign &>/dev/null; then
        local arch=$(uname -m)
        case ${arch} in
            x86_64) arch="amd64" ;;
            aarch64) arch="arm64" ;;
        esac
        curl -sSL "https://github.com/sigstore/cosign/releases/latest/download/cosign-linux-${arch}" \
            -o /usr/local/bin/cosign
        chmod +x /usr/local/bin/cosign
        log "cosign installed"
    fi
}

verify_setup() {
    log "Verifying setup..."
    
    local issues=0
    
    # Check kernel params
    if [[ $(cat /proc/sys/user/max_user_namespaces) -lt 28633 ]]; then
        log "Warning: user.max_user_namespaces may be too low"
        ((issues++))
    fi
    
    if [[ $(cat /proc/sys/kernel/unprivileged_userns_clone) -ne 1 ]]; then
        log "Warning: kernel.unprivileged_userns_clone not enabled"
        ((issues++))
    fi
    
    # Check subuid/subgid
    if ! grep -q "^${USER_NAME}:" /etc/subuid; then
        log "Error: subuid mapping missing for ${USER_NAME}"
        ((issues++))
    fi
    
    if ! grep -q "^${USER_NAME}:" /etc/subgid; then
        log "Error: subgid mapping missing for ${USER_NAME}"
        ((issues++))
    fi
    
    # Check FUSE
    if ! grep -q "user_allow_other" /etc/fuse.conf; then
        log "Warning: user_allow_other not set in /etc/fuse.conf"
        ((issues++))
    fi
    
    # Check XDG_RUNTIME_DIR
    if [[ ! -d /run/user/${USER_UID} ]]; then
        log "Warning: /run/user/${USER_UID} does not exist"
        ((issues++))
    fi
    
    # Check runtimes
    for runtime in crun youki runc wasmtime; do
        if ! command -v ${runtime} &>/dev/null; then
            log "Warning: ${runtime} not installed"
            ((issues++))
        fi
    done
    
    # Check tools
    for tool in podman buildah containerd crio cosign; do
        if ! command -v ${tool} &>/dev/null; then
            log "Warning: ${tool} not installed"
            ((issues++))
        fi
    done
    
    if [[ ${issues} -eq 0 ]]; then
        log "All checks passed!"
    else
        log "Found ${issues} issue(s). Please review warnings above."
    fi
}

main() {
    check_root
    
    log "Starting host setup for rustos container integration"
    log "User: ${USER_NAME} (UID: ${USER_UID}, GID: ${USER_GID})"
    
    setup_kernel_params
    setup_subuid_subgid
    setup_fuse
    setup_cgroups
    setup_xdg_runtime
    setup_podman_registries
    setup_network
    setup_runit
    install_dependencies
    create_xbps_src
    generate_registry_certs
    setup_cosign
    
    log "Host setup complete. Verifying..."
    verify_setup
    
    log ""
    log "Next steps:"
    log "1. Log out and back in (or reboot) for group changes to take effect"
    log "2. Run: sudo /home/user/rustos/containers/scripts/container-manager.sh setup"
    log "3. Run: sudo /home/user/rustos/containers/scripts/container-manager.sh enable all"
    log "4. Run: sudo /home/user/rustos/containers/scripts/container-manager.sh start all"
}

main "$@"