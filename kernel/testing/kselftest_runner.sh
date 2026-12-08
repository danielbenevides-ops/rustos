#!/bin/bash
# Kselftest Runner for Rust Kernel Modules
# Integrates with Linux kernel's kselftest framework

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
KERNEL_SRC="${KERNEL_SRC:-/lib/modules/$(uname -r)/build}"
ARCH="${ARCH:-$(uname -m | sed 's/x86_64/x86_64/; s/aarch64/arm64/; s/riscv64/riscv/')}"
CROSS_COMPILE="${CROSS_COMPILE:-}"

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
Usage: $0 [OPTIONS] [TESTS...]

Run kselftests for Rust kernel modules.

Options:
    -k, --kernel-src DIR    Kernel source directory (default: $KERNEL_SRC)
    -a, --arch ARCH         Target architecture (default: $ARCH)
    -c, --cross-compile PFX Cross-compiler prefix (default: $CROSS_COMPILE)
    -j, --jobs N            Parallel jobs (default: nproc)
    -v, --verbose           Verbose output
    --install               Install tests to kernel tree
    --run                   Run installed tests
    --clean                 Clean test build
    -h, --help              Show this help

Tests:
    rust_kernel_tests       Run Rust kernel test module
    all                     Run all available tests

Examples:
    $0 --install                    # Install tests to kernel
    $0 --run rust_kernel_tests      # Run specific test
    $0 --run all                    # Run all tests
EOF
}

INSTALL=false
RUN=false
CLEAN=false
VERBOSE=false
JOBS="$(nproc)"
TESTS=()

while [[ $# -gt 0 ]]; do
    case $1 in
        -k|--kernel-src)
            KERNEL_SRC="$2"
            shift 2
            ;;
        -a|--arch)
            ARCH="$2"
            shift 2
            ;;
        -c|--cross-compile)
            CROSS_COMPILE="$2"
            shift 2
            ;;
        -j|--jobs)
            JOBS="$2"
            shift 2
            ;;
        -v|--verbose)
            VERBOSE=true
            shift
            ;;
        --install)
            INSTALL=true
            shift
            ;;
        --run)
            RUN=true
            shift
            ;;
        --clean)
            CLEAN=true
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            TESTS+=("$1")
            shift
            ;;
    esac
done

# Default to all tests if none specified
if [[ ${#TESTS[@]} -eq 0 ]]; then
    TESTS=("all")
fi

log_info "Kselftest Runner for Rust Kernel Modules"
log_info "Kernel: $KERNEL_SRC"
log_info "Arch: $ARCH"
log_info "Cross-compile: ${CROSS_COMPILE:-<native>}"
log_info "Tests: ${TESTS[*]}"

# Check kernel source
if [[ ! -d "$KERNEL_SRC" ]] || [[ ! -f "$KERNEL_SRC/Makefile" ]]; then
    log_error "Invalid kernel source: $KERNEL_SRC"
    exit 1
fi

# Map architecture
KERNEL_ARCH=$(echo "$ARCH" | sed 's/x86_64/x86/; s/aarch64/arm64/; s/riscv64/riscv/')

# Build test module
build_tests() {
    log_info "Building test modules..."
    make -C "$KERNEL_SRC" M="$PROJECT_ROOT/testing" \
        ARCH="$KERNEL_ARCH" \
        CROSS_COMPILE="$CROSS_COMPILE" \
        -j"$JOBS" \
        modules
}

# Install tests to kernel tree
install_tests() {
    log_info "Installing tests to kernel tree..."
    local kselftest_dir="$KERNEL_SRC/tools/testing/selftests/rust"

    # Create directory
    mkdir -p "$kselftest_dir"

    # Copy test module
    find "$PROJECT_ROOT/testing" -name "*.ko" -exec cp {} "$kselftest_dir/" \;

    # Create test runner script
    cat > "$kselftest_dir/run_tests.sh" <<'RUNEOF'
#!/bin/bash
# Rust Kernel Module Kselftest Runner

set -euo pipefail

TEST_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MODULES_DIR="$TEST_DIR"

# Load test module
for ko in "$MODULES_DIR"/*.ko; do
    [[ -f "$ko" ]] || continue
    echo "Loading $ko..."
    insmod "$ko" 2>/dev/null || true
done

# Check dmesg for test results
sleep 2
dmesg -T | grep -E "(rust_kernel_tests|Test Summary|\[PASS\]|\[FAIL\])" || true

# Unload modules
for ko in "$MODULES_DIR"/*.ko; do
    [[ -f "$ko" ]] || continue
    mod=$(basename "$ko" .ko)
    echo "Unloading $mod..."
    rmmod "$mod" 2>/dev/null || true
done
RUNEOF
    chmod +x "$kselftest_dir/run_tests.sh"

    # Create Makefile for kselftest
    cat > "$kselftest_dir/Makefile" <<'MAKEEOF'
# Kselftest Makefile for Rust Kernel Modules

obj-$(CONFIG_RUST_KERNEL_TESTS) += rust_kernel_tests.o

all:
	$(MAKE) -C $(KERNEL_SRC) M=$(CURDIR) modules

install:
	@echo "Tests installed to $(CURDIR)"

clean:
	$(MAKE) -C $(KERNEL_SRC) M=$(CURDIR) clean

run_tests:
	./run_tests.sh

.PHONY: all install clean run_tests
MAKEEOF

    log_success "Tests installed to $kselftest_dir"
}

# Run tests
run_tests() {
    log_info "Running kselftests..."

    for test in "${TESTS[@]}"; do
        case "$test" in
            rust_kernel_tests|all)
                log_info "Running rust_kernel_tests..."
                make -C "$KERNEL_SRC" M="$PROJECT_ROOT/testing" \
                    ARCH="$KERNEL_ARCH" \
                    CROSS_COMPILE="$CROSS_COMPILE" \
                    modules

                # Load and run
                local ko_file="$PROJECT_ROOT/testing/rust_kernel_tests.ko"
                if [[ -f "$ko_file" ]]; then
                    log_info "Loading test module..."
                    sudo insmod "$ko_file" 2>/dev/null || log_warn "Module may already be loaded"

                    sleep 2

                    log_info "Test output:"
                    dmesg -T | grep -E "(rust_kernel_tests|Test Summary|\[PASS\]|\[FAIL\]|\[SKIP\])" | tail -30

                    log_info "Unloading test module..."
                    sudo rmmod rust_kernel_tests 2>/dev/null || true
                else
                    log_error "Test module not found: $ko_file"
                fi
                ;;
            *)
                log_warn "Unknown test: $test"
                ;;
        esac
    done
}

# Clean build
clean_tests() {
    log_info "Cleaning test build..."
    make -C "$KERNEL_SRC" M="$PROJECT_ROOT/testing" \
        ARCH="$KERNEL_ARCH" \
        CROSS_COMPILE="$CROSS_COMPILE" \
        clean
}

# Main execution
if [[ "$CLEAN" == true ]]; then
    clean_tests
fi

if [[ "$INSTALL" == true ]]; then
    build_tests
    install_tests
fi

if [[ "$RUN" == true ]]; then
    build_tests
    run_tests
fi

# Default: build and run if neither install nor run specified
if [[ "$INSTALL" == false && "$RUN" == false && "$CLEAN" == false ]]; then
    build_tests
    run_tests
fi

log_success "Done!"