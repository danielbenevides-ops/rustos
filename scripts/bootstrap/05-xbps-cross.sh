#!/bin/bash
# Step 5: xbps Cross-Compile
# Builds xbps package manager for cross-compilation and adds Rust targets

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

# Configuration
XBPS_VERSION="0.59.1"
XBPS_URL="https://github.com/void-linux/xbps/archive/refs/tags/${XBPS_VERSION}.tar.gz"

RUSTUP_TARGETS=(
    "aarch64-unknown-linux-musl"
    "aarch64-unknown-linux-gnu"
    "riscv64gc-unknown-linux-musl"
    "riscv64gc-unknown-linux-gnu"
)

DIST_DIR="${DIST_DIR}/xbps"
MAKE_JOBS="${MAKE_JOBS:-$(nproc)}"

log "Building xbps ${XBPS_VERSION} and setting up Rust targets"

# Install dependencies
install_deps() {
    log "Installing xbps build dependencies..."
    if command -v apt-get &>/dev/null; then
        apt-get update
        apt-get install -y \
            build-essential git wget curl \
            libssl-dev zlib1g-dev libarchive-dev \
            libfetch-dev libcurl4-openssl-dev \
            pkg-config ca-certificates
    elif command -v dnf &>/dev/null; then
        dnf install -y \
            gcc gcc-c++ make git wget curl \
            openssl-devel zlib-devel libarchive-devel \
            libfetch-devel libcurl-devel \
            pkgconfig ca-certificates
    elif command -v pacman &>/dev/null; then
        pacman -Sy --noconfirm \
            base-devel git wget curl \
            openssl zlib libarchive \
            libfetch curl pkgconf ca-certificates
    else
        warn "Unknown package manager, assuming dependencies are installed"
    fi
}

# Download xbps
download_xbps() {
    local src_dir="${BUILD_DIR}/src"
    mkdir -p "${src_dir}"
    cd "${src_dir}"
    
    local tarball="${XBPS_VERSION}.tar.gz"
    if [[ ! -f "${tarball}" ]]; then
        log "Downloading xbps ${XBPS_VERSION}..."
        download "${XBPS_URL}" "${tarball}"
    fi
}

# Extract xbps
extract_xbps() {
    local src_dir="${BUILD_DIR}/src"
    local work_dir="${BUILD_DIR}/work"
    mkdir -p "${work_dir}"
    
    if [[ ! -d "${work_dir}/xbps-${XBPS_VERSION}" ]]; then
        log "Extracting xbps..."
        extract "${src_dir}/${XBPS_VERSION}.tar.gz" "${work_dir}"
    fi
}

# Build xbps for host (native)
build_xbps_native() {
    local work_dir="${BUILD_DIR}/work/xbps-${XBPS_VERSION}"
    local build_dir="${BUILD_DIR}/build-xbps-native"
    local install_dir="${DIST_DIR}/native"
    
    log "Building native xbps..."
    
    mkdir -p "${build_dir}" "${install_dir}"
    cd "${work_dir}"
    
    ./configure \
        --prefix="${install_dir}" \
        --disable-static \
        2>&1 | tee "${LOG_DIR}/xbps-native-configure.log"
    
    make -j"${MAKE_JOBS}" 2>&1 | tee "${LOG_DIR}/xbps-native-build.log"
    make install 2>&1 | tee "${LOG_DIR}/xbps-native-install.log"
    
    success "Native xbps built"
}

