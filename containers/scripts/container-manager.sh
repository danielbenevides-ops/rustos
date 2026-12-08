#!/bin/bash
# Container Infrastructure Manager for rustos
# Manages all container services under runit supervision

set -euo pipefail

RUNIT_SVDIR="${RUNIT_SVDIR:-/etc/runit/sv}"
CONTAINER_SVDIR="${CONTAINER_SVDIR:-/etc/runit/sv/containers}"
SERVICE_DIR="$(dirname "$0")/../runit-services"

SERVICES=(
    "fuse-overlayfs"
    "containerd"
    "podman"
    "podman-docker"
    "crio"
    "registry"
    "buildah"
    "wasmtime"
)

usage() {
    cat <<EOF
Usage: $0 <command> [service...]

Commands:
  start [services...]     Start container services
  stop [services...]      Stop container services
  restart [services...]   Restart container services
  status [services...]    Show service status
  enable [services...]    Enable services (link to runit)
  disable [services...]   Disable services (unlink from runit)
  logs <service>          Show service logs
  setup                   Initial setup (create dirs, configs, links)
  health                  Check health of all services

Services: ${SERVICES[*]}
          all (default)

Examples:
  $0 setup
  $0 start
  $0 start containerd podman
  $0 status all
  $0 logs containerd
EOF
}

log() {
    echo "[$(date '+%Y-%m-%d %H:%M:%S')] $*"
}

error() {
    log "ERROR: $*" >&2
    exit 1
}

check_root() {
    if [[ $EUID -ne 0 ]]; then
        error "This script must be run as root (for runit service management)"
    fi
}

setup_directories() {
    log "Setting up container directories..."
    
    # Runtime directories
    mkdir -p /run/user/1000/{containerd,podman,crio,buildah,wasmtime}
    mkdir -p /run/user/1000/containers
    
    # Storage directories
    mkdir -p /home/user/.local/share/{containerd,containers,crio,buildah,wasmtime}
    mkdir -p /home/user/.config/containers
    
    # Registry directories
    mkdir -p /var/lib/registry
    mkdir -p /etc/registry/{certs,keys}
    
    # Config directories
    mkdir -p /etc/{containerd,crio,containers,wasmtime,crun,youki}
    mkdir -p /etc/cni/net.d
    mkdir -p /usr/libexec/cni
    
    # CNI plugins directory
    mkdir -p /opt/cni/bin
    
    log "Directories created"
}

setup_configs() {
    log "Setting up configuration files..."
    
    # Copy configs to system locations
    cp -f /home/user/rustos/containers/config/containerd.toml /etc/containerd/config.toml
    cp -f /home/user/rustos/containers/config/podman-containers.conf /etc/containers/containers.conf
    cp -f /home/user/rustos/containers/crio/crio.conf /etc/crio/crio.conf
    cp -f /home/user/rustos/containers/registry/config.yml /etc/registry/config.yml
    cp -f /home/user/rustos/containers/wasm/wasmtime-config.toml /etc/wasmtime/config.toml
    cp -f /home/user/rustos/containers/runtimes/runtimes.conf /etc/containers/runtimes.conf
    
    # Create storage.conf
    cat > /etc/containers/storage.conf <<'STORAGE'
[storage]
driver = "overlay"
graphroot = "/home/user/.local/share/containers/storage"
runroot = "/run/user/1000/containers"

[storage.options.overlay]
mount_program = "/usr/bin/fuse-overlayfs"
mountopt = "nodev,metacopy=on"
STORAGE
    
    # Create registries.conf
    cat > /etc/containers/registries.conf <<'REGISTRIES'
[registries.search]
registries = ["docker.io", "ghcr.io", "quay.io", "registry.rustos.local"]

[registries.insecure]
registries = ["registry.rustos.local"]

[registries.block]
registries = []
REGISTRIES
    
    # Create policy.json for signature verification
    cat > /etc/containers/policy.json <<'POLICY'
{
  "default": [
    {
      "type": "insecureAcceptAnything"
    }
  ],
  "transports": {
    "docker": {
      "registry.rustos.local": [
        {
          "type": "signedBy",
          "keyType": "GPGKeys",
          "keyPath": "/etc/containers/keys/"
        }
      ]
    }
  }
}
POLICY
    
    # Create seccomp profile
    cat > /etc/containers/seccomp.json <<'SECCOMP'
{
  "defaultAction": "SCMP_ACT_ALLOW",
  "architectures": ["SCMP_ARCH_X86_64", "SCMP_ARCH_AARCH64"],
  "syscalls": [
    {
      "names": ["clone", "fork", "vfork"],
      "action": "SCMP_ACT_ALLOW"
    }
  ]
}
SECCOMP
    
    cp /etc/containers/seccomp.json /etc/crun/seccomp.json
    cp /etc/containers/seccomp.json /etc/youki/seccomp.json
    cp /etc/containers/seccomp.json /etc/crio/seccomp.json
    
    log "Configuration files created"
}

