#!/bin/bash
# Test Script for RustOS Recovery Toolkit

set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

PASS=0
FAIL=0

log() { echo -e "${GREEN}[TEST]${NC} $*"; }
info() { echo -e "${BLUE}[INFO]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; }

test_pass() {
    ((PASS++))
    log "PASS: $1"
}

test_fail() {
    ((FAIL++))
    error "FAIL: $1"
}

test_script_syntax() {
    local script="$1"
    if bash -n "$script" 2>/dev/null; then
        test_pass "Syntax check: $(basename "$script")"
    else
        test_fail "Syntax check: $(basename "$script")"
    fi
}

test_script_help() {
    local script="$1"
    local name=$(basename "$script" .sh)
    if "$script" --help >/dev/null 2>&1 || "$script" -h >/dev/null 2>&1; then
        test_pass "Help flag: $name"
    else
        test_fail "Help flag: $name"
    fi
}

test_script_version() {
    local script="$1"
    local name=$(basename "$script" .sh)
    if "$script" --version >/dev/null 2>&1; then
        test_pass "Version flag: $name"
    else
        test_fail "Version flag: $name"
    fi
}

# Test all scripts
test_all_scripts() {
    info "Testing script syntax..."
    for script in scripts/*.sh; do
        test_script_syntax "$script"
    done

    info "Testing help flags..."
    for script in scripts/*.sh; do
        test_script_help "$script"
    done

    info "Testing version flags..."
    for script in scripts/*.sh; do
        test_script_version "$script"
    done
}

# Test ansible playbooks
test_ansible() {
    info "Testing ansible playbooks..."
    for playbook in ansible/*.yml; do
        if ansible-playbook --syntax-check "$playbook" >/dev/null 2>&1; then
            test_pass "Ansible syntax: $(basename "$playbook")"
        else
            test_fail "Ansible syntax: $(basename "$playbook")"
        fi
    done
}

# Test mkiso profile
test_mkiso_profile() {
    info "Testing mkiso profile..."
    if [[ -f "profiles/recovery.mkiso" ]]; then
        test_pass "Profile file exists"
    else
        test_fail "Profile file missing"
    fi
}

# Test build script
test_build_script() {
    info "Testing build script..."
    if bash -n build-recovery-iso.sh 2>/dev/null; then
        test_pass "Build script syntax"
    else
        test_fail "Build script syntax"
    fi
}

# Test Makefile
test_makefile() {
    info "Testing Makefile..."
    if make -n help >/dev/null 2>&1; then
        test_pass "Makefile syntax"
    else
        test_fail "Makefile syntax"
    fi
}

# Main
main() {
    echo "========================================"
    echo "RustOS Recovery Toolkit Test Suite"
    echo "========================================"
    echo ""

    test_all_scripts
    test_ansible
    test_mkiso_profile
    test_build_script
    test_makefile

    echo ""
    echo "========================================"
    echo "Test Results: $PASS passed, $FAIL failed"
    echo "========================================"

    if [[ $FAIL -gt 0 ]]; then
        exit 1
    fi
}

main "$@"