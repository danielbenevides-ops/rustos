#!/bin/bash
# Rust-for-Linux Kernel Development Workflow Script
# Provides a complete development workflow for Rust kernel modules

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_step() { echo -e "${CYAN}[STEP]${NC} $*"; }

usage() {
    cat <<EOF
Rust-for-Linux Kernel Development Workflow

Usage: $0 <command> [options]

Commands:
  setup           Initial setup (install deps, configure Rust)
  new-module      Create new module from template
  build           Build all modules
  test            Run tests
  check           Code quality checks (fmt, clippy, check)
  bindings        Generate bindgen bindings
  sign            Sign modules for Secure Boot
  clean           Clean build artifacts
  dist            Create distribution package
  qemu            Start QEMU for testing
  kgdb            Setup KGDB debugging
  ci              Run CI pipeline locally
  help            Show this help

Options:
  --arch ARCH       Target architecture (x86_64, arm64, aarch64, riscv64, riscv)
  --kernel-src DIR  Kernel source directory
  --cross-compile   Cross-compiler prefix
  --module NAME     Specific module to build/test
  --all             Operate on all modules
  --clean           Clean before operation
  --verbose         Verbose output

Examples:
  $0 setup                           # Initial setup
  $0 new-module my_driver            # Create new driver module
  $0 build --arch x86_64             # Build for x86_64
  $0 build --arch arm64 --cross-compile aarch64-linux-gnu-  # Cross-compile
  $0 test --module rust_char         # Test specific module
  $0 check --all                     # Check all modules
  $0 bindings --arch arm64           # Generate ARM64 bindings
  $0 sign --all                      # Sign all modules
  $0 qemu --arch x86_64              # Start QEMU x86_64
  $0 kgdb --module my_driver.ko      # Generate GDB script
  $0 ci                              # Run full CI pipeline
EOF
}

# Default values
ARCH="${ARCH:-$(uname -m | sed 's/x86_64/x86_64/; s/aarch64/arm64/; s/riscv64/riscv/')}"
KERNEL_SRC="${KERNEL_SRC:-/lib/modules/$(uname -r)/build}"
CROSS_COMPILE="${CROSS_COMPILE:-}"
MODULE="${MODULE:-}"
OPERATE_ALL=false
CLEAN_FIRST=false
VERBOSE=false

# Parse arguments
COMMAND="${1:-help}"
shift || true

while [[ $# -gt 0 ]]; do
    case $1 in
        --arch)
            ARCH="$2"
            shift 2
            ;;
        --kernel-src)
            KERNEL_SRC="$2"
            shift 2
            ;;
        --cross-compile)
            CROSS_COMPILE="$2"
            shift 2
            ;;
        --module)
            MODULE="$2"
            shift 2
            ;;
        --all)
            OPERATE_ALL=true
            shift
            ;;
        --clean)
            CLEAN_FIRST=true
            shift
            ;;
        --verbose)
            VERBOSE=true
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            log_error "Unknown option: $1"
            usage
            exit 1
            ;;
    esac
done

# Architecture normalization
normalize_arch() {
    local arch="$1"
    echo "$arch" | sed 's/arm64/aarch64/; s/riscv64/riscv/'
}

KERNEL_ARCH=$(normalize_arch "$ARCH")
RUST_TARGET=""
case "$ARCH" in
    x86_64) RUST_TARGET="x86_64-unknown-linux-gnu" ;;
    aarch64) RUST_TARGET="aarch64-unknown-linux-gnu" ;;
    arm64) RUST_TARGET="aarch64-unknown-linux-gnu" ;;
    riscv64) RUST_TARGET="riscv64gc-unknown-linux-gnu" ;;
    riscv) RUST_TARGET="riscv64gc-unknown-linux-gnu" ;;
    *) log_error "Unsupported architecture: $ARCH"; exit 1 ;;
esac

# Validate kernel source
validate_kernel() {
    if [[ ! -f "$KERNEL_SRC/Makefile" ]]; then
        log_error "Kernel source not found: $KERNEL_SRC"
        log_info "Set KERNEL_SRC environment variable or use --kernel-src"
        exit 1
    fi
}

