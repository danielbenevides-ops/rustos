#!/bin/bash
# Step 1: musl cross-compilation using musl-cross-make
# Builds musl-based cross-compilation toolchains for aarch64 and riscv64

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh" 2>/dev/null || true

# Configuration
MUSL_CROSS_MAKE_VERSION="master"
MUSL_VERSION="1.2.5"
LINUX_HEADERS_VERSION="6.6"
BINUTILS_VERSION="2.42"
GCC_VERSION="13.2.0"
GMP_VERSION="6.3.0"
MPFR_VERSION="4.2.1"
MPC_VERSION="1.3.1"
ISL_VERSION="0.26"

TARGETS=("aarch64-linux-musl" "riscv64-linux-musl")
PREFIX="${CROSS_PREFIX:-/opt/cross}"
MAKE_JOBS="${MAKE_JOBS:-$(nproc)}"

log "Setting up musl-cross-make for targets: ${TARGETS[*]}"
log "Install prefix: ${PREFIX}"

# Install dependencies
install_deps() {
    log "Installing build dependencies..."
    if command -v apt-get &>/dev/null; then
        apt-get update
        apt-get install -y \
            build-essential git wget curl \
            gawk texinfo libtool automake autoconf \
            libgmp-dev libmpfr-dev libmpc-dev libisl-dev \
            zlib1g-dev flex bison bc \
            python3 rsync
    elif command -v dnf &>/dev/null; then
        dnf install -y \
            gcc gcc-c++ make git wget curl \
            gawk texinfo libtool automake autoconf \
            gmp-devel mpfr-devel libmpc-devel isl-devel \
            zlib-devel flex bison bc \
            python3 rsync
    elif command -v pacman &>/dev/null; then
        pacman -Sy --noconfirm \
            base-devel git wget curl \
            gawk texinfo libtool automake autoconf \
            gmp mpfr libmpc isl \
            zlib flex bison bc \
            python3 rsync
    else
        warn "Unknown package manager, assuming dependencies are installed"
    fi
}

# Clone musl-cross-make
clone_musl_cross_make() {
    local mc_dir="${BUILD_DIR}/musl-cross-make"
    
    if [[ -d "${mc_dir}" ]]; then
        log "musl-cross-make already cloned, updating..."
        cd "${mc_dir}"
        git pull
    else
        log "Cloning musl-cross-make..."
        git clone --depth 1 -b "${MUSL_CROSS_MAKE_VERSION}" \
            https://github.com/richfelker/musl-cross-make.git "${mc_dir}"
    fi
}

# Create config.mak for each target
create_config_mak() {
    local target="$1"
    local config_file="${BUILD_DIR}/musl-cross-make/config-${target}.mak"
    
    log "Creating config.mak for ${target}"
    
    cat > "${config_file}" <<EOF
# musl-cross-make config for ${target}
TARGET = ${target}
OUTPUT = ${PREFIX}/${target}

# Versions
MUSL_VERSION = ${MUSL_VERSION}
LINUX_HEADERS_VERSION = ${LINUX_HEADERS_VERSION}
BINUTILS_VERSION = ${BINUTILS_VERSION}
GCC_VERSION = ${GCC_VERSION}
GMP_VERSION = ${GMP_VERSION}
MPFR_VERSION = ${MPFR_VERSION}
MPC_VERSION = ${MPC_VERSION}
ISL_VERSION = ${ISL_VERSION}

# GCC configuration
GCC_CONFIG += --enable-languages=c,c++
GCC_CONFIG += --disable-multilib
GCC_CONFIG += --disable-libsanitizer
GCC_CONFIG += --disable-libmudflap
GCC_CONFIG += --disable-libssp
GCC_CONFIG += --disable-libquadmath
GCC_CONFIG += --disable-libgomp
GCC_CONFIG += --disable-nls

# Binutils configuration
BINUTILS_CONFIG += --disable-multilib
BINUTILS_CONFIG += --disable-nls

# musl configuration
MUSL_CONFIG += --disable-shared

# Parallel build
MAKEFLAGS += -j${MAKE_JOBS}

# Install to prefix
INSTALL = install
EOF

    # Architecture-specific tweaks
    case "${target}" in
        aarch64-linux-musl)
            cat >> "${config_file}" <<EOF
