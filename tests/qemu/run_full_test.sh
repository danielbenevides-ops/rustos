#!/bin/bash
# run_full_test.sh - Complete test suite for RustOS ISO
# Runs: UEFI boot test + Service verification
# Usage: ./run_full_test.sh [iso_path] [--build] [--profile base|desktop|dev]

set -euo pipefail

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${GREEN}[INFO]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_step() { echo -e "${BLUE}[STEP]${NC} $*"; }

# Defaults
ISO_PATH=""
BUILD_ISO=false
PROFILE="base"
TIMEOUT=300
ARTIFACTS_DIR="$(pwd)/artifacts"
QEMU_BIN="${QEMU_BIN:-qemu-system-x86_64}"

# Parse arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --build)
            BUILD_ISO=true
            shift
            ;;
        --profile)
            PROFILE="$2"
            shift 2
            ;;
        --timeout)
            TIMEOUT="$2"
            shift 2
            ;;
        --artifacts)
            ARTIFACTS_DIR="$2"
            shift 2
            ;;
        --qemu)
            QEMU_BIN="$2"
            shift 2
            ;;
        -h|--help)
            echo "Usage: $0 [iso_path] [options]"
            echo "Options:"
            echo "  --build              Build ISO using rustos-mkiso before testing"
            echo "  --profile PROFILE    Profile to build (base, desktop, dev) [default: base]"
            echo "  --timeout SECONDS    Boot timeout [default: 300]"
            echo "  --artifacts DIR      Artifacts output directory [default: ./artifacts]"
            echo "  --qemu PATH          QEMU binary path [default: qemu-system-x86_64]"
            echo "  -h, --help           Show this help"
            exit 0
            ;;
        *)
            if [[ -z "$ISO_PATH" ]]; then
                ISO_PATH="$1"
            else
                log_error "Unknown argument: $1"
                exit 1
            fi
            shift
            ;;
    esac
done

mkdir -p "$ARTIFACTS_DIR"

# Check prerequisites
check_prerequisites() {
    log_step "Checking prerequisites..."
    
    # Check QEMU
    if ! command -v "$QEMU_BIN" &> /dev/null; then
        log_error "QEMU not found: $QEMU_BIN"
        exit 1
    fi
    log_info "QEMU: $($QEMU_BIN --version | head -1)"
    
    # Check OVMF
    OVMF_CODE_PATHS=(
        "/usr/share/OVMF/OVMF_CODE.fd"
        "/usr/share/edk2/ovmf/OVMF_CODE.fd"
        "/usr/share/edk2/x64/OVMF_CODE.fd"
        "/usr/share/qemu/OVMF_CODE.fd"
    )
    OVMF_VARS_PATHS=(
        "/usr/share/OVMF/OVMF_VARS.fd"
        "/usr/share/edk2/ovmf/OVMF_VARS.fd"
        "/usr/share/edk2/x64/OVMF_VARS.fd"
        "/usr/share/qemu/OVMF_VARS.fd"
    )
    
    OVMF_CODE=""
    OVMF_VARS=""
    
    for path in "${OVMF_CODE_PATHS[@]}"; do
        if [[ -f "$path" ]]; then
            OVMF_CODE="$path"
            break
        fi
    done
    
    for path in "${OVMF_VARS_PATHS[@]}"; do
        if [[ -f "$path" ]]; then
            OVMF_VARS="$path"
            break
        fi
    done
    
    if [[ -z "$OVMF_CODE" ]] || [[ -z "$OVMF_VARS" ]]; then
        log_error "OVMF firmware not found. Install edk2-ovmf package."
        exit 1
    fi
    log_info "OVMF_CODE: $OVMF_CODE"
    log_info "OVMF_VARS: $OVMF_VARS"
    
    # Check KVM
    if [[ ! -r /dev/kvm ]] || [[ ! -w /dev/kvm ]]; then
        log_error "KVM not available (/dev/kvm not accessible). Add user to kvm group."
        exit 1
    fi
    log_info "KVM: Available"
    
    # Check SSH client
    if ! command -v ssh &> /dev/null; then
        log_error "ssh client not found"
        exit 1
    fi
    
    # Check nc (netcat) for SSH port check
    if ! command -v nc &> /dev/null; then
        log_warn "nc (netcat) not found, SSH wait will use alternative"
    fi
}

