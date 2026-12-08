#!/bin/bash
# Build script for rustos userspace

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

log_info() {
    echo -e "${GREEN}[INFO]${NC} $1"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

# Packages to build in order (dependencies first)
PACKAGES=(
    "rustos-libc"
    "rustos-coreutils"
    "rustos-shell"
    "rustos-init"
    "rustos-login-tools"
    "rustos-network-tools"
    "rustos-compression"
    "rustos-archive"
    "rustos-fs-tools"
)

build_package() {
    local pkg="$1"
    log_info "Building $pkg..."
    
    if [ -d "$pkg" ] && [ -f "$pkg/Cargo.toml" ]; then
        cd "$pkg"
        cargo build --release
        cd ..
        log_info "$pkg built successfully"
    else
        log_error "Package $pkg not found or missing Cargo.toml"
        return 1
    fi
}

build_all() {
    log_info "Building all packages..."
    
    for pkg in "${PACKAGES[@]}"; do
        build_package "$pkg" || {
            log_error "Failed to build $pkg"
            exit 1
        }
    done
    
    log_info "All packages built successfully!"
}

build_xbps() {
    local pkg="$1"
    log_info "Building $pkg with xbps-src..."
    
    ./xbps-src-rust/xbps-rust.sh build "$pkg" || {
        log_error "Failed to build $pkg with xbps-src"
        exit 1
    }
}

build_all_xbps() {
    log_info "Building all packages with xbps-src..."
    
    for pkg in "${PACKAGES[@]}"; do
        build_xbps "$pkg" || {
            log_error "Failed to build $pkg with xbps-src"
            exit 1
        }
    done
    
    log_info "All packages built successfully with xbps-src!"
}

install_xbps() {
    local pkg="$1"
    log_info "Installing $pkg to masterdir..."
    
    ./xbps-src-rust/xbps-rust.sh install "$pkg" || {
        log_error "Failed to install $pkg"
        exit 1
    }
}

install_all_xbps() {
    log_info "Installing all packages to masterdir..."
    
    for pkg in "${PACKAGES[@]}"; do
        install_xbps "$pkg" || {
            log_error "Failed to install $pkg"
            exit 1
        }
    done
    
    log_info "All packages installed successfully!"
}

clean_all() {
    log_info "Cleaning all build artifacts..."
    
    for pkg in "${PACKAGES[@]}"; do
        if [ -d "$pkg" ]; then
            cd "$pkg"
            cargo clean
            cd ..
        fi
    done
    
    # Clean xbps build directories
    rm -rf xbps-src-rust/builddir
    rm -rf xbps-src-rust/destdir
    
    log_info "Clean complete!"
}

run_tests() {
    log_info "Running tests..."
    
    for pkg in "${PACKAGES[@]}"; do
        if [ -d "$pkg" ] && [ -f "$pkg/Cargo.toml" ]; then
            log_info "Testing $pkg..."
            cd "$pkg"
            cargo test --release
            cd ..
        fi
    done
    
    log_info "All tests passed!"
}

show_help() {
    cat <<EOF
Usage: $0 <command> [package]

Commands:
    build [pkg]       Build all packages or specific package with cargo
    build-xbps [pkg]  Build all packages or specific package with xbps-src
    install-xbps [pkg] Install all packages or specific package to masterdir
    test              Run tests for all packages
    clean             Clean all build artifacts
    help              Show this help

Examples:
    $0 build                    # Build all packages
    $0 build rustos-shell       # Build only rustos-shell
    $0 build-xbps               # Build all packages with xbps-src
    $0 install-xbps             # Install all packages to masterdir
    $0 test                     # Run tests
    $0 clean                    # Clean build artifacts
EOF
}

# Main
case "${1:-help}" in
    build)
        if [ -n "$2" ]; then
            build_package "$2"
        else
            build_all
        fi
        ;;
    build-xbps)
        if [ -n "$2" ]; then
            build_xbps "$2"
        else
            build_all_xbps
        fi
        ;;
    install-xbps)
        if [ -n "$2" ]; then
            install_xbps "$2"
        else
            install_all_xbps
        fi
        ;;
    test)
        run_tests
        ;;
    clean)
        clean_all
        ;;
    help|--help|-h)
        show_help
        ;;
    *)
        log_error "Unknown command: $1"
        show_help
        exit 1
        ;;
esac