#!/usr/bin/env bash
#
# RUSTOS Initramfs Generator Build Script
# Builds initramfs using initramfs-rust with real kernel modules
#
# Usage: ./build_initramfs.sh [OPTIONS]
#
# Options:
#   -k, --kernel VERSION     Kernel version to use (default: auto-detect)
#   -o, --output FILE        Output initramfs file (default: initramfs-linux.img)
#   -c, --config FILE        Configuration file (default: config.toml)
#   -d, --kernel-dir DIR     Kernel modules directory (default: auto-detect)
#   -v, --verbose            Verbose output
#   -q, --quiet              Quiet output
#   --dry-run                Dry run (show what would be installed)
#   --clean                  Clean build artifacts
#   -h, --help               Show this help
#
# Environment variables:
#   KERNEL_VERSION           Kernel version
#   KERNEL_DIR               Kernel modules directory
#   INITRAMFS_OUTPUT         Output file
#   INITRAMFS_CONFIG         Configuration file
#   BUILD_DIR                Build directory
#   DIST_DIR                 Distribution directory

set -euo pipefail

# ============================================================
# Configuration
# ============================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$(dirname "$SCRIPT_DIR")")"
BUILD_DIR="${BUILD_DIR:-${PROJECT_ROOT}/target/initramfs}"
DIST_DIR="${DIST_DIR:-${PROJECT_ROOT}/dist/initramfs}"
ISO_DIR="${ISO_DIR:-${PROJECT_ROOT}/target/iso}"
WORK_DIR="${WORK_DIR:-${BUILD_DIR}/work}"

# Default configuration
DEFAULT_KERNEL_VERSION="${KERNEL_VERSION:-}"
DEFAULT_KERNEL_DIR="${KERNEL_DIR:-}"
DEFAULT_OUTPUT="${INITRAMFS_OUTPUT:-initramfs-linux.img}"
DEFAULT_CONFIG="${INITRAMFS_CONFIG:-${SCRIPT_DIR}/config.toml}"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

# ============================================================
# Helper Functions
# ============================================================

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

die() { log_error "$*"; exit 1; }

require_cmd() {
    command -v "$1" >/dev/null 2>&1 || die "Required command '$1' not found"
}

usage() {
    cat << EOF
Usage: $0 [OPTIONS]

Build initramfs for RUSTOS using initramfs-rust.

OPTIONS:
    -k, --kernel VERSION     Kernel version to use (default: auto-detect current)
    -o, --output FILE        Output initramfs file (default: initramfs-linux.img)
    -c, --config FILE        Configuration file (default: config.toml)
    -d, --kernel-dir DIR     Kernel modules directory (default: auto-detect)
    -v, --verbose            Verbose output
    -q, --quiet              Quiet output
    --dry-run                Dry run (show what would be installed)
    --clean                  Clean build artifacts
    -h, --help               Show this help

EXAMPLES:
    $0                              # Build with defaults
    $0 -k 6.8.0 -o initramfs.img   # Specific kernel version and output
    $0 --dry-run                    # Show what would be included
    $0 --clean                      # Clean build directory

ENVIRONMENT VARIABLES:
    KERNEL_VERSION      Kernel version (e.g., 6.8.0)
    KERNEL_DIR          Kernel modules directory (e.g., /lib/modules/6.8.0)
    INITRAMFS_OUTPUT    Output initramfs file
    INITRAMFS_CONFIG    Configuration file path
    BUILD_DIR           Build directory
    DIST_DIR            Distribution directory
    ISO_DIR             ISO output directory
EOF
}

# ============================================================
# Parse Arguments
# ============================================================

KERNEL_VERSION="$DEFAULT_KERNEL_VERSION"
KERNEL_DIR="$DEFAULT_KERNEL_DIR"
OUTPUT_FILE="$DEFAULT_OUTPUT"
CONFIG_FILE="$DEFAULT_CONFIG"
VERBOSE=false
QUIET=false
DRY_RUN=false
CLEAN=false

