#!/bin/bash
# Run all tests
# Usage: ./scripts/test_all.sh [kernel_dir]

set -e

KDIR="${1:-/lib/modules/$(uname -r)/build}"
export KDIR

echo "Testing with kernel: $KDIR"
echo "=========================="

# Run ktest
echo "Running ktest..."
make ktest

# Run kselftest
echo "Running kselftest..."
make kselftest

# Run cargo tests
echo "Running cargo tests..."
cargo test --workspace

echo "=========================="
echo "All tests passed!"