setup_runit_services() {
    log "Setting up runit services..."
    
    mkdir -p "${CONTAINER_SVDIR}"
    
    for service in "${SERVICES[@]}"; do
        local src="${SERVICE_DIR}/${service}.run"
        local dst="${CONTAINER_SVDIR}/${service}"
        
        if [[ -f "${src}" ]]; then
            mkdir -p "${dst}"
            cp "${src}" "${dst}/run"
            chmod +x "${dst}/run"
            
            # Create log service
            mkdir -p "${dst}/log"
            cat > "${dst}/log/run" <<'LOGRUN'
#!/bin/sh
exec svlogd -tt ./main
LOGRUN
            chmod +x "${dst}/log/run"
            mkdir -p "${dst}/log/main"
            
            log "  Created service: ${service}"
        else
            log "  Warning: ${src} not found"
        fi
    done
    
    log "Runit services created in ${CONTAINER_SVDIR}"
}

enable_services() {
    local services=("$@")
    
    if [[ ${#services[@]} -eq 0 ]]; then
        services=("${SERVICES[@]}")
    fi
    
    for service in "${services[@]}"; do
        if [[ "${service}" == "all" ]]; then
            services=("${SERVICES[@]}")
            break
        fi
    done
    
    for service in "${services[@]}"; do
        local src="${CONTAINER_SVDIR}/${service}"
        local dst="/etc/runit/runsvdir/default/${service}"
        
        if [[ -d "${src}" ]]; then
            ln -sfn "${src}" "${dst}"
            log "Enabled: ${service}"
        else
            log "Warning: Service ${service} not found"
        fi
    done
}

disable_services() {
    local services=("$@")
    
    if [[ ${#services[@]} -eq 0 ]]; then
        services=("${SERVICES[@]}")
    fi
    
    for service in "${services[@]}"; do
        local dst="/etc/runit/runsvdir/default/${service}"
        
        if [[ -L "${dst}" ]]; then
            rm -f "${dst}"
            log "Disabled: ${service}"
        fi
    done
}

start_services() {
    local services=("$@")
    
    if [[ ${#services[@]} -eq 0 ]]; then
        services=("${SERVICES[@]}")
    fi
    
    for service in "${services[@]}"; do
        if [[ "${service}" == "all" ]]; then
            services=("${SERVICES[@]}")
            break
        fi
    done
    
    for service in "${services[@]}"; do
        sv start "${service}" 2>/dev/null || log "Failed to start ${service} (may not be enabled)"
    done
}

stop_services() {
    local services=("$@")
    
    if [[ ${#services[@]} -eq 0 ]]; then
        services=("${SERVICES[@]}")
    fi
    
    for service in "${services[@]}"; do
        if [[ "${service}" == "all" ]]; then
            services=("${SERVICES[@]}")
            break
        fi
    done
    
    # Stop in reverse order for dependencies
    for ((i=${#services[@]}-1; i>=0; i--)); do
        sv stop "${services[i]}" 2>/dev/null || true
    done
}

restart_services() {
    local services=("$@")
    
    if [[ ${#services[@]} -eq 0 ]]; then
        services=("${SERVICES[@]}")
    fi
    
    stop_services "${services[@]}"
    sleep 2
    start_services "${services[@]}"
}

status_services() {
    local services=("$@")
    
    if [[ ${#services[@]} -eq 0 ]]; then
        services=("${SERVICES[@]}")
    fi
    
    for service in "${services[@]}"; do
        if [[ "${service}" == "all" ]]; then
            services=("${SERVICES[@]}")
            break
        fi
    done
    
    printf "%-20s %-10s %s\n" "SERVICE" "STATUS" "PID"
    printf "%-20s %-10s %s\n" "------" "------" "---"
    
    for service in "${services[@]}"; do
        local status=$(sv status "${service}" 2>/dev/null || echo "down")
        local pid=""
        
        if [[ "${status}" == *"run"* ]]; then
            pid=$(sv status "${service}" | grep -oP '(?<=pid )\d+' || echo "")
            printf "%-20s %-10s %s\n" "${service}" "running" "${pid}"
        else
            printf "%-20s %-10s %s\n" "${service}" "stopped" "-"
        fi
    done
}

show_logs() {
    local service="$1"
    
    if [[ -z "${service}" ]]; then
        error "Service name required for logs command"
    fi
    
    sv log "${service}"
}

health_check() {
    log "Performing health checks..."
    
    # Check fuse-overlayfs
    if [[ -S /run/user/1000/fuse-overlayfs.sock ]]; then
        log "✓ fuse-overlayfs socket exists"
    else
        log "✗ fuse-overlayfs socket missing"
    fi
    
    # Check containerd
    if [[ -S /run/user/1000/containerd/containerd.sock ]]; then
        log "✓ containerd socket exists"
        ctr --address /run/user/1000/containerd/containerd.sock version 2>/dev/null && log "  containerd responsive" || log "  containerd not responsive"
    else
        log "✗ containerd socket missing"
    fi
    
    # Check podman
    if [[ -S /run/user/1000/podman/podman.sock ]]; then
        log "✓ podman socket exists"
        podman --url unix:///run/user/1000/podman/podman.sock version 2>/dev/null && log "  podman responsive" || log "  podman not responsive"
    else
        log "✗ podman socket missing"
    fi
    
    # Check crio
    if [[ -S /run/user/1000/crio/crio.sock ]]; then
        log "✓ crio socket exists"
        crictl --runtime-endpoint unix:///run/user/1000/crio/crio.sock version 2>/dev/null && log "  crio responsive" || log "  crio not responsive"
    else
        log "✗ crio socket missing"
    fi
    
    # Check registry
    if curl -sf http://localhost:5000/v2/ 2>/dev/null | grep -q "{}"; then
        log "✓ registry responsive"
    else
        log "✗ registry not responsive"
    fi
    
    # Check runtimes
    for runtime in crun youki runc wasmtime; do
        if command -v "${runtime}" &>/dev/null; then
            log "✓ ${runtime} available"
        else
            log "✗ ${runtime} not found"
        fi
    done
    
    # Check xbps-src
    if [[ -f /home/user/void-packages/xbps-src ]]; then
        log "✓ xbps-src available"
    else
        log "✗ xbps-src not found"
    fi
    
    # Check buildah
    if command -v buildah &>/dev/null; then
        log "✓ buildah available"
    else
        log "✗ buildah not found"
    fi
    
    # Check cosign
    if command -v cosign &>/dev/null; then
        log "✓ cosign available"
    else
        log "✗ cosign not found"
    fi
}

main() {
    if [[ $# -lt 1 ]]; then
        usage
        exit 1
    fi
    
    local command="$1"
    shift
    
    case "${command}" in
        setup)
            check_root
            setup_directories
            setup_configs
            setup_runit_services
            log "Setup complete. Run '$0 enable all' to enable services."
            ;;
        enable)
            check_root
            enable_services "$@"
            ;;
        disable)
            check_root
            disable_services "$@"
            ;;
        start)
            check_root
            start_services "$@"
            ;;
        stop)
            check_root
            stop_services "$@"
            ;;
        restart)
            check_root
            restart_services "$@"
            ;;
        status)
            status_services "$@"
            ;;
        logs)
            show_logs "$@"
            ;;
        health)
            health_check
            ;;
        *)
            error "Unknown command: ${command}"
            ;;
    esac
}

main "$@"