# Get module list
get_modules() {
    if [[ -n "$MODULE" ]]; then
        echo "$MODULE"
    elif [[ "$OPERATE_ALL" == true ]]; then
        find "$PROJECT_ROOT/templates" -maxdepth 1 -mindepth 1 -type d | xargs -n1 basename
    else
        find "$PROJECT_ROOT/templates" -maxdepth 1 -mindepth 1 -type d | xargs -n1 basename
    fi
}

# Setup command
cmd_setup() {
    log_step "Setting up Rust-for-Linux development environment..."

    # Check for rustup
    if ! command -v rustup &> /dev/null; then
        log_info "Installing rustup..."
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
        source "$HOME/.cargo/env"
    fi

    # Install toolchains
    log_info "Installing Rust toolchains..."
    rustup install stable
    rustup install nightly
    rustup component add rust-src llvm-tools-preview --toolchain nightly

    # Add targets
    log_info "Adding cross-compilation targets..."
    rustup target add x86_64-unknown-linux-gnu
    rustup target add aarch64-unknown-linux-gnu
    rustup target add riscv64gc-unknown-linux-gnu

    # Install bindgen
    log_info "Installing bindgen..."
    cargo install bindgen-cli --locked

    # Install cargo tools
    log_info "Installing cargo tools..."
    cargo install cargo-hack cargo-llvm-cov cargo-tarpaulin --locked 2>/dev/null || true

    log_success "Setup complete!"
    log_info "Next steps:"
    log_info "  1. Install kernel headers: apt install linux-headers-\$(uname -r)"
    log_info "  2. Run: $0 build"
}

# Create new module from template
cmd_new_module() {
    local module_name="${MODULE:-}"
    if [[ -z "$module_name" ]]; then
        log_error "Module name required. Use --module <name>"
        exit 1
    fi

    local template_type="${1:-driver}"
    local template_dir="$PROJECT_ROOT/templates/$template_type"
    local target_dir="$PROJECT_ROOT/templates/$module_name"

    if [[ ! -d "$template_dir" ]]; then
        log_error "Template not found: $template_type"
        log_info "Available templates: driver, filesystem, net, char"
        exit 1
    fi

    if [[ -d "$target_dir" ]]; then
        log_error "Module already exists: $target_dir"
        exit 1
    fi

    log_step "Creating new module '$module_name' from template '$template_type'..."
    cp -r "$template_dir" "$target_dir"

    # Update Cargo.toml
    local cargo_toml="$target_dir/Cargo.toml"
    if [[ -f "$cargo_toml" ]]; then
        sed -i "s/name = \".*\"/name = \"$module_name\"/" "$cargo_toml"
        sed -i "s/module_name = \".*\"/module_name = \"$module_name\"/" "$cargo_toml"
    fi

    # Update lib.rs module! macro
    local lib_rs="$target_dir/src/lib.rs"
    if [[ -f "$lib_rs" ]]; then
        sed -i "s/name: b\".*\"/name: b\"$module_name\"/" "$lib_rs"
    fi

    # Update Makefile
    local makefile="$target_dir/Makefile"
    if [[ -f "$makefile" ]]; then
        sed -i "s/MODULE_NAME := .*/MODULE_NAME := $module_name/" "$makefile"
    fi

    log_success "Module created at: $target_dir"
    log_info "Edit $target_dir/src/lib.rs to implement your driver"
    log_info "Build with: $0 build --module $module_name"
}