# Build xbps cross-compiled for target
build_xbps_cross() {
    local target="$1"
    local arch="${target%-*}"
    local libc="${target##*-}"
    local work_dir="${BUILD_DIR}/work/xbps-${XBPS_VERSION}"
    local build_dir="${BUILD_DIR}/build-xbps-${target}"
    local install_dir="${DIST_DIR}/${target}"
    local cross_compile=""
    local host_triple=""
    
    # Load cross-env
    if [[ -f "${SCRIPT_DIR}/../cross-env.sh" ]]; then
        source "${SCRIPT_DIR}/../cross-env.sh"
    fi
    
    case "${target}" in
        aarch64-musl)
            cross_compile="${AARCH64_TARGET}-"
            host_triple="aarch64-linux-musl"
            ;;
        aarch64-glibc)
            cross_compile="aarch64-linux-gnu-"
            host_triple="aarch64-linux-gnu"
            ;;
        riscv64-musl)
            cross_compile="${RISCV64_TARGET}-"
            host_triple="riscv64-linux-musl"
            ;;
        riscv64-glibc)
            cross_compile="riscv64-linux-gnu-"
            host_triple="riscv64-linux-gnu"
            ;;
    esac
    
    log "Building xbps for ${target} (cross: ${cross_compile})"
    
    mkdir -p "${build_dir}" "${install_dir}"
    cd "${work_dir}"
    
    # Clean
    make distclean 2>/dev/null || true
    
    CC="${cross_compile}gcc" \
    CXX="${cross_compile}g++" \
    AR="${cross_compile}ar" \
    RANLIB="${cross_compile}ranlib" \
    STRIP="${cross_compile}strip" \
    PKG_CONFIG="${cross_compile}pkg-config" \
    ./configure \
        --host="${host_triple}" \
        --prefix=/usr \
        --disable-static \
        2>&1 | tee "${LOG_DIR}/xbps-${target}-configure.log"
    
    make -j"${MAKE_JOBS}" 2>&1 | tee "${LOG_DIR}/xbps-${target}-build.log"
    make DESTDIR="${install_dir}" install 2>&1 | tee "${LOG_DIR}/xbps-${target}-install.log"
    
    success "xbps for ${target} built"
}

# Setup Rust targets
setup_rust_targets() {
    log "Setting up Rust targets via rustup..."
    
    # Install rustup if not present
    if ! command -v rustup &>/dev/null; then
        log "Installing rustup..."
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
        source "${HOME}/.cargo/env"
    fi
    
    # Add targets
    for target in "${RUSTUP_TARGETS[@]}"; do
        log "Adding Rust target: ${target}"
        rustup target add "${target}" 2>&1 | tee "${LOG_DIR}/rustup-${target}.log" || warn "Target ${target} may already be installed"
    done
    
    # Verify
    log "Installed Rust targets:"
    rustup target list --installed | grep -E "(aarch64|riscv64)" || true
    
    success "Rust targets configured"
}

