#!/bin/bash
# RUSTOS riscv64 Package Bootstrap Script
# Bootstraps the base system packages for riscv64-musl

set -euo pipefail

# Configuration
ARCH="riscv64"
LIBC="musl"
TARGET="${ARCH}-linux-${LIBC}"
REPO_DIR="/h/rustos/xbps-src"
HOST_DIR="/h/rustos/xbps-src/hostdir"
MASTER_DIR="/h/rustos/xbps-src/masterdir-${ARCH}-${LIBC}"
BINPKGS_DIR="/h/rustos/xbps-src/binpkgs-${ARCH}-${LIBC}"
XBPS_SRC="/h/rustos/xbps-src/build/target/release/xbps-src-build.exe"

# Bootstrap packages in order
BOOTSTRAP_PACKAGES=(
    "musl"
    "linux-headers"
    "binutils"
    "gcc"
    "libcxx"
    "libcxxabi"
    "libunwind"
    "compiler-rt"
    "zlib"
    "xz"
    "zstd"
    "bzip2"
    "lz4"
    "file"
    "pkgconf"
    "make"
    "bash"
    "coreutils"
    "findutils"
    "grep"
    "sed"
    "gawk"
    "diffutils"
    "tar"
    "gzip"
    "bzip2"
    "xz"
    "zstd"
    "less"
    "vim"
    "runit"
    "runit-void"
    "xbps"
    "busybox"
    "linux-firmware"
    "u-boot"
    "base-files"
    "base-system"
    "linux"
)

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

log_info() {
    echo -e "${GREEN}[INFO]${NC} $1"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

# Setup environment
setup_env() {
    log_info "Setting up build environment for ${TARGET}..."

    export XBPS_TARGET_ARCH="${ARCH}"
    export XBPS_TARGET_LIBC="${LIBC}"
    export XBPS_TARGET_MACHINE="${TARGET}"
    export XBPS_CROSS_BASE="/usr/${TARGET}"
    export XBPS_CROSS_CFLAGS="-O2 -pipe -fno-plt -fexceptions -fstack-protector-strong -fstack-clash-protection -march=rv64gc -mabi=lp64d"
    export XBPS_CROSS_CXXFLAGS="-O2 -pipe -fno-plt -fexceptions -fstack-protector-strong -fstack-clash-protection -march=rv64gc -mabi=lp64d"
    export XBPS_CROSS_LDFLAGS="-Wl,-O1,--sort-common,--as-needed,-z,relro,-z,now"
    export XBPS_CROSS_RUSTFLAGS="-C target-cpu=generic-rv64 -C target-feature=+m,+a,+f,+d,+c -C linker=clang -C link-arg=-fuse-ld=lld -C opt-level=2"
    export XBPS_QEMU_USER="qemu-riscv64-static"
    export XBPS_QEMU_USER_STATIC="qemu-riscv64-static"
    export XBPS_ARCH="${ARCH}"
    export XBPS_LIBC="${LIBC}"
}

# Create masterdir
create_masterdir() {
    log_info "Creating masterdir..."

    if [[ -d "$MASTER_DIR" ]]; then
        log_warn "Masterdir already exists, removing..."
        rm -rf "$MASTER_DIR"
    fi

    "$XBPS_SRC" -H "$HOST_DIR" -m "$MASTER_DIR" -b "$BINPKGS_DIR" -a "$ARCH" -L "$LIBC" binary-bootstrap
}

# Build package
build_package() {
    local pkg="$1"
    log_info "Building package: $pkg"

    if "$XBPS_SRC" -H "$HOST_DIR" -m "$MASTER_DIR" -b "$BINPKGS_DIR" -a "$ARCH" -L "$LIBC" -j "$(nproc)" pkg "$pkg"; then
        log_info "Successfully built: $pkg"
        return 0
    else
        log_error "Failed to build: $pkg"
        return 1
    fi
}

# Build all bootstrap packages
build_all() {
    log_info "Starting bootstrap build for ${#BOOTSTRAP_PACKAGES[@]} packages..."

    local failed=()
    local success=()

    for pkg in "${BOOTSTRAP_PACKAGES[@]}"; do
        if build_package "$pkg"; then
            success+=("$pkg")
        else
            failed+=("$pkg")
        fi
    done

    log_info "Build complete!"
    log_info "Successful: ${#success[@]}"
    log_info "Failed: ${#failed[@]}"

    if [[ ${#failed[@]} -gt 0 ]]; then
        log_error "Failed packages:"
        for pkg in "${failed[@]}"; do
            echo "  - $pkg"
        done
        return 1
    fi

    return 0
}

# Create repository index
create_repo() {
    log_info "Creating repository index..."

    "$XBPS_SRC" -H "$HOST_DIR" -m "$MASTER_DIR" -b "$BINPKGS_DIR" -a "$ARCH" -L "$LIBC" index
}

# Main
main() {
    log_info "RUSTOS riscv64-musl Package Bootstrap"
    log_info "====================================="

    setup_env
    create_masterdir
    build_all
    create_repo

    log_info "Bootstrap complete!"
}

main "$@"