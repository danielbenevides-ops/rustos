#!/bin/bash
#
# RustOS Cross-Compilation Toolchain Environment Setup
# Source this script: source H:/rustos/toolchain/scripts/setup_env.sh
#

# Default toolchain root (can be overridden by setting RUSTOS_TOOLCHAIN_ROOT before sourcing)
RUSTOS_TOOLCHAIN_ROOT="${RUSTOS_TOOLCHAIN_ROOT:-/mnt/c/rustos/toolchain}"

# Convert Windows path to WSL path if needed
if [[ "$RUSTOS_TOOLCHAIN_ROOT" == *:*\\* ]]; then
    # Windows path like H:\rustos\toolchain
    RUSTOS_TOOLCHAIN_ROOT="$(wslpath -u "$RUSTOS_TOOLCHAIN_ROOT")"
fi

if [[ ! -d "$RUSTOS_TOOLCHAIN_ROOT" ]]; then
    echo "Error: Toolchain root not found: $RUSTOS_TOOLCHAIN_ROOT"
    return 1 2>/dev/null || exit 1
fi

# Toolchain paths
export RUSTOS_TOOLCHAIN_ROOT
export RUSTOS_TOOLCHAINS_DIR="$RUSTOS_TOOLCHAIN_ROOT/toolchains"
export RUSTOS_SYSROOTS_DIR="$RUSTOS_TOOLCHAIN_ROOT/sysroots"
export RUSTOS_CMAKE_DIR="$RUSTOS_TOOLCHAIN_ROOT/cmake"
export RUSTOS_QEMU_DIR="$RUSTOS_TOOLCHAIN_ROOT/toolchains/qemu"
export RUSTOS_CARGO_HOME="$RUSTOS_TOOLCHAIN_ROOT/cargo"
export RUSTOS_RUSTUP_HOME="$RUSTOS_TOOLCHAIN_ROOT/rustup"

# Add to PATH
export PATH="$RUSTOS_CARGO_HOME/bin:$RUSTOS_QEMU_DIR/bin:$RUSTOS_QEMU_DIR/wrappers:$PATH"

# Rust environment
export RUSTUP_HOME="$RUSTOS_RUSTUP_HOME"
export CARGO_HOME="$RUSTOS_CARGO_HOME"

# Source cargo env if exists
if [[ -f "$RUSTOS_CARGO_HOME/env" ]]; then
    source "$RUSTOS_CARGO_HOME/env"
fi

# Helper functions
rustos_targets=("x86_64" "aarch64" "riscv64" "ppc64le" "s390x")

rustos_get_triple() {
    case "$1" in
        x86_64) echo "x86_64-linux-musl" ;;
        aarch64) echo "aarch64-linux-musl" ;;
        riscv64) echo "riscv64-linux-musl" ;;
        ppc64le) echo "powerpc64le-linux-musl" ;;
        s390x) echo "s390x-linux-musl" ;;
        *) echo "$1" ;;
    esac
}

rustos_get_rust_target() {
    case "$1" in
        x86_64) echo "x86_64-unknown-linux-musl" ;;
        aarch64) echo "aarch64-unknown-linux-musl" ;;
        riscv64) echo "riscv64gc-unknown-linux-musl" ;;
        ppc64le) echo "powerpc64le-unknown-linux-musl" ;;
        s390x) echo "s390x-unknown-linux-musl" ;;
        *) echo "$1" ;;
    esac
}

rustos_get_qemu_arch() {
    case "$1" in
        x86_64) echo "x86_64" ;;
        aarch64) echo "aarch64" ;;
        riscv64) echo "riscv64" ;;
        ppc64le) echo "ppc64le" ;;
        s390x) echo "s390x" ;;
        *) echo "$1" ;;
    esac
}

