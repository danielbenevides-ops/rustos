#!/bin/bash
# Step 2: GCC Cross-Compiler (binutils, gcc, glibc)
# Builds glibc-based cross-compilation toolchains for aarch64 and riscv64

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

# Configuration
BINUTILS_VERSION="2.42"
GCC_VERSION="13.2.0"
GLIBC_VERSION="2.38"
LINUX_HEADERS_VERSION="6.6"
GMP_VERSION="6.3.0"
MPFR_VERSION="4.2.1"
MPC_VERSION="1.3.1"
ISL_VERSION="0.26"

TARGETS=("aarch64-linux-gnu" "riscv64-linux-gnu")
PREFIX="${CROSS_PREFIX:-/opt/cross}"
MAKE_JOBS="${MAKE_JOBS:-$(nproc)}"

log "Building GCC cross-compiler with glibc for targets: ${TARGETS[*]}"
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
            python3 rsync libexpat1-dev
    elif command -v dnf &>/dev/null; then
        dnf install -y \
            gcc gcc-c++ make git wget curl \
            gawk texinfo libtool automake autoconf \
            gmp-devel mpfr-devel libmpc-devel isl-devel \
            zlib-devel flex bison bc \
            python3 rsync expat-devel
    elif command -v pacman &>/dev/null; then
        pacman -Sy --noconfirm \
            base-devel git wget curl \
            gawk texinfo libtool automake autoconf \
            gmp mpfr libmpc isl \
            zlib flex bison bc \
            python3 rsync expat
    else
        warn "Unknown package manager, assuming dependencies are installed"
    fi
}

# Download sources
download_sources() {
    local src_dir="${BUILD_DIR}/src"
    mkdir -p "${src_dir}"
    cd "${src_dir}"
    
    local urls=(
        "https://ftp.gnu.org/gnu/binutils/binutils-${BINUTILS_VERSION}.tar.xz"
        "https://ftp.gnu.org/gnu/gcc/gcc-${GCC_VERSION}/gcc-${GCC_VERSION}.tar.xz"
        "https://ftp.gnu.org/gnu/glibc/glibc-${GLIBC_VERSION}.tar.xz"
        "https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-${LINUX_HEADERS_VERSION}.tar.xz"
        "https://ftp.gnu.org/gnu/gmp/gmp-${GMP_VERSION}.tar.xz"
        "https://ftp.gnu.org/gnu/mpfr/mpfr-${MPFR_VERSION}.tar.xz"
        "https://ftp.gnu.org/gnu/mpc/mpc-${MPC_VERSION}.tar.gz"
        "https://ftp.gnu.org/gnu/isl/isl-${ISL_VERSION}.tar.xz"
    )
    
    for url in "${urls[@]}"; do
        local file=$(basename "${url}")
        if [[ ! -f "${file}" ]]; then
            log "Downloading ${file}..."
            download "${url}" "${file}"
        fi
    done
}

