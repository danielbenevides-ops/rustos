#!/bin/bash
# RUSTOS QEMU Boot Test Runner
# 
# This script runs the QEMU boot tests for RUSTOS ISO images.
# 
# IMPORTANT: Requires Linux host with KVM support for hardware acceleration.
# On Windows, QEMU will fall back to TCG (software emulation) which is
# significantly slower and may not pass all tests due to timing issues.
#
# Usage: ./run_boot_test.sh [options] <profile> <iso_path>
#
# Profiles:
#   test-minimal  - Minimal test (1 package)
#   base          - Base system (23 packages)  
#   desktop       - Desktop environment (49 packages)
#   all           - Run all available profiles
#
# Options:
#   -m, --memory MB     Memory in MB (default: 2048)
#   -c, --cpus N        Number of CPUs (default: 2)
#   --no-kvm            Disable KVM acceleration
#   --vnc               Enable VNC for screenshots (port 5900)
#   -o, --output DIR    Output directory (default: test-results)
#   -l, --log-level     Log level: trace, debug, info, warn, error (default: info)
#   -h, --help          Show this help

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
CARGO_BIN="$PROJECT_ROOT/tests/integration/qemu/target/release/rustos-qemu-test"

# Default values
MEMORY_MB=2048
CPUS=2
NO_KVM=false
ENABLE_VNC=false
OUTPUT_DIR="test-results"
LOG_LEVEL="info"
PROFILE=""
ISO_PATH=""

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

print_help() {
    cat << EOF
RUSTOS QEMU Boot Test Runner

IMPORTANT: Requires Linux host with KVM support for hardware acceleration.
On Windows, QEMU will fall back to TCG (software emulation) which is
significantly slower and may not pass all tests due to timing issues.

Usage: $0 [options] <profile> [iso_path]

Profiles:
  test-minimal  - Minimal test (1 package)
  base          - Base system (23 packages)  
  desktop       - Desktop environment (49 packages)
  all           - Run all available profiles (requires --minimal-iso, --base-iso, --desktop-iso)

Options:
  -m, --memory MB       Memory in MB (default: 2048)
  -c, --cpus N          Number of CPUs (default: 2)
  --no-kvm              Disable KVM acceleration
  --vnc                 Enable VNC for screenshots (port 5900)
  -o, --output DIR      Output directory (default: test-results)
  -l, --log-level LEVEL Log level: trace, debug, info, warn, error (default: info)
      --minimal-iso     Path to minimal ISO (for 'all' profile)
      --base-iso        Path to base ISO (for 'all' profile)
      --desktop-iso     Path to desktop ISO (for 'all' profile)
  -h, --help            Show this help

Examples:
  $0 test-minimal rustos-test-minimal.iso
  $0 base rustos-base.iso --vnc
  $0 desktop rustos-desktop.iso -m 4096 -c 4
  $0 all --minimal-iso rustos-test-minimal.iso --base-iso rustos-base.iso --desktop-iso rustos-desktop.iso

Environment Variables:
  RUSTOS_QEMU_MEMORY    Default memory in MB
  RUSTOS_QEMU_CPUS      Default CPU count
  RUSTOS_QEMU_NO_KVM    Set to 1 to disable KVM
  RUSTOS_QEMU_VNC       Set to 1 to enable VNC
  RUSTOS_TEST_OUTPUT    Default output directory

EOF
}

log_info() {
    echo -e "${BLUE}[INFO]${NC} $*"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $*"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $*"
}

log_success() {
    echo -e "${GREEN}[SUCCESS]${NC} $*"
}

check_kvm() {
    if [[ "$OSTYPE" == "linux-gnu"* ]]; then
        if [[ -e /dev/kvm ]]; then
            log_info "KVM device found: /dev/kvm"
            if [[ -r /dev/kvm && -w /dev/kvm ]]; then
                log_info "KVM access: OK"
                return 0
            else
                log_warn "KVM device exists but not accessible (permission issue)"
                log_warn "Run: sudo usermod -aG kvm \$USER && newgrp kvm"
                return 1
            fi
        else
            log_warn "KVM device not found: /dev/kvm"
            log_warn "Install KVM: sudo apt-get install qemu-kvm libvirt-daemon-system"
            return 1
        fi
    elif [[ "$OSTYPE" == "msys" || "$OSTYPE" == "cygwin" || "$OSTYPE" == "win32" ]]; then
        log_warn "Running on Windows - KVM acceleration NOT available"
        log_warn "QEMU will use TCG (software emulation) - significantly slower"
        return 1
    else
        log_warn "Unknown OS: $OSTYPE - assuming no KVM"
        return 1
    fi
}

build_test_binary() {
    log_info "Building test binary..."
    cd "$PROJECT_ROOT/tests/integration/qemu"
    cargo build --release --bin rustos-qemu-test 2>&1 | tail -20
    if [[ ! -f "$CARGO_BIN" ]]; then
        log_error "Build failed - binary not found at $CARGO_BIN"
        exit 1
    fi
    log_success "Build complete: $CARGO_BIN"
}