# Build command
cmd_build() {
    validate_kernel

    if [[ "$CLEAN_FIRST" == true ]]; then
        cmd_clean
    fi

    log_step "Building modules for $ARCH..."

    local modules=$(get_modules)
    local failed=()

    for mod in $modules; do
        log_info "Building $mod..."
        if make -C "$KERNEL_SRC" M="$PROJECT_ROOT/templates/$mod" \
            ARCH="$KERNEL_ARCH" \
            CROSS_COMPILE="$CROSS_COMPILE" \
            KBUILD_CFLAGS="-Wno-error" \
            LLVM=1 \
            modules 2>&1 | tail -5; then
            log_success "  $mod built successfully"
        else
            log_error "  $mod failed to build"
            failed+=("$mod")
        fi
    done

    if [[ ${#failed[@]} -gt 0 ]]; then
        log_error "Failed modules: ${failed[*]}"
        exit 1
    fi

    log_success "All modules built successfully"
}

# Test command
cmd_test() {
    validate_kernel

    log_step "Running tests..."

    # Build test module
    make -C "$KERNEL_SRC" M="$PROJECT_ROOT/testing" \
        ARCH="$KERNEL_ARCH" \
        CROSS_COMPILE="$CROSS_COMPILE" \
        modules

    # Run kselftests
    log_info "Running kselftests..."
    "$PROJECT_ROOT/testing/kselftest_runner.sh" \
        --kernel-src "$KERNEL_SRC" \
        --arch "$ARCH" \
        --cross-compile "$CROSS_COMPILE" \
        --run all

    # Run cargo tests for each module
    local modules=$(get_modules)
    for mod in $modules; do
        log_info "Running cargo tests for $mod..."
        cd "$PROJECT_ROOT/templates/$mod" && \
        RUSTFLAGS="-C panic=abort -C opt-level=1 -C debuginfo=2 -Z panic_abort_tests --cfg=kernel_module --cfg=target_arch=\"$KERNEL_ARCH\" --cfg=target_os=\"linux\"" \
        cargo test --target "$RUST_TARGET" \
            -Z build-std=core,alloc \
            -Z build-std-features=panic_immediate_abort \
            --manifest-path=Cargo.toml 2>&1 | tail -20
    done

    log_success "Tests completed"
}

# Check command
cmd_check() {
    log_step "Running code quality checks..."

    local modules=$(get_modules)
    local failed=()

    for mod in $modules; do
        log_info "Checking $mod..."

        cd "$PROJECT_ROOT/templates/$mod"

        # cargo check
        if ! cargo check --target "$RUST_TARGET" \
            -Z build-std=core,alloc \
            -Z build-std-features=panic_immediate_abort \
            --manifest-path=Cargo.toml 2>&1 | tail -5; then
            failed+=("$mod (check)")
        fi

        # cargo clippy
        if ! cargo clippy --target "$RUST_TARGET" \
            -Z build-std=core,alloc \
            -Z build-std-features=panic_immediate_abort \
            --manifest-path=Cargo.toml -- -D warnings 2>&1 | tail -5; then
            failed+=("$mod (clippy)")
        fi

        # cargo fmt
        if ! cargo fmt --check 2>&1 | tail -5; then
            failed+=("$mod (fmt)")
        fi
    done

    if [[ ${#failed[@]} -gt 0 ]]; then
        log_error "Failed checks: ${failed[*]}"
        exit 1
    fi

    log_success "All checks passed"
}

# Bindings command
cmd_bindings() {
    validate_kernel

    log_step "Generating bindgen bindings for $ARCH..."

    local modules=$(get_modules)
    for mod in $modules; do
        log_info "Generating bindings for $mod..."
        cd "$PROJECT_ROOT/templates/$mod" && \
        python3 "$PROJECT_ROOT/bindgen/generate_bindings.py" \
            --kernel-src "$KERNEL_SRC" \
            --kernel-out "$KERNEL_SRC" \
            --arch "$ARCH" \
            --cross-compile "$CROSS_COMPILE" \
            --output src/bindings.rs
    done

    log_success "Bindings generated"
}

# Sign command
cmd_sign() {
    log_step "Signing modules..."

    if [[ ! -f "$PROJECT_ROOT/signing/keys/signing_key.pem" ]]; then
        log_warn "Signing keys not found. Generating..."
        "$PROJECT_ROOT/signing/generate_keys.sh"
    fi

    local modules=$(get_modules)
    for mod in $modules; do
        local ko_files=("$PROJECT_ROOT/templates/$mod"/*.ko)
        if [[ -f "${ko_files[0]}" ]]; then
            for ko in "${ko_files[@]}"; do
                log_info "Signing $ko..."
                "$PROJECT_ROOT/signing/sign_module.sh" \
                    --key-dir "$PROJECT_ROOT/signing/keys" \
                    "$ko"
            done
        else
            log_warn "No .ko file found for $mod"
        fi
    done

    log_success "Modules signed"
}

# Clean command
cmd_clean() {
    log_step "Cleaning build artifacts..."

    local modules=$(get_modules)
    for mod in $modules; do
        log_info "Cleaning $mod..."
        make -C "$KERNEL_SRC" M="$PROJECT_ROOT/templates/$mod" \
            ARCH="$KERNEL_ARCH" \
            CROSS_COMPILE="$CROSS_COMPILE" \
            clean 2>/dev/null || true
        cd "$PROJECT_ROOT/templates/$mod" && cargo clean 2>/dev/null || true
    done

    # Clean testing
    make -C "$KERNEL_SRC" M="$PROJECT_ROOT/testing" \
        ARCH="$KERNEL_ARCH" \
        CROSS_COMPILE="$CROSS_COMPILE" \
        clean 2>/dev/null || true

    rm -rf "$PROJECT_ROOT/build" "$PROJECT_ROOT/target" "$PROJECT_ROOT/dist"

    log_success "Clean complete"
}

# Dist command
cmd_dist() {
    cmd_clean
    cmd_build
    cmd_sign

    log_step "Creating distribution package..."

    local version="1.0.0"
    local dist_dir="$PROJECT_ROOT/dist/rust-kernel-modules-$version-$ARCH"
    mkdir -p "$dist_dir"

    local modules=$(get_modules)
    for mod in $modules; do
        cp "$PROJECT_ROOT/templates/$mod"/*.ko "$dist_dir/" 2>/dev/null || true
    done

    tar -czf "$PROJECT_ROOT/dist/rust-kernel-modules-$version-$ARCH.tar.gz" -C "$PROJECT_ROOT/dist" "rust-kernel-modules-$version-$ARCH"
    sha256sum "$PROJECT_ROOT/dist/rust-kernel-modules-$version-$ARCH.tar.gz" > "$PROJECT_ROOT/dist/rust-kernel-modules-$version-$ARCH.tar.gz.sha256"

    log_success "Distribution package created: $PROJECT_ROOT/dist/rust-kernel-modules-$version-$ARCH.tar.gz"
}

# QEMU command
cmd_qemu() {
    validate_kernel

    log_step "Starting QEMU for $ARCH..."

    "$PROJECT_ROOT/debugging/qemu_debug.sh" \
        --arch "$ARCH" \
        --kernel-src "$KERNEL_SRC"
}

# KGDB command
cmd_kgdb() {
    validate_kernel

    if [[ -z "$MODULE" ]]; then
        log_error "Module required for KGDB script generation. Use --module <module.ko>"
        exit 1
    fi

    log_step "Generating KGDB script for $MODULE..."

    "$PROJECT_ROOT/debugging/kgdb_setup.sh" \
        --kernel-src "$KERNEL_SRC" \
        --gen-gdb-script "$MODULE"
}

# CI command
cmd_ci() {
    log_step "Running CI pipeline locally..."

    cmd_check
    cmd_test
    cmd_build

    log_success "CI pipeline completed successfully"
}

# Main command dispatch
case "$COMMAND" in
    setup)
        cmd_setup
        ;;
    new-module)
        cmd_new_module "${1:-driver}"
        ;;
    build)
        cmd_build
        ;;
    test)
        cmd_test
        ;;
    check)
        cmd_check
        ;;
    bindings)
        cmd_bindings
        ;;
    sign)
        cmd_sign
        ;;
    clean)
        cmd_clean
        ;;
    dist)
        cmd_dist
        ;;
    qemu)
        cmd_qemu
        ;;
    kgdb)
        cmd_kgdb
        ;;
    ci)
        cmd_ci
        ;;
    help|--help|-h)
        usage
        ;;
    *)
        log_error "Unknown command: $COMMAND"
        usage
        exit 1
        ;;
esac