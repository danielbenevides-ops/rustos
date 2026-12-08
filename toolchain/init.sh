#!/bin/bash
# RustOS Cross-Compilation Toolchain Initialization Script
# Run this after cloning to set up the toolchain

set -euo pipefail

TOOLCHAIN_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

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

log_info "Initializing RustOS Cross-Compilation Toolchain"
log_info "Toolchain root: $TOOLCHAIN_ROOT"

# Make scripts executable
log_info "Making scripts executable..."
chmod +x "$TOOLCHAIN_ROOT/scripts"/*.sh
chmod +x "$TOOLCHAIN_ROOT/pkgconfig"/*.sh
chmod +x "$TOOLCHAIN_ROOT/examples"/*.sh

# Create necessary directories
log_info "Creating directory structure..."
mkdir -p "$TOOLCHAIN_ROOT/build"
mkdir -p "$TOOLCHAIN_ROOT/install"
mkdir -p "$TOOLCHAIN_ROOT/src"
mkdir -p "$TOOLCHAIN_ROOT/target"

# Verify structure
log_info "Verifying directory structure..."
for dir in musl-cross llvm gcc rust sysroot qemu cargo pkgconfig cmake ci scripts targets examples; do
    if [[ -d "$TOOLCHAIN_ROOT/$dir" ]]; then
        log_success "  $dir/"
    else
        log_warning "  $dir/ (missing)"
    fi
done

# Check for required tools
log_info "Checking for required tools..."
for tool in git wget curl cmake make; do
    if command -v "$tool" &> /dev/null; then
        log_success "  $tool: $(command -v "$tool")"
    else
        log_warning "  $tool: NOT FOUND"
    fi
done

# Check for optional tools
log_info "Checking for optional tools..."
for tool in rustup cargo qemu-x86_64 ninja pkg-config; do
    if command -v "$tool" &> /dev/null; then
        log_success "  $tool: $(command -v "$tool")"
    else
        log_warning "  $tool: NOT FOUND (will be installed during build)"
    fi
done

# Check Docker
if command -v docker &> /dev/null; then
    log_success "  docker: $(command -v docker)"
    if command -v docker-compose &> /dev/null; then
        log_success "  docker-compose: $(command -v docker-compose)"
    else
        log_warning "  docker-compose: NOT FOUND"
    fi
else
    log_warning "  docker: NOT FOUND (required for containerized builds)"
fi

# Display next steps
echo
log_info "=== Next Steps ==="
echo
echo "1. Build the toolchain (Linux/WSL2 recommended):"
echo "   ./scripts/build-toolchain.sh"
echo
echo "2. Or build for a specific target:"
echo "   ./scripts/build-toolchain.sh x86_64"
echo
echo "3. Or use Docker:"
echo "   docker-compose build build-all"
echo
echo "4. Set up environment for a target:"
echo "   source scripts/setup-env.sh x86_64"
echo
echo "5. Test the toolchain:"
echo "   ./scripts/test-toolchain.sh"
echo
echo "6. Build examples:"
echo "   ./examples/build-examples.sh"
echo
echo "7. Read documentation:"
echo "   cat README.md"
echo

log_success "Initialization complete!"