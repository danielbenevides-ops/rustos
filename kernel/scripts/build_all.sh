#!/bin/bash
# Build all architectures and run tests
# Usage: ./scripts/build_all.sh [kernel_dir]

set -e

KDIR="${1:-/lib/modules/$(uname -r)/build}"
export KDIR

echo "Building for kernel: $KDIR"
echo "=========================="

# Build native
echo "Building x86_64..."
make modules

# Cross-compile ARM64
if command -v aarch64-linux-gnu-gcc &> /dev/null; then
    echo "Building aarch64..."
    make cross-aarch64
else
    echo "Skipping aarch64 (cross-compiler not found)"
fi

# Cross-compile RISC-V
if command -v riscv64-linux-gnu-gcc &> /dev/null; then
    echo "Building riscv64..."
    make cross-riscv64
else
    echo "Skipping riscv64 (cross-compiler not found)"
fi

echo "=========================="
echo "Build complete!"
echo "Artifacts in build/target/"