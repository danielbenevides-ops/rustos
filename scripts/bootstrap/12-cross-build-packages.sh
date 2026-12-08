#!/bin/bash
# Step 12: Cross-Build All 17 Base Packages
# Cross-compiles the base system packages for ARM64 and RISC-V64

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

# Configuration
# The 17 base packages from xbps-src
BASE_PACKAGES=(
    "base-files"
    "base-system"
    "bash"
    "busybox"
    "coreutils"
    "dhcpcd"
    "efibootmgr"
    "glibc"
    "grub"
    "initramfs"
    "kmod"
    "linux"
    "linux-firmware"
    "musl"
    "openssl"
    "runit"
    "xbps"
)

TARGETS=("aarch64-musl" "aarch64-glibc" "riscv64-musl" "riscv64-glibc")
XBPS_SRC_DIR="${XBPS_SRC_DIR:-${HOME}/void-packages}"
XBPS_WRAPPER="${SCRIPT_DIR}/../xbps-wrappers/xbps-src-cross"
REPO_DIR="${DIST_DIR}/repo"
MAKE_JOBS="${MAKE_JOBS:-$(nproc)}"

log "Cross-building ${#BASE_PACKAGES[@]} base packages for: ${TARGETS[*]}"

# Install dependencies
install_deps() {
    log "Installing build dependencies..."
    if command -v apt-get &>/dev/null; then
        apt-get update
        apt-get install -y \
            xbps \
            git wget curl \
            build-essential
    elif command -v dnf &>/dev/null; then
        dnf install -y \
            xbps \
            git wget curl \
            gcc gcc-c++ make
    elif command -v pacman &>/dev/null; then
        pacman -Sy --noconfirm \
            xbps \
            git wget curl \
            base-devel
    else
        warn "Unknown package manager"
    fi
}

# Setup void-packages repository
setup_void_packages() {
    log "Setting up void-packages repository..."
    
    if [[ ! -d "${XBPS_SRC_DIR}" ]]; then
        git clone https://github.com/void-linux/void-packages.git "${XBPS_SRC_DIR}"
        cd "${XBPS_SRC_DIR}"
        ./xbps-src binary-bootstrap 2>&1 | tee "${LOG_DIR}/void-packages-bootstrap.log"
    else
        log "void-packages already exists, updating..."
        cd "${XBPS_SRC_DIR}"
        git pull
    fi
    
    # Copy our custom templates if they exist
    local custom_templates="${ROOT_DIR}/xbps-src/srcpkgs"
    if [[ -d "${custom_templates}" ]]; then
        log "Copying custom templates..."
        cp -r "${custom_templates}"/* "${XBPS_SRC_DIR}/srcpkgs/" 2>/dev/null || true
    fi
}

# Build package for target
build_package() {
    local target="$1"
    local package="$2"
    local arch="${target%-*}"
    local libc="${target##*-}"
    
    log "Building ${package} for ${target}"
    
    if [[ ! -x "${XBPS_WRAPPER}" ]]; then
        error "xbps-src-cross wrapper not found: ${XBPS_WRAPPER}"
        error "Run 05-xbps-cross.sh first"
        return 1
    fi
    
    # Build with cross wrapper
    "${XBPS_WRAPPER}" "${target}" pkg "${package}" 2>&1 | tee "${LOG_DIR}/build-${target}-${package}.log"
    
    # Check if package was built
    local pkg_pattern="${REPO_DIR}/${target}/base/${package}-*.xbps"
    if ls ${pkg_pattern} 1>/dev/null 2>&1; then
        success "${package} built for ${target}"
        ls -lh ${pkg_pattern}
    else
        warn "${package} may not have been built for ${target} (check logs)"
    fi
}

# Build all packages for a target
build_target_packages() {
    local target="$1"
    
    log "=== Building packages for ${target} ==="
    
    local failed=()
    
    for package in "${BASE_PACKAGES[@]}"; do
        if ! build_package "${target}" "${package}"; then
            failed+=("${package}")
        fi
    done
    
    if [[ ${#failed[@]} -eq 0 ]]; then
        success "All packages built for ${target}"
    else
        warn "Failed packages for ${target}: ${failed[*]}"
    fi
}

# Bootstrap base system for target
bootstrap_target() {
    local target="$1"
    
    log "Bootstrapping base system for ${target}"
    
    "${XBPS_WRAPPER}" "${target}" bootstrap 2>&1 | tee "${LOG_DIR}/bootstrap-${target}.log"
    
    success "Base system bootstrapped for ${target}"
}

# Build kernel package for target
build_kernel_package() {
    local target="$1"
    local arch="${target%-*}"
    
    log "Building linux kernel package for ${target}"
    
    # Use custom kernel template if available
    local kernel_template="${XBPS_SRC_DIR}/srcpkgs/linux/template"
    if [[ -f "${kernel_template}" ]]; then
        # Modify template for cross-compilation
        sed -i "s/^archs=.*/archs=\"${arch}\"/" "${kernel_template}"
    fi
    
    "${XBPS_WRAPPER}" "${target}" pkg linux 2>&1 | tee "${LOG_DIR}/build-${target}-linux.log"
}

