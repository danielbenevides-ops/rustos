#!/bin/bash
# Build all examples for all targets

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TOOLCHAIN_ROOT="$(dirname "$SCRIPT_DIR")"
EXAMPLES_DIR="$SCRIPT_DIR"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warning() { echo -e "${YELLOW}[WARNING]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

TARGETS=("x86_64" "aarch64" "riscv64" "ppc64le" "s390x")

build_c_example() {
    local target=$1
    log_info "Building C example for $target"
    
    source "$TOOLCHAIN_ROOT/scripts/setup-env.sh" "$target"
    
    cd "$EXAMPLES_DIR/hello-c"
    mkdir -p build
    cd build
    
    cmake -DCMAKE_TOOLCHAIN_FILE="$TOOLCHAIN_ROOT/cmake/toolchain-$target.cmake" ..
    make -j$(nproc)
    
    # Test with QEMU
    if [[ -f hello-c ]]; then
        qemu-$target ./hello-c "test" "arguments"
        log_success "C example built and tested for $target"
    else
        log_error "C example build failed for $target"
        return 1
    fi
}

build_cpp_example() {
    local target=$1
    log_info "Building C++ example for $target"
    
    source "$TOOLCHAIN_ROOT/scripts/setup-env.sh" "$target"
    
    cd "$EXAMPLES_DIR/hello-cpp"
    mkdir -p build
    cd build
    
    cmake -DCMAKE_TOOLCHAIN_FILE="$TOOLCHAIN_ROOT/cmake/toolchain-$target.cmake" ..
    make -j$(nproc)
    
    # Test with QEMU
    if [[ -f hello-cpp ]]; then
        qemu-$target ./hello-cpp "test" "arguments"
        log_success "C++ example built and tested for $target"
    else
        log_error "C++ example build failed for $target"
        return 1
    fi
}

build_rust_example() {
    local target=$1
    log_info "Building Rust example for $target"
    
    source "$TOOLCHAIN_ROOT/scripts/setup-env.sh" "$target"
    
    cd "$EXAMPLES_DIR/hello-rust"
    
    # Add target if not present
    rustup target add $RUSTOS_TRIPLE 2>/dev/null || true
    
    # Build
    cargo build --target $RUSTOS_TRIPLE --release
    
    # Test with QEMU
    local binary="target/$RUSTOS_TRIPLE/release/hello-rust"
    if [[ -f "$binary" ]]; then
        qemu-${target} "$binary" "test" "arguments"
        log_success "Rust example built and tested for $target"
    else
        log_error "Rust example build failed for $target"
        return 1
    fi
}

# Main
log_info "Building examples for all targets"

for target in "${TARGETS[@]}"; do
    log_info "=== Building examples for $target ==="
    
    # Check if toolchain exists
    if [[ ! -d "$TOOLCHAIN_ROOT/install/sysroot/$target" ]]; then
        log_warning "Toolchain for $target not found, skipping"
        continue
    fi
    
    # Build C example
    if [[ -d "$EXAMPLES_DIR/hello-c" ]]; then
        build_c_example "$target" || log_warning "C example failed for $target"
    fi
    
    # Build C++ example
    if [[ -d "$EXAMPLES_DIR/hello-cpp" ]]; then
        build_cpp_example "$target" || log_warning "C++ example failed for $target"
    fi
    
    # Build Rust example
    if [[ -d "$EXAMPLES_DIR/hello-rust" ]] && command -v cargo &> /dev/null; then
        build_rust_example "$target" || log_warning "Rust example failed for $target"
    fi
    
    log_info "=== Completed $target ==="
    echo
done

log_success "All examples built!"