run_test() {
    local profile="$1"
    local iso="$2"
    local extra_args=()

    if [[ ! -f "$iso" ]]; then
        log_error "ISO not found: $iso"
        return 1
    fi

    local profile_dir="$OUTPUT_DIR/$profile"
    mkdir -p "$profile_dir"

    local args=(
        --memory "$MEMORY_MB"
        --cpus "$CPUS"
        --log-level "$LOG_LEVEL"
        --output "$profile_dir"
    )

    if [[ "$NO_KVM" == "true" ]]; then
        args+=(--no-kvm)
    fi

    if [[ "$ENABLE_VNC" == "true" ]]; then
        args+=(--vnc)
    fi

    log_info "Running $profile test with ISO: $iso"
    log_info "Output directory: $profile_dir"
    log_info "QEMU args: memory=${MEMORY_MB}MB cpus=$CPUS kvm=$([[ "$NO_KVM" != "true" ]] && echo "enabled" || echo "disabled") vnc=$ENABLE_VNC"

    "$CARGO_BIN" "$profile" --iso "$iso" "${args[@]}"
    local result=$?

    if [[ $result -eq 0 ]]; then
        log_success "$profile test PASSED"
        log_info "JUnit XML: $profile_dir/junit-${profile}.xml"
    else
        log_error "$profile test FAILED (exit code: $result)"
        log_info "Check logs: $profile_dir/"
    fi

    return $result
}

run_all_tests() {
    local minimal_iso="${MINIMAL_ISO:-}"
    local base_iso="${BASE_ISO:-}"
    local desktop_iso="${DESKTOP_ISO:-}"

    local failed=0

    if [[ -n "$minimal_iso" && -f "$minimal_iso" ]]; then
        run_test "test-minimal" "$minimal_iso" || failed=1
    else
        log_warn "Skipping test-minimal: ISO not provided or not found"
    fi

    if [[ -n "$base_iso" && -f "$base_iso" ]]; then
        run_test "base" "$base_iso" || failed=1
    else
        log_warn "Skipping base: ISO not provided or not found"
    fi

    if [[ -n "$desktop_iso" && -f "$desktop_iso" ]]; then
        run_test "desktop" "$desktop_iso" || failed=1
    else
        log_warn "Skipping desktop: ISO not provided or not found"
    fi

    if [[ -f "$OUTPUT_DIR/junit-combined.xml" ]]; then
        log_info "Combined JUnit XML: $OUTPUT_DIR/junit-combined.xml"
    fi

    return $failed
}

# Parse arguments
MINIMAL_ISO=""
BASE_ISO=""
DESKTOP_ISO=""

while [[ $# -gt 0 ]]; do
    case $1 in
        -m|--memory)
            MEMORY_MB="$2"
            shift 2
            ;;
        -c|--cpus)
            CPUS="$2"
            shift 2
            ;;
        --no-kvm)
            NO_KVM=true
            shift
            ;;
        --vnc)
            ENABLE_VNC=true
            shift
            ;;
        -o|--output)
            OUTPUT_DIR="$2"
            shift 2
            ;;
        -l|--log-level)
            LOG_LEVEL="$2"
            shift 2
            ;;
        --minimal-iso)
            MINIMAL_ISO="$2"
            shift 2
            ;;
        --base-iso)
            BASE_ISO="$2"
            shift 2
            ;;
        --desktop-iso)
            DESKTOP_ISO="$2"
            shift 2
            ;;
        -h|--help)
            print_help
            exit 0
            ;;
        test-minimal|base|desktop|all)
            PROFILE="$1"
            shift
            if [[ "$PROFILE" != "all" && $# -gt 0 && ! "$1" =~ ^- ]]; then
                ISO_PATH="$1"
                shift
            fi
            ;;
        *)
            log_error "Unknown option: $1"
            print_help
            exit 1
            ;;
    esac
done

# Override from environment
MEMORY_MB="${RUSTOS_QEMU_MEMORY:-$MEMORY_MB}"
CPUS="${RUSTOS_QEMU_CPUS:-$CPUS}"
NO_KVM="${RUSTOS_QEMU_NO_KVM:-$NO_KVM}"
ENABLE_VNC="${RUSTOS_QEMU_VNC:-$ENABLE_VNC}"
OUTPUT_DIR="${RUSTOS_TEST_OUTPUT:-$OUTPUT_DIR}"

# Check profile
if [[ -z "$PROFILE" ]]; then
    log_error "No profile specified"
    print_help
    exit 1
fi

# Print system info
log_info "RUSTOS QEMU Boot Test Runner"
log_info "Profile: $PROFILE"
log_info "Host OS: $OSTYPE"
check_kvm

# Build binary
build_test_binary

# Run tests
case "$PROFILE" in
    test-minimal)
        if [[ -z "$ISO_PATH" ]]; then
            log_error "ISO path required for test-minimal profile"
            exit 1
        fi
        run_test "test-minimal" "$ISO_PATH"
        ;;
    base)
        if [[ -z "$ISO_PATH" ]]; then
            log_error "ISO path required for base profile"
            exit 1
        fi
        run_test "base" "$ISO_PATH"
        ;;
    desktop)
        if [[ -z "$ISO_PATH" ]]; then
            log_error "ISO path required for desktop profile"
            exit 1
        fi
        run_test "desktop" "$ISO_PATH"
        ;;
    all)
        run_all_tests
        ;;
    *)
        log_error "Unknown profile: $PROFILE"
        exit 1
        ;;
esac

exit $?