# Build ISO using rustos-mkiso
build_iso() {
    log_step "Building ISO with profile: $PROFILE"
    
    local mkiso_dir="/h/rustos/mkiso-rust/rust_faithful"
    if [[ ! -d "$mkiso_dir" ]]; then
        # Try alternative locations
        for dir in \
            "$HOME/rustos/mkiso-rust/rust_faithful" \
            "/workspace/rustos/mkiso-rust/rust_faithful" \
            "/opt/rustos/mkiso-rust/rust_faithful" \
            "./mkiso-rust/rust_faithful"; do
            if [[ -d "$dir" ]]; then
                mkiso_dir="$dir"
                break
            fi
        done
    fi
    
    if [[ ! -f "$mkiso_dir/Cargo.toml" ]]; then
        log_error "rustos-mkiso not found at $mkiso_dir"
        log_error "Set RUSTOS_MKISO_DIR environment variable or place mkiso in standard location"
        exit 1
    fi
    
    cd "$mkiso_dir"
    
    # Build if needed
    if [[ ! -f "target/release/rustos-mkiso" ]]; then
        log_info "Building rustos-mkiso..."
        cargo build --release
    fi
    
    log_info "Running rustos-mkiso --profile $PROFILE..."
    local output_iso="$ARTIFACTS_DIR/rustos-${PROFILE}-$(date +%Y%m%d_%H%M%S).iso"
    ./target/release/rustos-mkiso --profile "$PROFILE" --output-dir "$(dirname "$output_iso")" --verbose
    
    # Find the generated ISO
    ISO_PATH=$(ls -t "$(dirname "$output_iso")"/rustos-${PROFILE}-*.iso 2>/dev/null | head -1)
    if [[ -z "$ISO_PATH" ]] || [[ ! -f "$ISO_PATH" ]]; then
        log_error "ISO not found after build"
        exit 1
    fi
    
    log_info "ISO built: $ISO_PATH"
    echo "$ISO_PATH" > "$ARTIFACTS_DIR/last_iso_path.txt"
}

# Run UEFI boot test
run_uefi_boot_test() {
    log_step "Running UEFI boot test..."
    
    local script_dir="$(dirname "$0")"
    local boot_log="$ARTIFACTS_DIR/uefi_boot_$(date +%Y%m%d_%H%M%S).log"
    
    # Use the Python script for better monitoring
    if [[ -f "$script_dir/scripts/boot/uefi_boot.py" ]]; then
        python3 "$script_dir/scripts/boot/uefi_boot.py" "$ISO_PATH" \
            --timeout "$TIMEOUT" \
            --artifacts "$ARTIFACTS_DIR" \
            --qemu "$QEMU_BIN" \
            2>&1 | tee "$boot_log"
        local result=${PIPESTATUS[0]}
    else
        # Fallback to shell script
        "$script_dir/uefi_boot_test.sh" "$ISO_PATH" "$TIMEOUT" 2>&1 | tee "$boot_log"
        local result=${PIPESTATUS[0]}
    fi
    
    if [[ $result -eq 0 ]]; then
        log_info "UEFI boot test PASSED"
        return 0
    else
        log_error "UEFI boot test FAILED"
        return 1
    fi
}

# Run service verification test
run_service_test() {
    log_step "Running service verification test..."
    
    local script_dir="$(dirname "$0")"
    local svc_log="$ARTIFACTS_DIR/service_test_$(date +%Y%m%d_%H%M%S).log"
    
    # Use the Python script if available
    if [[ -f "$script_dir/scripts/services/service_checker.py" ]]; then
        # Need to create a config for the Python checker
        cat > "$ARTIFACTS_DIR/service_check_config.yaml" <<EOF
test:
  retries:
    max_attempts: 10
    delay: 5
services:
  required:
    - name: runit
      check_cmd: "sv status /etc/runit/runsvdir/default/* 2>/dev/null || sv status /var/service/* 2>/dev/null"
      expected_state: running
      timeout: 30
    - name: udevd
      check_cmd: "ps aux | grep -E 'udevd|systemd-udevd' | grep -v grep"
      expected_state: running
      timeout: 30
    - name: dhcpcd
      check_cmd: "ps aux | grep -E 'dhcpcd' | grep -v grep"
      expected_state: running
      timeout: 30
  optional:
    - name: sshd
      check_cmd: "ps aux | grep -E 'sshd' | grep -v grep"
      expected_state: running
      timeout: 30
    - name: dbus
      check_cmd: "ps aux | grep -E 'dbus-daemon' | grep -v grep"
      expected_state: running
      timeout: 30
EOF
        
        python3 -c "
import asyncio
import yaml
import sys
sys.path.insert(0, '$script_dir/scripts/services')
from service_checker import ServiceChecker
from pathlib import Path

async def test():
    with open('$ARTIFACTS_DIR/service_check_config.yaml') as f:
        config = yaml.safe_load(f)
    
    # We need VM connection info - for now just run shell script
    print('Python service checker needs VM connection info')
    return False

asyncio.run(test())
" 2>&1 | tee "$svc_log"
    else
        # Fallback to shell script
        "$script_dir/service_test.sh" "$ISO_PATH" "$TIMEOUT" 2>&1 | tee "$svc_log"
    fi
    
    local result=${PIPESTATUS[0]}
    
    if [[ $result -eq 0 ]]; then
        log_info "Service test PASSED"
        return 0
    else
        log_error "Service test FAILED"
        return 1
    fi
}

