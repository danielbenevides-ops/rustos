#!/bin/bash
# Common functions and variables for bootstrap scripts

set -euo pipefail

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

# Logging functions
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
    echo -e "${RED}[ERROR]${NC} $*" >&2
}

# Directories
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(dirname "$(dirname "${SCRIPT_DIR}")")"
BUILD_DIR="${ROOT_DIR}/build/cross"
DIST_DIR="${ROOT_DIR}/dist/cross"
LOG_DIR="${SCRIPT_DIR}/logs"

mkdir -p "${BUILD_DIR}" "${DIST_DIR}" "${LOG_DIR}"

# Cross-compilation prefix
CROSS_PREFIX="${CROSS_PREFIX:-/opt/cross}"

# Target architectures
ARCHS=("aarch64" "riscv64")
LIBCS=("musl" "glibc")

# Target triples
declare -A TARGET_TRIPLES=(
    ["aarch64-musl"]="aarch64-linux-musl"
    ["aarch64-glibc"]="aarch64-linux-gnu"
    ["riscv64-musl"]="riscv64-linux-musl"
    ["riscv64-glibc"]="riscv64-linux-gnu"
)

# Compiler paths
get_cc() {
    local arch="$1"
    local libc="$2"
    local triple="${TARGET_TRIPLES[${arch}-${libc}]}"
    echo "${CROSS_PREFIX}/${triple}/bin/${triple}-gcc"
}

get_cxx() {
    local arch="$1"
    local libc="$2"
    local triple="${TARGET_TRIPLES[${arch}-${libc}]}"
    echo "${CROSS_PREFIX}/${triple}/bin/${triple}-g++"
}

get_ar() {
    local arch="$1"
    local libc="$2"
    local triple="${TARGET_TRIPLES[${arch}-${libc}]}"
    echo "${CROSS_PREFIX}/${triple}/bin/${triple}-ar"
}

get_strip() {
    local arch="$1"
    local libc="$2"
    local triple="${TARGET_TRIPLES[${arch}-${libc}]}"
    echo "${CROSS_PREFIX}/${triple}/bin/${triple}-strip"
}

get_sysroot() {
    local arch="$1"
    local libc="$2"
    local triple="${TARGET_TRIPLES[${arch}-${libc}]}"
    echo "${CROSS_PREFIX}/${triple}"
}

# Check if command exists
has_cmd() {
    command -v "$1" &>/dev/null
}

# Download with retry
download() {
    local url="$1"
    local output="$2"
    local retries="${3:-3}"
    
    for i in $(seq 1 "${retries}"); do
        if wget -q --show-progress -O "${output}" "${url}"; then
            return 0
        fi
        warn "Download failed (attempt $i/${retries}), retrying..."
        sleep 2
    done
    error "Failed to download ${url}"
    return 1
}

# Extract archive
extract() {
    local archive="$1"
    local dest="${2:-.}"
    
    case "${archive}" in
        *.tar.gz|*.tgz) tar -xzf "${archive}" -C "${dest}" ;;
        *.tar.xz) tar -xJf "${archive}" -C "${dest}" ;;
        *.tar.bz2) tar -xjf "${archive}" -C "${dest}" ;;
        *.zip) unzip -q "${archive}" -d "${dest}" ;;
        *) error "Unknown archive format: ${archive}"; return 1 ;;
    esac
}

# Verify checksum
verify_checksum() {
    local file="$1"
    local expected="$2"
    local algo="${3:-sha256}"
    
    local actual
    case "${algo}" in
        sha256) actual=$(sha256sum "${file}" | cut -d' ' -f1) ;;
        sha512) actual=$(sha512sum "${file}" | cut -d' ' -f1) ;;
        *) error "Unknown checksum algorithm: ${algo}"; return 1 ;;
    esac
    
    if [[ "${actual}" == "${expected}" ]]; then
        return 0
    else
        error "Checksum mismatch for ${file}"
        error "Expected: ${expected}"
        error "Actual:   ${actual}"
        return 1
    fi
}

# Run command with logging
run_cmd() {
    local log_file="${1}"
    shift
    "$@" 2>&1 | tee -a "${log_file}"
    return ${PIPESTATUS[0]}
}

# Load cross-env if exists
if [[ -f "${SCRIPT_DIR}/../cross-env.sh" ]]; then
    source "${SCRIPT_DIR}/../cross-env.sh"
fi

# Export common variables
export SCRIPT_DIR ROOT_DIR BUILD_DIR DIST_DIR LOG_DIR CROSS_PREFIX
export -f log success warn error has_cmd download extract verify_checksum run_cmd
export -f get_cc get_cxx get_ar get_strip get_sysroot