# Extract sources
extract_sources() {
    local src_dir="${BUILD_DIR}/src"
    local work_dir="${BUILD_DIR}/work"
    mkdir -p "${work_dir}"
    cd "${work_dir}"
    
    for archive in "${src_dir}"/*.tar.*; do
        if [[ -f "${archive}" ]]; then
            local base=$(basename "${archive}" .tar.xz)
            base=$(basename "${base}" .tar.gz)
            if [[ ! -d "${base}" ]]; then
                log "Extracting $(basename "${archive}")..."
                extract "${archive}" "${work_dir}"
            fi
        fi
    done
}

# Build binutils
build_binutils() {
    local target="$1"
    local build_dir="${BUILD_DIR}/build-binutils-${target}"
    local work_dir="${BUILD_DIR}/work"
    local install_dir="${PREFIX}/${target}"
    
    log "Building binutils for ${target}"
    
    mkdir -p "${build_dir}"
    cd "${build_dir}"
    
    "${work_dir}/binutils-${BINUTILS_VERSION}/configure" \
        --target="${target}" \
        --prefix="${install_dir}" \
        --disable-multilib \
        --disable-nls \
        --disable-werror \
        --with-sysroot="${install_dir}" \
        2>&1 | tee "${LOG_DIR}/binutils-${target}-configure.log"
    
    make -j"${MAKE_JOBS}" 2>&1 | tee "${LOG_DIR}/binutils-${target}-build.log"
    make install 2>&1 | tee "${LOG_DIR}/binutils-${target}-install.log"
    
    success "binutils for ${target} built"
}

# Build gcc (stage 1 - without libc)
build_gcc_stage1() {
    local target="$1"
    local build_dir="${BUILD_DIR}/build-gcc-stage1-${target}"
    local work_dir="${BUILD_DIR}/work"
    local install_dir="${PREFIX}/${target}"
    
    log "Building GCC stage 1 for ${target}"
    
    mkdir -p "${build_dir}"
    cd "${build_dir}"
    
    # Copy prerequisites
    cd "${work_dir}/gcc-${GCC_VERSION}"
    ./contrib/download_prerequisites 2>&1 | tee "${LOG_DIR}/gcc-${target}-prereq.log"
    cd "${build_dir}"
    
    "${work_dir}/gcc-${GCC_VERSION}/configure" \
        --target="${target}" \
        --prefix="${install_dir}" \
        --disable-multilib \
        --disable-nls \
        --disable-libssp \
        --disable-libquadmath \
        --disable-libgomp \
        --disable-libmudflap \
        --disable-libsanitizer \
        --disable-libatomic \
        --disable-threads \
        --disable-shared \
        --enable-languages=c \
        --without-headers \
        --with-newlib \
        --with-sysroot="${install_dir}" \
        2>&1 | tee "${LOG_DIR}/gcc-${target}-stage1-configure.log"
    
    make -j"${MAKE_JOBS}" all-gcc 2>&1 | tee "${LOG_DIR}/gcc-${target}-stage1-build.log"
    make install-gcc 2>&1 | tee "${LOG_DIR}/gcc-${target}-stage1-install.log"
    
    success "GCC stage 1 for ${target} built"
}

# Install Linux headers
install_linux_headers() {
    local target="$1"
    local work_dir="${BUILD_DIR}/work"
    local install_dir="${PREFIX}/${target}"
    
    log "Installing Linux headers for ${target}"
    
    cd "${work_dir}/linux-${LINUX_HEADERS_VERSION}"
    
    make ARCH="${target%%-*}" INSTALL_HDR_PATH="${install_dir}/${target}" headers_install \
        2>&1 | tee "${LOG_DIR}/linux-headers-${target}.log"
    
    success "Linux headers for ${target} installed"
}

# Build glibc
build_glibc() {
    local target="$1"
    local build_dir="${BUILD_DIR}/build-glibc-${target}"
    local work_dir="${BUILD_DIR}/work"
    local install_dir="${PREFIX}/${target}"
    local cc="${install_dir}/bin/${target}-gcc"
    
    log "Building glibc for ${target}"
    
    mkdir -p "${build_dir}"
    cd "${build_dir}"
    
    # Configure flags per architecture
    local config_flags=()
    case "${target}" in
        aarch64-linux-gnu)
            config_flags+=(--enable-cet --enable-lock-elision)
            ;;
        riscv64-linux-gnu)
            config_flags+=(--with-arch=rv64gc --with-abi=lp64d)
            ;;
    esac
    
    "${work_dir}/glibc-${GLIBC_VERSION}/configure" \
        --target="${target}" \
        --host="${target}" \
        --build="$(gcc -dumpmachine)" \
        --prefix=/usr \
        --with-headers="${install_dir}/${target}/include" \
        --disable-multilib \
        --disable-nscd \
        --disable-werror \
        --enable-kernel=4.19 \
        "${config_flags[@]}" \
        CC="${cc}" \
        CXX="${install_dir}/bin/${target}-g++" \
        AR="${install_dir}/bin/${target}-ar" \
        RANLIB="${install_dir}/bin/${target}-ranlib" \
        2>&1 | tee "${LOG_DIR}/glibc-${target}-configure.log"
    
    make -j"${MAKE_JOBS}" 2>&1 | tee "${LOG_DIR}/glibc-${target}-build.log"
    make install_root="${install_dir}" install 2>&1 | tee "${LOG_DIR}/glibc-${target}-install.log"
    
    success "glibc for ${target} built"
}

# Build gcc (stage 2 - with libc)
build_gcc_stage2() {
    local target="$1"
    local build_dir="${BUILD_DIR}/build-gcc-stage2-${target}"
    local work_dir="${BUILD_DIR}/work"
    local install_dir="${PREFIX}/${target}"
    
    log "Building GCC stage 2 for ${target}"
    
    mkdir -p "${build_dir}"
    cd "${build_dir}"
    
    "${work_dir}/gcc-${GCC_VERSION}/configure" \
        --target="${target}" \
        --prefix="${install_dir}" \
        --disable-multilib \
        --disable-nls \
        --disable-libssp \
        --disable-libquadmath \
        --disable-libmudflap \
        --disable-libsanitizer \
        --enable-languages=c,c++ \
        --enable-threads=posix \
        --enable-shared \
        --enable-__cxa_atexit \
        --enable-clocale=gnu \
        --with-sysroot="${install_dir}" \
        2>&1 | tee "${LOG_DIR}/gcc-${target}-stage2-configure.log"
    
    make -j"${MAKE_JOBS}" 2>&1 | tee "${LOG_DIR}/gcc-${target}-stage2-build.log"
    make install 2>&1 | tee "${LOG_DIR}/gcc-${target}-stage2-install.log"
    
    success "GCC stage 2 for ${target} built"
}

# Build for a target
build_target() {
    local target="$1"
    
    log "=== Building toolchain for ${target} ==="
    
    build_binutils "${target}"
    build_gcc_stage1 "${target}"
    install_linux_headers "${target}"
    build_glibc "${target}"
    build_gcc_stage2 "${target}"
    
    # Verify
    local cc="${PREFIX}/${target}/bin/${target}-gcc"
    if [[ -x "${cc}" ]]; then
        success "Toolchain for ${target} verified"
        "${cc}" --version | head -1
    else
        error "Toolchain verification failed for ${target}"
        return 1
    fi
}

# Main
main() {
    install_deps
    download_sources
    extract_sources
    
    for target in "${TARGETS[@]}"; do
        build_target "${target}"
    done
    
    # Update cross-env.sh
    cat >> "${SCRIPT_DIR}/../cross-env.sh" <<'EOF'

# glibc toolchains
export AARCH64_GLIBC_CC="aarch64-linux-gnu-gcc"
export AARCH64_GLIBC_CXX="aarch64-linux-gnu-g++"
export RISCV64_GLIBC_CC="riscv64-linux-gnu-gcc"
export RISCV64_GLIBC_CXX="riscv64-linux-gnu-g++"
EOF
    
    success "GCC cross-compiler (glibc) bootstrap completed!"
}

main "$@"