while [[ $# -gt 0 ]]; do
    case $1 in
        -k|--kernel)
            KERNEL_VERSION="$2"
            shift 2
            ;;
        -o|--output)
            OUTPUT_FILE="$2"
            shift 2
            ;;
        -c|--config)
            CONFIG_FILE="$2"
            shift 2
            ;;
        -d|--kernel-dir)
            KERNEL_DIR="$2"
            shift 2
            ;;
        -v|--verbose)
            VERBOSE=true
            shift
            ;;
        -q|--quiet)
            QUIET=true
            shift
            ;;
        --dry-run)
            DRY_RUN=true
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
            log_error "Unknown option: $1"
            usage
            exit 1
            ;;
    esac
done

# ============================================================
# Cleanup
# ============================================================

if [[ "$CLEAN" == "true" ]]; then
    log_info "Cleaning build directory: ${BUILD_DIR}"
    rm -rf "${BUILD_DIR}"
    log_success "Clean complete"
    exit 0
fi

# ============================================================
# Setup
# ============================================================

mkdir -p "${BUILD_DIR}" "${DIST_DIR}" "${WORK_DIR}" "${ISO_DIR}/boot"

log_info "RUSTOS Initramfs Generator"
log_info "Project root: ${PROJECT_ROOT}"
log_info "Build directory: ${BUILD_DIR}"
log_info "Distribution directory: ${DIST_DIR}"
log_info "ISO directory: ${ISO_DIR}"
log_info "Configuration: ${CONFIG_FILE}"

# ============================================================
# Check Requirements
# ============================================================

require_cmd cargo
require_cmd rustc

# Check if initramfs-gen binary exists
INITRAMFS_GEN="${PROJECT_ROOT}/reconstruction/initramfs-rust/rust_faithful/target/release/initramfs-gen"
if [[ ! -f "${INITRAMFS_GEN}" ]]; then
    log_info "Building initramfs-gen..."
    cd "${PROJECT_ROOT}/reconstruction/initramfs-rust/rust_faithful"
    cargo build --release --bin initramfs-gen || die "Failed to build initramfs-gen"
    log_success "initramfs-gen built successfully"
fi

# ============================================================
# Determine Kernel Version
# ============================================================

if [[ -z "${KERNEL_VERSION}" ]]; then
    # Try to detect from installed kernels
    if [[ -d "/lib/modules" ]]; then
        KERNEL_VERSION=$(ls -1 /lib/modules | head -1)
        log_info "Auto-detected kernel version: ${KERNEL_VERSION}"
    else
        die "Could not detect kernel version. Please specify with -k/--kernel"
    fi
fi

# ============================================================
# Determine Kernel Directory
# ============================================================

if [[ -z "${KERNEL_DIR}" ]]; then
    KERNEL_DIR="/lib/modules/${KERNEL_VERSION}"
    if [[ ! -d "${KERNEL_DIR}" ]]; then
        # Try alternative locations
        for dir in \
            "/usr/lib/modules/${KERNEL_VERSION}" \
            "/lib/modules/${KERNEL_VERSION}" \
            "${PROJECT_ROOT}/target/kernel/${KERNEL_VERSION}" \
            "${BUILD_DIR}/kernel/${KERNEL_VERSION}"; do
            if [[ -d "${dir}" ]]; then
                KERNEL_DIR="${dir}"
                break
            fi
        done
    fi
    
    if [[ ! -d "${KERNEL_DIR}" ]]; then
        die "Kernel modules directory not found: ${KERNEL_DIR}. Please specify with -d/--kernel-dir"
    fi
    log_info "Using kernel directory: ${KERNEL_DIR}"
fi

# ============================================================
# Build Command Line
# ============================================================

ARGS=()

if [[ -n "${KERNEL_VERSION}" ]]; then
    ARGS+=(--kernel "${KERNEL_VERSION}")
fi

if [[ -n "${KERNEL_DIR}" ]]; then
    ARGS+=(--kernel-dir "${KERNEL_DIR}")
fi

if [[ -n "${OUTPUT_FILE}" ]]; then
    ARGS+=(--output "${DIST_DIR}/${OUTPUT_FILE}")
fi

if [[ -n "${CONFIG_FILE}" && -f "${CONFIG_FILE}" ]]; then
    ARGS+=(--conf "${CONFIG_FILE}")
