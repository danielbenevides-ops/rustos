#!/bin/bash
# Cross-Compilation Build Script for Rust Kernel Modules
# Builds modules for x86_64, aarch64, and riscv64

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
CONFIG_FILE="$SCRIPT_DIR/cross_compile.toml"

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

usage() {
    cat <<EOF
Usage: $0 [OPTIONS] [TARGETS...]

Build kernel modules for multiple architectures.

Targets:
    x86_64      Build for x86_64 (default)
    aarch64     Build for ARM64
    arm64       Alias for aarch64
    riscv64     Build for RISC-V 64-bit
    all         Build for all supported targets

Options:
    -c, --config FILE       Config file (default: $CONFIG_FILE)
    -k, --kernel-src DIR    Kernel source directory
    -o, --output DIR        Output directory (default: $PROJECT_ROOT/dist)
    -j, --jobs N            Parallel jobs (default: nproc)
    --clean                 Clean before build
    --sign                  Sign modules after build
    --test                  Run tests after build
    -h, --help              Show this help

Environment Variables:
    KERNEL_SRC     Kernel source directory
    CROSS_COMPILE  Cross-compiler prefix (per target)
    RUST_TARGET    Rust target triple

Examples:
    $0                          # Build for native x86_64
    $0 all                      # Build for all targets
    $0 aarch64 riscv64          # Build for ARM64 and RISC-V
    $0 --kernel-src /path/to/kernel all
    $0 --clean --sign all
EOF
}

# Default values
TARGETS=()
KERNEL_SRC="${KERNEL_SRC:-/lib/modules/$(uname -r)/build}"
OUTPUT_DIR="$PROJECT_ROOT/dist"
JOBS="$(nproc)"
CLEAN=false
SIGN=false
TEST=false

# Parse arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        -c|--config)
            CONFIG_FILE="$2"
            shift 2
            ;;
        -k|--kernel-src)
            KERNEL_SRC="$2"
            shift 2
            ;;
        -o|--output)
            OUTPUT_DIR="$2"
            shift 2
            ;;
        -j|--jobs)
            JOBS="$2"
            shift 2
            ;;
        --clean)
            CLEAN=true
            shift
            ;;
        --sign)
            SIGN=true
            shift
            ;;
        --test)
            TEST=true
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        x86_64|aarch64|arm64|riscv64|all)
            TARGETS+=("$1")
            shift
            ;;
        *)
            log_error "Unknown option: $1"
            usage
            exit 1
            ;;
    esac
done

# Default to x86_64 if no targets specified
if [[ ${#TARGETS[@]} -eq 0 ]]; then
    TARGETS=("x86_64")
fi

# Expand 'all' target
if [[ " ${TARGETS[@]} " =~ " all " ]]; then
    TARGETS=("x86_64" "aarch64" "riscv64")
fi

# Normalize arm64 to aarch64
TARGETS=("${TARGETS[@]/arm64/aarch64}")

log_info "Building for targets: ${TARGETS[*]}"
log_info "Kernel source: $KERNEL_SRC"
log_info "Output directory: $OUTPUT_DIR"
log_info "Jobs: $JOBS"

# Check kernel source
if [[ ! -d "$KERNEL_SRC" ]] || [[ ! -f "$KERNEL_SRC/Makefile" ]]; then
    log_error "Invalid kernel source: $KERNEL_SRC"
    exit 1
fi

# Create output directory
mkdir -p "$OUTPUT_DIR"

# Load config (simplified - in practice use a TOML parser)
# For now, we'll use hardcoded values per target

build_target() {
    local target="$1"
    local arch=""
    local cross_compile=""
    local rust_target=""
    local kernel_arch=""

    case "$target" in
        x86_64)
            arch="x86_64"
            cross_compile=""
            rust_target="x86_64-unknown-linux-gnu"
            kernel_arch="x86"
            ;;
        aarch64)
            arch="aarch64"
            cross_compile="aarch64-linux-gnu-"
            rust_target="aarch64-unknown-linux-gnu"
            kernel_arch="arm64"
            ;;
        riscv64)
            arch="riscv64"
            cross_compile="riscv64-linux-gnu-"
            rust_target="riscv64gc-unknown-linux-gnu"
            kernel_arch="riscv"
            ;;
        *)
            log_error "Unknown target: $target"
            return 1
            ;;
    esac

    log_info "Building for $target ($arch)..."

    # Check cross-compiler
    if [[ -n "$cross_compile" ]] && ! command -v "${cross_compile}gcc" &> /dev/null; then
        log_warn "Cross-compiler not found: ${cross_compile}gcc"
        log_warn "Install with: apt install gcc-${cross_compile%-} libc6-dev-${cross_compile%-}-cross"
        return 1
    fi

    # Build each module
    local modules_dir="$PROJECT_ROOT/templates"
    for module_dir in "$modules_dir"/*/; do
        [[ -d "$module_dir" ]] || continue
        local module_name="$(basename "$module_dir")"

        log_info "  Building $module_name for $target..."

        # Clean if requested
        if [[ "$CLEAN" == true ]]; then
            make -C "$KERNEL_SRC" M="$module_dir" ARCH="$kernel_arch" \
                CROSS_COMPILE="$cross_compile" clean >/dev/null 2>&1 || true
            cd "$module_dir" && cargo clean >/dev/null 2>&1 || true
        fi

        # Build with kbuild
        if ! make -C "$KERNEL_SRC" M="$module_dir" \
            ARCH="$kernel_arch" \
            CROSS_COMPILE="$cross_compile" \
            -j"$JOBS" \
            modules 2>&1 | tail -20; then
            log_error "Failed to build $module_name for $target"
            return 1
        fi

        # Copy artifacts
        local ko_files=("$module_dir"/*.ko)
        if [[ -f "${ko_files[0]}" ]]; then
            for ko in "${ko_files[@]}"; do
                local dest="$OUTPUT_DIR/${module_name}-${target}.ko"
                cp "$ko" "$dest"
                log_success "  Built: $dest"
            done
        else
            log_warn "  No .ko file found for $module_name"
        fi

        # Sign if requested
        if [[ "$SIGN" == true ]]; then
            log_info "  Signing $module_name..."
            if [[ -f "$PROJECT_ROOT/signing/sign_module.sh" ]]; then
                "$PROJECT_ROOT/signing/sign_module.sh" --key-dir "$PROJECT_ROOT/signing/keys" "$dest" || true
            fi
        fi
    done

    return 0
}

# Build all targets
failed=()
for target in "${TARGETS[@]}"; do
    if ! build_target "$target"; then
        failed+=("$target")
    fi
done

# Summary
echo
log_info "Build Summary:"
for target in "${TARGETS[@]}"; do
    if [[ " ${failed[@]} " =~ " $target " ]]; then
        log_error "  $target: FAILED"
    else
        log_success "  $target: SUCCESS"
    fi
done

if [[ ${#failed[@]} -gt 0 ]]; then
    log_error "Some targets failed: ${failed[*]}"
    exit 1
fi

log_success "All targets built successfully!"
log_info "Artifacts in: $OUTPUT_DIR"
ls -la "$OUTPUT_DIR"/*.ko 2>/dev/null || true