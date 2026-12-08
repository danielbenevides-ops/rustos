#!/bin/bash
# Development Environment Setup Script
# Sets up the complete Rust-for-Linux development environment

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }

# Check if running as root (not recommended)
if [[ $EUID -eq 0 ]]; then
    log_warn "Running as root. This is not recommended for development."
fi

log_info "Setting up Rust-for-Linux development environment..."

# 1. Install Rust toolchain
log_info "Installing Rust toolchain..."
if ! command -v rustup &> /dev/null; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    source "$HOME/.cargo/env"
fi

# Use toolchain from rust-toolchain.toml
if [[ -f "$PROJECT_ROOT/rust-toolchain.toml" ]]; then
    TOOLCHAIN=$(grep '^channel' "$PROJECT_ROOT/rust-toolchain.toml" | cut -d'"' -f2)
    log_info "Installing toolchain: $TOOLCHAIN"
    rustup toolchain install "$TOOLCHAIN"
    rustup default "$TOOLCHAIN"
fi

# Add targets
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu riscv64gc-unknown-linux-gnu

# Add components
rustup component add rust-src llvm-tools-preview rustfmt clippy

# 2. Install bindgen
log_info "Installing bindgen..."
cargo install bindgen-cli --locked

# 3. Install system dependencies
log_info "Installing system dependencies..."
if command -v apt-get &> /dev/null; then
    sudo apt-get update
    sudo apt-get install -y \
        build-essential \
        libssl-dev \
        libelf-dev \
        bison \
        flex \
        bc \
        dwarves \
        pahole \
        cpio \
        rsync \
        clang \
        llvm \
        libclang-dev \
        gcc-aarch64-linux-gnu \
        libc6-dev-arm64-cross \
        linux-libc-dev-arm64-cross \
        gcc-riscv64-linux-gnu \
        libc6-dev-riscv64-cross \
        linux-libc-dev-riscv64-cross \
        qemu-system-x86 \
        qemu-system-arm \
        qemu-system-riscv64 \
        gdb \
        kmod \
        mokutil
elif command -v dnf &> /dev/null; then
    sudo dnf install -y \
        @development-tools \
        openssl-devel \
        elfutils-libelf-devel \
        bison \
        flex \
        bc \
        dwarves \
        pahole \
        cpio \
        rsync \
        clang \
        llvm \
        libclang-devel \
        gcc-aarch64-linux-gnu \
        glibc-devel.aarch64 \
        kernel-headers.aarch64 \
        gcc-riscv64-linux-gnu \
        glibc-devel.riscv64 \
        kernel-headers.riscv64 \
        qemu-system-x86 \
        qemu-system-aarch64 \
        qemu-system-riscv64 \
        gdb \
        kmod \
        mokutil
elif command -v pacman &> /dev/null; then
    sudo pacman -S --needed \
        base-devel \
        openssl \
        libelf \
        bison \
        flex \
        bc \
        dwarves \
        pahole \
        cpio \
        rsync \
        clang \
        llvm \
        aarch64-linux-gnu-gcc \
        aarch64-linux-gnu-glibc \
        riscv64-linux-gnu-gcc \
        riscv64-linux-gnu-glibc \
        qemu-system-x86 \
        qemu-system-arm \
        qemu-system-riscv64 \
        gdb \
        kmod \
        mokutil
else
    log_warn "Unknown package manager. Please install dependencies manually."
fi

# 4. Install kernel headers
log_info "Installing kernel headers..."
KERNEL_VERSION=$(uname -r)
if command -v apt-get &> /dev/null; then
    sudo apt-get install -y "linux-headers-$KERNEL_VERSION"
elif command -v dnf &> /dev/null; then
    sudo dnf install -y "kernel-devel-$KERNEL_VERSION" "kernel-headers-$KERNEL_VERSION"
elif command -v pacman &> /dev/null; then
    sudo pacman -S linux-headers
fi

# 5. Generate signing keys
log_info "Generating module signing keys..."
"$PROJECT_ROOT/signing/generate_keys.sh" --key-dir "$PROJECT_ROOT/signing/keys"

# 6. Generate initial bindings
log_info "Generating initial bindgen bindings..."
for arch in x86_64 aarch64 riscv64; do
    log_info "  Generating for $arch..."
    python3 "$PROJECT_ROOT/bindgen/generate_bindings.py" \
        --kernel-src "/lib/modules/$KERNEL_VERSION/build" \
        --arch "$arch" \
        --output "$PROJECT_ROOT/bindings_${arch}.rs" 2>/dev/null || log_warn "Failed to generate bindings for $arch"
done

# 7. Verify setup
log_info "Verifying setup..."
echo
echo "Rust version: $(rustc --version)"
echo "Cargo version: $(cargo --version)"
echo "Bindgen version: $(bindgen --version)"
echo "Kernel version: $KERNEL_VERSION"
echo "Kernel headers: /lib/modules/$KERNEL_VERSION/build"
echo

# Test build
log_info "Testing build (driver template)..."
cd "$PROJECT_ROOT/templates/driver"
if cargo check --target x86_64-unknown-linux-gnu \
    -Z build-std=core,alloc \
    -Z build-std-features=panic_immediate_abort 2>&1 | tail -5; then
    log_success "Build test passed!"
else
    log_warn "Build test had issues (may be expected if kernel headers differ)"
fi

log_success "Development environment setup complete!"
echo
echo "Next steps:"
echo "  1. cd $PROJECT_ROOT"
echo "  2. make build          # Build all modules"
echo "  3. make test           # Run tests"
echo "  4. make cross-build    # Cross-compile for all architectures"
echo "  5. make sign           # Sign modules"
echo
echo "For QEMU debugging:"
echo "  ./debugging/qemu_debug.sh --arch x86_64"
echo
echo "For KGDB:"
echo "  ./debugging/kgdb_setup.sh --enable-kgdb"
echo "  # Rebuild kernel, then:"
echo "  ./debugging/qemu_debug.sh --arch x86_64"