fi

if [[ "$VERBOSE" == "true" ]]; then
    ARGS+=(--verbose)
fi

if [[ "$QUIET" == "true" ]]; then
    ARGS+=(--quiet)
fi

if [[ "$DRY_RUN" == "true" ]]; then
    ARGS+=(--dry-run)
fi

# Compression settings from config
ARGS+=(--compression zstd --compress-level 19)

# Early microcode
ARGS+=(--early-microcode)

# Reproducible build (disabled by default)
# ARGS+=(--reproducible)

# ============================================================
# Generate initramfs
# ============================================================

log_info "Generating initramfs for kernel ${KERNEL_VERSION}..."
log_info "Output: ${DIST_DIR}/${OUTPUT_FILE}"

cd "${PROJECT_ROOT}"

if [[ "$DRY_RUN" == "true" ]]; then
    log_info "Running dry-run..."
    "${INITRAMFS_GEN}" generate "${ARGS[@]}"
else
    "${INITRAMFS_GEN}" generate "${ARGS[@]}"
fi

if [[ $? -ne 0 ]]; then
    die "Failed to generate initramfs"
fi

log_success "Initramfs generated: ${DIST_DIR}/${OUTPUT_FILE}"

# ============================================================
# Copy to ISO Boot Directory
# ============================================================

ISO_BOOT_DIR="${ISO_DIR}/boot"
mkdir -p "${ISO_BOOT_DIR}"

cp "${DIST_DIR}/${OUTPUT_FILE}" "${ISO_BOOT_DIR}/initramfs-linux.img"
log_success "Copied initramfs to ISO boot directory: ${ISO_BOOT_DIR}/initramfs-linux.img"

# Also copy kernel if available
KERNEL_FILE="${KERNEL_DIR}/vmlinuz"
if [[ ! -f "${KERNEL_FILE}" ]]; then
    KERNEL_FILE="${KERNEL_DIR}/vmlinuz-${KERNEL_VERSION}"
fi
if [[ ! -f "${KERNEL_FILE}" ]]; then
    KERNEL_FILE="/boot/vmlinuz-${KERNEL_VERSION}"
fi
if [[ ! -f "${KERNEL_FILE}" ]]; then
    KERNEL_FILE="/boot/vmlinuz"
fi

if [[ -f "${KERNEL_FILE}" ]]; then
    cp "${KERNEL_FILE}" "${ISO_BOOT_DIR}/vmlinuz-linux"
    log_success "Copied kernel to ISO boot directory: ${ISO_BOOT_DIR}/vmlinuz-linux"
else
    log_warn "Kernel file not found, skipping kernel copy"
fi

# ============================================================
# Verify Initramfs
# ============================================================

log_info "Verifying initramfs..."

# Check file exists and has reasonable size
if [[ -f "${DIST_DIR}/${OUTPUT_FILE}" ]]; then
    SIZE=$(stat -c%s "${DIST_DIR}/${OUTPUT_FILE}" 2>/dev/null || stat -f%z "${DIST_DIR}/${OUTPUT_FILE}" 2>/dev/null)
    log_info "Initramfs size: ${SIZE} bytes ($(numfmt --to=iec ${SIZE} 2>/dev/null || echo "${SIZE}"))"
    
    if [[ ${SIZE} -lt 1000000 ]]; then
        log_warn "Initramfs seems too small (${SIZE} bytes), may be incomplete"
    fi
else
    die "Initramfs file not found after generation"
fi

# Try to list contents using initramfs-list if available
INITRAMFS_LIST="${PROJECT_ROOT}/reconstruction/initramfs-rust/rust_faithful/target/release/initramfs-list"
if [[ -f "${INITRAMFS_LIST}" ]]; then
    log_info "Listing initramfs contents (first 50 entries)..."
    "${INITRAMFS_LIST}" "${DIST_DIR}/${OUTPUT_FILE}" | head -50
fi

log_success "Initramfs build completed successfully!"
log_info "Output: ${DIST_DIR}/${OUTPUT_FILE}"
log_info "ISO boot: ${ISO_BOOT_DIR}/initramfs-linux.img"