# Create xbps cross-compilation wrapper scripts
create_xbps_wrappers() {
    local wrapper_dir="${SCRIPT_DIR}/../xbps-wrappers"
    mkdir -p "${wrapper_dir}"
    
    # xbps-src wrapper for cross-compilation
    cat > "${wrapper_dir}/xbps-src-cross" <<'EOF'
#!/bin/bash
# xbps-src cross-compilation wrapper

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/../cross-env.sh" 2>/dev/null || true

XBPS_SRC="${XBPS_SRC:-${HOME}/void-packages/xbps-src}"

usage() {
    cat <<EOU
Usage: $0 <target> <command> [args...]

Targets:
  aarch64-musl    Cross-compile for aarch64 (musl)
  aarch64-glibc   Cross-compile for aarch64 (glibc)
  riscv64-musl    Cross-compile for riscv64 (musl)
  riscv64-glibc   Cross-compile for riscv64 (glibc)

Commands: Same as xbps-src (bootstrap, pkg, build, etc.)
EOU
    exit 1
}

if [[ $# -lt 2 ]]; then
    usage
fi

TARGET="$1"
shift
COMMAND="$@"

case "${TARGET}" in
    aarch64-musl)
        export XBPS_TARGET_ARCH="aarch64"
        export XBPS_CROSS_TRIPLET="aarch64-linux-musl"
        export XBPS_CROSS_CFLAGS="-O2 -pipe"
        export XBPS_CROSS_CXXFLAGS="-O2 -pipe"
        export XBPS_CROSS_LDFLAGS=""
        export CC="${AARCH64_CC}"
        export CXX="${AARCH64_CXX}"
        export AR="${AARCH64_AR}"
        export RANLIB="${AARCH64_RANLIB}"
        export STRIP="${AARCH64_STRIP}"
        export PKG_CONFIG_PATH="${AARCH64_SYSROOT}/lib/pkgconfig"
        export PKG_CONFIG_LIBDIR="${PKG_CONFIG_PATH}"
        ;;
    aarch64-glibc)
        export XBPS_TARGET_ARCH="aarch64"
        export XBPS_CROSS_TRIPLET="aarch64-linux-gnu"
        export XBPS_CROSS_CFLAGS="-O2 -pipe"
        export XBPS_CROSS_CXXFLAGS="-O2 -pipe"
        export XBPS_CROSS_LDFLAGS=""
        export CC="aarch64-linux-gnu-gcc"
        export CXX="aarch64-linux-gnu-g++"
        export AR="aarch64-linux-gnu-ar"
        export RANLIB="aarch64-linux-gnu-ranlib"
        export STRIP="aarch64-linux-gnu-strip"
        export PKG_CONFIG_PATH="/opt/cross/aarch64-linux-gnu/lib/pkgconfig"
        export PKG_CONFIG_LIBDIR="${PKG_CONFIG_PATH}"
        ;;
    riscv64-musl)
        export XBPS_TARGET_ARCH="riscv64"
        export XBPS_CROSS_TRIPLET="riscv64-linux-musl"
        export XBPS_CROSS_CFLAGS="-O2 -pipe"
        export XBPS_CROSS_CXXFLAGS="-O2 -pipe"
        export XBPS_CROSS_LDFLAGS=""
        export CC="${RISCV64_CC}"
        export CXX="${RISCV64_CXX}"
        export AR="${RISCV64_AR}"
        export RANLIB="${RISCV64_RANLIB}"
        export STRIP="${RISCV64_STRIP}"
        export PKG_CONFIG_PATH="${RISCV64_SYSROOT}/lib/pkgconfig"
        export PKG_CONFIG_LIBDIR="${PKG_CONFIG_PATH}"
        ;;
    riscv64-glibc)
        export XBPS_TARGET_ARCH="riscv64"
        export XBPS_CROSS_TRIPLET="riscv64-linux-gnu"
        export XBPS_CROSS_CFLAGS="-O2 -pipe"
        export XBPS_CROSS_CXXFLAGS="-O2 -pipe"
        export XBPS_CROSS_LDFLAGS=""
        export CC="riscv64-linux-gnu-gcc"
        export CXX="riscv64-linux-gnu-g++"
        export AR="riscv64-linux-gnu-ar"
        export RANLIB="riscv64-linux-gnu-ranlib"
        export STRIP="riscv64-linux-gnu-strip"
        export PKG_CONFIG_PATH="/opt/cross/riscv64-linux-gnu/lib/pkgconfig"
        export PKG_CONFIG_LIBDIR="${PKG_CONFIG_PATH}"
        ;;
    *)
        echo "Unknown target: ${TARGET}"
        usage
        ;;
esac

exec "${XBPS_SRC}" "${COMMAND}"
EOF
    chmod +x "${wrapper_dir}/xbps-src-cross"
    
    success "xbps cross-compilation wrappers created in ${wrapper_dir}"
}

# Create repository structure for cross packages
create_repo_structure() {
    local repo_dir="${DIST_DIR}/repo"
    mkdir -p "${repo_dir}"/{aarch64-musl,aarch64-glibc,riscv64-musl,riscv64-glibc}/{base,nonfree,multilib}
    
    log "Creating repository structure..."
    
    for target in aarch64-musl aarch64-glibc riscv64-musl riscv64-glibc; do
        for repo in base nonfree multilib; do
            mkdir -p "${repo_dir}/${target}/${repo}"
            # Create empty index
            touch "${repo_dir}/${target}/${repo}/packages.plist"
        done
    done
    
    success "Repository structure created at ${repo_dir}"
}

# Main
main() {
    install_deps
    download_xbps
    extract_xbps
    build_xbps_native
    
    for target in aarch64-musl aarch64-glibc riscv64-musl riscv64-glibc; do
        build_xbps_cross "${target}"
    done
    
    setup_rust_targets
    create_xbps_wrappers
    create_repo_structure
    
    success "xbps cross-compilation completed!"
    log "Binaries in: ${DIST_DIR}"
    log "Wrappers in: ${SCRIPT_DIR}/../xbps-wrappers"
}

main "$@"