# Build bootloader packages
build_bootloader_packages() {
    local target="$1"
    local arch="${target%-*}"
    
    log "Building bootloader packages for ${target}"
    
    case "${arch}" in
        aarch64)
            "${XBPS_WRAPPER}" "${target}" pkg grub 2>&1 | tee "${LOG_DIR}/build-${target}-grub.log"
            "${XBPS_WRAPPER}" "${target}" pkg u-boot 2>&1 | tee "${LOG_DIR}/build-${target}-uboot.log"
            ;;
        riscv64)
            "${XBPS_WRAPPER}" "${target}" pkg grub 2>&1 | tee "${LOG_DIR}/build-${target}-grub.log"
            "${XBPS_WRAPPER}" "${target}" pkg u-boot 2>&1 | tee "${LOG_DIR}/build-${target}-uboot.log"
            "${XBPS_WRAPPER}" "${target}" pkg opensbi 2>&1 | tee "${LOG_DIR}/build-${target}-opensbi.log"
            ;;
    esac
}

# Build firmware packages
build_firmware_packages() {
    local target="$1"
    
    log "Building firmware packages for ${target}"
    
    "${XBPS_WRAPPER}" "${target}" pkg linux-firmware 2>&1 | tee "${LOG_DIR}/build-${target}-linux-firmware.log"
}

# Create repository index after builds
update_repository_index() {
    log "Updating repository indexes..."
    
    for target in "${TARGETS[@]}"; do
        for repo in base nonfree multilib; do
            local repo_dir="${REPO_DIR}/${target}/${repo}"
            if [[ -d "${repo_dir}" ]]; then
                cd "${repo_dir}"
                if command -v xbps-rindex &>/dev/null; then
                    xbps-rindex -a . 2>/dev/null || true
                fi
            fi
        done
    done
    
    success "Repository indexes updated"
}

# Generate build report
generate_report() {
    local report_file="${LOG_DIR}/cross-build-report.txt"
    
    log "Generating build report..."
    
    cat > "${report_file}" <<EOF
rustos Cross-Build Report
=========================
Date: $(date)
Targets: ${TARGETS[*]}
Packages: ${BASE_PACKAGES[*]}

Build Results:
EOF
    
    for target in "${TARGETS[@]}"; do
        echo "" >> "${report_file}"
        echo "Target: ${target}" >> "${report_file}"
        echo "----------------------------------------" >> "${report_file}"
        
        for package in "${BASE_PACKAGES[@]}"; do
            local pkg_file=$(ls -1 "${REPO_DIR}/${target}/base/${package}-"*.xbps 2>/dev/null | head -1)
            if [[ -n "${pkg_file}" ]]; then
                local size=$(stat -c%s "${pkg_file}")
                echo "  ✓ ${package} ($(numfmt --to=iec ${size}))" >> "${report_file}"
            else
                echo "  ✗ ${package} (NOT BUILT)" >> "${report_file}"
            fi
        done
    done
    
    cat "${report_file}"
    success "Build report saved to ${report_file}"
}

# Main
main() {
    install_deps
    setup_void_packages
    
    # Bootstrap each target first
    for target in "${TARGETS[@]}"; do
        bootstrap_target "${target}"
    done
    
    # Build packages for each target
    for target in "${TARGETS[@]}"; do
        build_target_packages "${target}"
        build_kernel_package "${target}"
        build_bootloader_packages "${target}"
        build_firmware_packages "${target}"
    done
    
    update_repository_index
    generate_report
    
    success "Cross-build of all base packages completed!"
    log "Packages in: ${REPO_DIR}"
    log "Logs in: ${LOG_DIR}"
}

main "$@"