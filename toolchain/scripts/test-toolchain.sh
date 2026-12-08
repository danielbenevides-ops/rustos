#!/bin/bash
# RustOS Cross-Compilation Toolchain Test Script
# Tests all components of the cross-compilation toolchain

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TOOLCHAIN_ROOT="$(dirname "$SCRIPT_DIR")"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[PASS]${NC} $*"; }
log_warning() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[FAIL]${NC} $*"; }

TARGETS=("x86_64" "aarch64" "riscv64" "ppc64le" "s390x")
TESTS_PASSED=0
TESTS_FAILED=0

run_test() {
    local test_name=$1
    local test_cmd=$2

    log_info "Running: $test_name"
    if eval "$test_cmd" > /dev/null 2>&1; then
        log_success "$test_name"
        ((TESTS_PASSED++))
        return 0
    else
        log_error "$test_name"
        ((TESTS_FAILED++))
        return 1
    fi
}

test_target() {
    local target=$1
    log_info "=== Testing target: $target ==="

    # Setup environment
    source "$SCRIPT_DIR/setup-env.sh" "$target"

    # Test 1: Check sysroot exists
    run_test "Sysroot exists" "[[ -d \"$SYSROOT_DIR\" ]]"

    # Test 2: Check C compiler
    run_test "C compiler exists" "command -v $CC"
    run_test "C compiler works" "echo 'int main() { return 0; }' | $CC -x c - -o /tmp/test_$target && $QEMU_ARCH /tmp/test_$target"

    # Test 3: Check C++ compiler
    run_test "C++ compiler exists" "command -v $CXX"
    run_test "C++ compiler works" "echo 'int main() { return 0; }' | $CXX -x c++ - -o /tmp/test_$target && $QEMU_ARCH /tmp/test_$target"

    # Test 4: Check ar
    run_test "ar exists" "command -v $AR"

    # Test 5: Check pkg-config wrapper
    run_test "pkg-config wrapper exists" "[[ -f \"$TOOLCHAIN_ROOT/pkgconfig/pkg-config-$target.sh\" ]]"
    run_test "pkg-config wrapper executable" "[[ -x \"$TOOLCHAIN_ROOT/pkgconfig/pkg-config-$target.sh\" ]]"

    # Test 6: Check CMake toolchain
    run_test "CMake toolchain exists" "[[ -f \"$TOOLCHAIN_ROOT/cmake/toolchain-$target.cmake\" ]]"

    # Test 7: Check Cargo config
    run_test "Cargo config exists" "[[ -f \"$TOOLCHAIN_ROOT/cargo/config.toml\" ]]"

    # Test 8: Check QEMU
    run_test "QEMU exists" "command -v qemu-$target"

    # Test 9: Test Rust target (if rustup available)
    if command -v rustup &> /dev/null; then
        run_test "Rust target installed" "rustup target list --installed | grep -q $target"
    fi

    # Test 10: Test static linking
    run_test "Static linking works" "echo 'int main() { return 0; }' | $CC -static -x c - -o /tmp/test_static_$target && $QEMU_ARCH /tmp/test_static_$target"

    # Cleanup
    rm -f /tmp/test_$target /tmp/test_static_$target

    log_info "=== Target $target testing complete ==="
    echo
}

# Main
log_info "Starting RustOS Cross-Compilation Toolchain Tests"
log_info "Toolchain root: $TOOLCHAIN_ROOT"
echo

# Check if toolchain is built
if [[ ! -d "$TOOLCHAIN_ROOT/install" ]]; then
    log_error "Toolchain not built. Run ./scripts/build-toolchain.sh first"
    exit 1
fi

# Test all targets
for target in "${TARGETS[@]}"; do
    if [[ -d "$TOOLCHAIN_ROOT/install/sysroot/$target" ]]; then
        test_target "$target"
    else
        log_warning "Skipping $target (sysroot not found)"
    fi
done

# Summary
echo
log_info "=== Test Summary ==="
log_success "Passed: $TESTS_PASSED"
if [[ $TESTS_FAILED -gt 0 ]]; then
    log_error "Failed: $TESTS_FAILED"
    exit 1
else
    log_success "All tests passed!"
    exit 0
fi