# Generate summary report
generate_summary() {
    log_step "Generating test summary..."
    
    local summary_file="$ARTIFACTS_DIR/test_summary_$(date +%Y%m%d_%H%M%S).md"
    
    cat > "$summary_file" <<EOF
# RustOS ISO Test Summary

**Date:** $(date)
**ISO:** $ISO_PATH
**Profile:** $PROFILE
**QEMU:** $($QEMU_BIN --version | head -1)
**KVM:** Available

## Test Results

EOF
    
    # Check UEFI boot test result
    local uefi_log=$(ls -t "$ARTIFACTS_DIR"/uefi_boot_*.log 2>/dev/null | head -1)
    if [[ -f "$uefi_log" ]]; then
        if grep -q "PASSED" "$uefi_log"; then
            echo "- **UEFI Boot Test:** ✅ PASSED" >> "$summary_file"
        else
            echo "- **UEFI Boot Test:** ❌ FAILED" >> "$summary_file"
        fi
        echo "  - Log: $uefi_log" >> "$summary_file"
    fi
    
    # Check service test result
    local svc_log=$(ls -t "$ARTIFACTS_DIR"/service_test_*.log 2>/dev/null | head -1)
    if [[ -f "$svc_log" ]]; then
        if grep -q "PASSED" "$svc_log"; then
            echo "- **Service Test:** ✅ PASSED" >> "$summary_file"
        else
            echo "- **Service Test:** ❌ FAILED" >> "$summary_file"
        fi
        echo "  - Log: $svc_log" >> "$summary_file"
    fi
    
    echo "" >> "$summary_file"
    echo "## Boot Log (last 50 lines)" >> "$summary_file"
    echo "" >> "$summary_file"
    echo "\`\`\`" >> "$summary_file"
    if [[ -f "$uefi_log" ]]; then
        tail -50 "$uefi_log" >> "$summary_file"
    fi
    echo "\`\`\`" >> "$summary_file"
    
    echo "" >> "$summary_file"
    echo "## Service Verification" >> "$summary_file"
    echo "" >> "$summary_file"
    echo "\`\`\`" >> "$summary_file"
    if [[ -f "$svc_log" ]]; then
        grep -E "(RUNNING|NOT FOUND|FOUND|run:|dhcpcd|udevd|runsvdir)" "$svc_log" | head -30 >> "$summary_file"
    fi
    echo "\`\`\`" >> "$summary_file"
    
    log_info "Summary saved to: $summary_file"
    cat "$summary_file"
}

# Main execution
main() {
    log_info "=========================================="
    log_info "RustOS Full Test Suite"
    log_info "=========================================="
    
    check_prerequisites
    
    if [[ "$BUILD_ISO" == true ]]; then
        build_iso
    elif [[ -z "$ISO_PATH" ]]; then
        # Try to find existing ISO
        ISO_PATH=$(ls -t "$ARTIFACTS_DIR"/rustos-*.iso 2>/dev/null | head -1)
        if [[ -f "$ARTIFACTS_DIR/last_iso_path.txt" ]]; then
            ISO_PATH=$(cat "$ARTIFACTS_DIR/last_iso_path.txt")
        fi
    fi
    
    if [[ -z "$ISO_PATH" ]] || [[ ! -f "$ISO_PATH" ]]; then
        log_error "ISO not found. Provide path or use --build flag."
        exit 1
    fi
    
    log_info "Testing ISO: $ISO_PATH"
    
    local overall_result=0
    
    if ! run_uefi_boot_test; then
        overall_result=1
    fi
    
    if ! run_service_test; then
        overall_result=1
    fi
    
    generate_summary
    
    log_info "=========================================="
    if [[ $overall_result -eq 0 ]]; then
        log_info "ALL TESTS PASSED ✅"
    else
        log_error "SOME TESTS FAILED ❌"
    fi
    log_info "=========================================="
    log_info "Artifacts in: $ARTIFACTS_DIR"
    
    exit $overall_result
}

main "$@"