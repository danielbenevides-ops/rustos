#!/bin/bash
# Build script for mkiso-rust

set -e

RELEASE=false
TEST=false
CLEAN=false
INSTALL=false
TARGET=""

while [[ $# -gt 0 ]]; do
    case $1 in
        --release)
            RELEASE=true
            shift
            ;;
        --test)
            TEST=true
            shift
            ;;
        --clean)
            CLEAN=true
            shift
            ;;
        --install)
            INSTALL=true
            shift
            ;;
        --target)
            TARGET="$2"
            shift 2
            ;;
        *)
            echo "Unknown option: $1"
            exit 1
            ;;
    esac
done

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CARGO_ARGS=()

if [[ "$CLEAN" == true ]]; then
    echo "Cleaning build artifacts..."
    cargo clean --manifest-path "$PROJECT_DIR/Cargo.toml"
    exit 0
fi

if [[ "$RELEASE" == true ]]; then
    CARGO_ARGS+=("--release")
fi

if [[ -n "$TARGET" ]]; then
    CARGO_ARGS+=("--target" "$TARGET")
fi

echo "Building mkiso-rust..."
echo "Cargo args: ${CARGO_ARGS[*]}"

cargo build --manifest-path "$PROJECT_DIR/Cargo.toml" "${CARGO_ARGS[@]}"

if [[ "$TEST" == true ]]; then
    echo "Running tests..."
    cargo test --manifest-path "$PROJECT_DIR/Cargo.toml" "${CARGO_ARGS[@]}"
fi

if [[ "$INSTALL" == true ]]; then
    echo "Installing..."
    cargo install --path "$PROJECT_DIR" "${CARGO_ARGS[@]}"
fi

echo "Build complete!"