rustos_set_target_env() {
    local target="$1"
    local triple=$(rustos_get_triple "$target")
    local rust_target=$(rustos_get_rust_target "$target")
    local qemu_arch=$(rustos_get_qemu_arch "$target")
    local sysroot="$RUSTOS_SYSROOTS_DIR/$triple"
    local toolchain="$RUSTOS_TOOLCHAINS_DIR/$triple"

    export RUSTOS_TARGET="$target"
    export RUSTOS_TRIPLE="$triple"
    export RUSTOS_RUST_TARGET="$rust_target"
    export RUSTOS_QEMU_ARCH="$qemu_arch"
    export RUSTOS_SYSROOT="$sysroot"
    export RUSTOS_TOOLCHAIN="$toolchain"
    export CC="$toolchain/bin/${triple}-gcc"
    export CXX="$toolchain/bin/${triple}-g++"
    export AR="$toolchain/bin/${triple}-ar"
    export STRIP="$toolchain/bin/${triple}-strip"
    export RANLIB="$toolchain/bin/${triple}-ranlib"
    export PKG_CONFIG_SYSROOT_DIR="$sysroot"
    export PKG_CONFIG_LIBDIR="$sysroot/usr/lib/pkgconfig:$sysroot/usr/share/pkgconfig:$sysroot/lib/pkgconfig"

    echo "Environment set for target: $target ($triple)"
    echo "  Sysroot: $sysroot"
    echo "  Toolchain: $toolchain"
    echo "  Rust target: $rust_target"
    echo "  QEMU arch: $qemu_arch"
}

rustos_cargo() {
    local target="$1"
    shift
    local rust_target=$(rustos_get_rust_target "$target")
    local triple=$(rustos_get_triple "$target")
    local qemu_arch=$(rustos_get_qemu_arch "$target")
    local toolchain="$RUSTOS_TOOLCHAINS_DIR/$triple"
    local qemu_wrapper="$RUSTOS_QEMU_DIR/wrappers/qemu-${qemu_arch}-user"

    # Set target-specific cargo env vars
    local target_uc=$(echo "$rust_target" | tr '.-' '_' | tr 'a-z' 'A-Z')
    export "CARGO_TARGET_${target_uc}_LINKER=$toolchain/bin/${triple}-gcc"
    export "CARGO_TARGET_${target_uc}_RUNNER=$qemu_wrapper"
    export "CARGO_TARGET_${target_uc}_RUSTFLAGS=-C target-feature=+crt-static -C link-arg=-static"

    cargo "$@" --target "$rust_target"
}

rustos_cmake() {
    local target="$1"
    local src_dir="${2:-.}"
    local build_dir="${3:-build_$target}"
    local build_type="${4:-Release}"
    shift 4
    local extra_args=("$@")

    local triple=$(rustos_get_triple "$target")
    local toolchain_file="$RUSTOS_CMAKE_DIR/${triple}.cmake"

    if [[ ! -f "$toolchain_file" ]]; then
        echo "Error: Toolchain file not found: $toolchain_file"
        return 1
    fi

    cmake -DCMAKE_TOOLCHAIN_FILE="$toolchain_file" \
          -DCMAKE_BUILD_TYPE="$build_type" \
          -B "$build_dir" \
          "$src_dir" \
          "${extra_args[@]}"
}

rustos_qemu() {
    local target="$1"
    shift
    local qemu_arch=$(rustos_get_qemu_arch "$target")
    local qemu_wrapper="$RUSTOS_QEMU_DIR/wrappers/qemu-${qemu_arch}-user"

    if [[ ! -x "$qemu_wrapper" ]]; then
        echo "Error: QEMU wrapper not found: $qemu_wrapper"
        return 1
    fi

    "$qemu_wrapper" "$@"
}

rustos_info() {
    echo "=== RustOS Cross-Compilation Toolchain ==="
    echo "Root: $RUSTOS_TOOLCHAIN_ROOT"
    echo ""
    echo "Available targets:"
    for target in "${rustos_targets[@]}"; do
        local triple=$(rustos_get_triple "$target")
        local rust_target=$(rustos_get_rust_target "$target")
        local sysroot="$RUSTOS_SYSROOTS_DIR/$triple"
        local toolchain="$RUSTOS_TOOLCHAINS_DIR/$triple"

        local status="✓"
        if [[ ! -d "$sysroot" || ! -d "$toolchain" ]]; then
            status="✗"
        fi
        echo "  $status $target -> $triple ($rust_target)"
    done
    echo ""
    echo "Available functions:"
    echo "  rustos_set_target_env <target>     # Set environment for target"
    echo "  rustos_cargo <target> <args>       # Run cargo for target"
    echo "  rustos_cmake <target> [src] [build] [type] [args]  # Run cmake for target"
    echo "  rustos_qemu <target> <binary> [args]  # Run binary with QEMU"
    echo "  rustos_info                        # Show this info"
    echo ""
    echo "Example usage:"
    echo "  rustos_set_target_env aarch64"
    echo "  rustos_cargo aarch64 build --release"
    echo "  rustos_cmake aarch64 .. build_aarch64 Release"
    echo "  rustos_qemu aarch64 ./target/aarch64-unknown-linux-musl/release/myapp"
}

# Show info on source
rustos_info