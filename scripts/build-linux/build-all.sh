#!/bin/bash
# Master build script for all RUSTOS Linux packages
# Builds packages in dependency order

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Package build order (respecting dependencies)
PACKAGES=(
    "musl"
    "busybox"
    "linux"
    "kmod"
    "openssl"
    "grub"
    "efibootmgr"
    "dhcpcd"
    "xbps"
    "runit"
    "glibc"
)

# Colors
GREEN='\033[0;32m'
RED='\033[0;31m'
YELLOW='\033[1;33m'
NC='\033[0m'

log_info() {
    echo -e "${GREEN}[INFO]${NC} $*"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $*"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $*"
}

# Check if running as root (needed for chroot)
if [[ $EUID -ne 0 ]]; then
    log_error "This script must be run as root (for chroot operations)"
    exit 1
fi

# Make all build scripts executable
chmod +x "${SCRIPT_DIR}"/build-*.sh

# Build each package
FAILED=()
for pkg in "${PACKAGES[@]}"; do
    script="${SCRIPT_DIR}/build-${pkg}.sh"
    if [[ -f "${script}" ]]; then
        log_info "Building ${pkg}..."
        if "${script}"; then
            log_info "Successfully built ${pkg}"
        else
            log_error "Failed to build ${pkg}"
            FAILED+=("${pkg}")
        fi
    else
        log_warn "Build script for ${pkg} not found, skipping"
    fi
done

# Summary
echo ""
echo "========================================"
echo "Build Summary"
echo "========================================"
for pkg in "${PACKAGES[@]}"; do
    if [[ " ${FAILED[@]} " =~ " ${pkg} " ]]; then
        echo -e "${pkg}: ${RED}FAILED${NC}"
    else
        echo -e "${pkg}: ${GREEN}SUCCESS${NC}"
    fi
done

if [[ ${#FAILED[@]} -gt 0 ]]; then
    log_error "${#FAILED[@]} package(s) failed to build"
    exit 1
else
    log_info "All packages built successfully!"
    exit 0
fi