GCC_CONFIG += --with-arch=armv8-a
GCC_CONFIG += --with-tune=generic
EOF
            ;;
        riscv64-linux-musl)
            cat >> "${config_file}" <<EOF
GCC_CONFIG += --with-arch=rv64gc
GCC_CONFIG += --with-abi=lp64d
EOF
            ;;
    esac
}

# Build toolchain for a target
build_target() {
    local target="$1"
    local config_file="${BUILD_DIR}/musl-cross-make/config-${target}.mak"
    local mc_dir="${BUILD_DIR}/musl-cross-make"
    
    log "Building toolchain for ${target}"
    
    cd "${mc_dir}"
    
    # Build
    make -f Makefile TARGET="${target}" CONFIG="${config_file}" clean
    make -f Makefile TARGET="${target}" CONFIG="${config_file}" install
    
    # Verify
    if [[ -x "${PREFIX}/${target}/bin/${target}-gcc" ]]; then
        success "Toolchain for ${target} built successfully"
        "${PREFIX}/${target}/bin/${target}-gcc" --version | head -1
    else
        error "Toolchain build failed for ${target}"
        return 1
    fi
}

# Main
main() {
    install_deps
    
    clone_musl_cross_make
    
    for target in "${TARGETS[@]}"; do
        create_config_mak "${target}"
        build_target "${target}"
    done
    
    # Add to PATH
    log "Adding toolchains to PATH..."
    for target in "${TARGETS[@]}"; do
        export PATH="${PREFIX}/${target}/bin:${PATH}"
    done
    
    # Save environment
    cat > "${SCRIPT_DIR}/../cross-env.sh" <<EOF
#!/bin/bash
# Cross-compilation environment
export CROSS_PREFIX="${PREFIX}"
export PATH="\${CROSS_PREFIX}/aarch64-linux-musl/bin:\${CROSS_PREFIX}/riscv64-linux-musl/bin:\${PATH}"

# Target triples
export AARCH64_TARGET="aarch64-linux-musl"
export RISCV64_TARGET="riscv64-linux-musl"

# Compiler variables
export AARCH64_CC="\${AARCH64_TARGET}-gcc"
export AARCH64_CXX="\${AARCH64_TARGET}-g++"
export AARCH64_AR="\${AARCH64_TARGET}-ar"
export AARCH64_RANLIB="\${AARCH64_TARGET}-ranlib"
export AARCH64_STRIP="\${AARCH64_TARGET}-strip"

export RISCV64_CC="\${RISCV64_TARGET}-gcc"
export RISCV64_CXX="\${RISCV64_TARGET}-g++"
export RISCV64_AR="\${RISCV64_TARGET}-ar"
export RISCV64_RANLIB="\${RISCV64_TARGET}-ranlib"
export RISCV64_STRIP="\${RISCV64_TARGET}-strip"

# Sysroot
export AARCH64_SYSROOT="\${CROSS_PREFIX}/\${AARCH64_TARGET}"
export RISCV64_SYSROOT="\${CROSS_PREFIX}/\${RISCV64_TARGET}"

# pkg-config
export PKG_CONFIG_PATH="\${AARCH64_SYSROOT}/lib/pkgconfig:\${RISCV64_SYSROOT}/lib/pkgconfig"
export PKG_CONFIG_LIBDIR="\${PKG_CONFIG_PATH}"

echo "Cross-compilation environment loaded for aarch64 and riscv64 (musl)"
EOF
    chmod +x "${SCRIPT_DIR}/../cross-env.sh"
    
    success "musl-cross-make bootstrap completed!"
    log "Source ${SCRIPT_DIR}/../cross-env.sh to use the toolchains"
}

main "$@"