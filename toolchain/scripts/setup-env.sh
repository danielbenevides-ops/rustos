#!/bin/bash
# RustOS Cross-Compilation Toolchain Environment Setup
# Source this file to set up the cross-compilation environment
# Usage: source scripts/setup-env.sh [target]

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TOOLCHAIN_ROOT="$(dirname "$SCRIPT_DIR")"

TARGET="${1:-}"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warning() { echo -e "${YELLOW}[WARNING]${NC} $*"; }

# Target configurations
declare -A TARGETS=(
    [x86_64]="x86_64-unknown-linux-musl:x86_64-linux-musl:x86_64-pc-linux-gnu:x86_64:x86-64:little"
    [aarch64]="aarch64-unknown-linux-musl:aarch64-linux-musl:aarch64-linux-gnu:aarch64:cortex-a57:little"
    [riscv64]="riscv64gc-unknown-linux-musl:riscv64-linux-musl:riscv64-linux-gnu:riscv64:generic-rv64:little"
    [ppc64le]="powerpc64le-unknown-linux-musl:powerpc64le-linux-musl:powerpc64le-linux-gnu:ppc64le:power9:little"
    [s390x]="s390x-unknown-linux-musl:s390x-linux-musl:s390x-linux-gnu:s390x:z13:big"
)

setup_target() {
    local target=$1
    if [[ -z "${TARGETS[$target]}" ]]; then
        log_error "Unknown target: $target"
        return 1
    fi

    IFS=':' read -r TRIPLE GCC_TRIPLE LLVM_TRIPLE QEMU_ARCH CPU ENDIAN <<< "${TARGETS[$target]}"

    export RUSTOS_TARGET="$target"
    export RUSTOS_TRIPLE="$TRIPLE"
    export RUSTOS_GCC_TRIPLE="$GCC_TRIPLE"
    export RUSTOS_LLVM_TRIPLE="$LLVM_TRIPLE"
    export RUSTOS_QEMU_ARCH="$QEMU_ARCH"
    export RUSTOS_CPU="$CPU"
    export RUSTOS_ENDIAN="$ENDIAN"

    export TOOLCHAIN_ROOT="$TOOLCHAIN_ROOT"
    export BUILD_DIR="$TOOLCHAIN_ROOT/build"
    export INSTALL_DIR="$TOOLCHAIN_ROOT/install"
    export SOURCE_DIR="$TOOLCHAIN_ROOT/src"
    export SYSROOT_DIR="$INSTALL_DIR/sysroot/$target"

    export PATH="$INSTALL_DIR/bin:$INSTALL_DIR/gcc-$target/bin:$INSTALL_DIR/llvm-$target/bin:$PATH"
    export PKG_CONFIG_PATH="$SYSROOT_DIR/usr/lib/pkgconfig:$SYSROOT_DIR/usr/share/pkgconfig"
    export PKG_CONFIG_LIBDIR="$SYSROOT_DIR/usr/lib/pkgconfig:$SYSROOT_DIR/usr/share/pkgconfig"
    export PKG_CONFIG_SYSROOT_DIR="$SYSROOT_DIR"

    export CC="$GCC_TRIPLE-gcc"
    export CXX="$GCC_TRIPLE-g++"
    export AR="$GCC_TRIPLE-ar"
    export RANLIB="$GCC_TRIPLE-ranlib"
    export STRIP="$GCC_TRIPLE-strip"
    export OBJCOPY="$GCC_TRIPLE-objcopy"
    export OBJDUMP="$GCC_TRIPLE-objdump"
    export AS="$GCC_TRIPLE-as"
    export LD="$GCC_TRIPLE-ld"
    export NM="$GCC_TRIPLE-nm"

    export CFLAGS="--sysroot=$SYSROOT_DIR -pipe"
    export CXXFLAGS="--sysroot=$SYSROOT_DIR -pipe"
    export LDFLAGS="--sysroot=$SYSROOT_DIR"
    export CPPFLAGS="--sysroot=$SYSROOT_DIR"

    export CARGO_TARGET_DIR="$TOOLCHAIN_ROOT/target/$target"
    export CARGO_CONFIG="$TOOLCHAIN_ROOT/cargo/config.toml"

    export PKG_CONFIG="pkg-config"
    export PKG_CONFIG_ALLOW_CROSS=1

    log_success "Environment configured for $target ($TRIPLE)"
    log_info "SYSROOT: $SYSROOT_DIR"
    log_info "CC: $CC"
    log_info "CXX: $CXX"
    log_info "PKG_CONFIG_PATH: $PKG_CONFIG_PATH"
}

# Main
if [[ -n "$TARGET" ]]; then
    setup_target "$TARGET"
else
    log_info "RustOS Cross-Compilation Toolchain Environment"
    log_info "Usage: source scripts/setup-env.sh <target>"
    log_info ""
    log_info "Available targets:"
    for target in "${!TARGETS[@]}"; do
        IFS=':' read -r TRIPLE GCC_TRIPLE LLVM_TRIPLE QEMU_ARCH CPU ENDIAN <<< "${TARGETS[$target]}"
        log_info "  $target  ->  $TRIPLE"
    done
    log_info ""
    log_info "To use a target, run:"
    log_info "  source scripts/setup-env.sh x86_64"
    log_info "  source scripts/setup-env.sh aarch64"
    log_info "  etc."
fi