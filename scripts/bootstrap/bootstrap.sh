#!/bin/bash
# ARM64/RISC-V Cross-Compilation Bootstrap
# Main entry point that runs all bootstrap steps

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
LOG_DIR="${SCRIPT_DIR}/logs"
mkdir -p "${LOG_DIR}"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() {
    echo -e "${BLUE}[$(date '+%Y-%m-%d %H:%M:%S')]${NC} $*"
}

success() {
    echo -e "${GREEN}[SUCCESS]${NC} $*"
}

warn() {
    echo -e "${YELLOW}[WARN]${NC} $*"
}

error() {
    echo -e "${RED}[ERROR]${NC} $*"
}

# Configuration
TARGET_ARCHS=("aarch64" "riscv64")
LIBC_TYPES=("musl" "glibc")
STEPS=(
    "01-musl-cross-make.sh"
    "02-gcc-cross.sh"
    "03-linux-kernel.sh"
    "04-busybox.sh"
    "05-xbps-cross.sh"
    "06-qemu-user.sh"
    "07-chroot-setup.sh"
    "08-mkiso-arm64.sh"
    "09-mkiso-riscv64.sh"
    "10-qemu-test.sh"
    "11-pkg-repo.sh"
    "12-cross-build-packages.sh"
    "13-ci-integration.sh"
)

run_step() {
    local step="$1"
    local log_file="${LOG_DIR}/${step%.sh}.log"
    
    log "Running step: ${step}"
    
    if [[ -f "${SCRIPT_DIR}/${step}" ]]; then
        if bash "${SCRIPT_DIR}/${step}" 2>&1 | tee "${log_file}"; then
            success "Step ${step} completed"
            return 0
        else
            error "Step ${step} failed (see ${log_file})"
            return 1
        fi
    else
        warn "Step ${step} not found, skipping"
        return 0
    fi
}

main() {
    log "Starting ARM64/RISC-V Cross-Compilation Bootstrap"
    log "Target architectures: ${TARGET_ARCHS[*]}"
    log "Libc types: ${LIBC_TYPES[*]}"
    
    local failed_steps=()
    
    for step in "${STEPS[@]}"; do
        if ! run_step "${step}"; then
            failed_steps+=("${step}")
        fi
    done
    
    if [[ ${#failed_steps[@]} -eq 0 ]]; then
        success "All bootstrap steps completed successfully!"
    else
        error "Failed steps: ${failed_steps[*]}"
        exit 1
    fi
}

# Allow running individual steps
if [[ $# -gt 0 ]]; then
    for arg in "$@"; do
        run_step "${arg}"
    done
else
    main
fi