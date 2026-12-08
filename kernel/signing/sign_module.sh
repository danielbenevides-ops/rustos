#!/bin/bash
# Module Signing Script for Rust Kernel Modules
# Supports MOK (Machine Owner Key) and Secure Boot signing

set -euo pipefail

# Configuration
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
MODULE_PATH="${1:-}"
KEY_DIR="${KEY_DIR:-$PROJECT_ROOT/signing/keys}"
MOK_UTIL="${MOK_UTIL:-mokutil}"
KERNEL_SRC="${KERNEL_SRC:-/lib/modules/$(uname -r)/build}"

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
Usage: $0 [OPTIONS] <module.ko>

Sign a kernel module for Secure Boot/MOK enrollment.

Options:
    -k, --key-dir DIR       Directory containing signing keys (default: $KEY_DIR)
    -p, --private-key FILE  Private key file (default: \$KEY_DIR/signing_key.pem)
    -c, --cert FILE         Certificate file (default: \$KEY_DIR/signing_cert.pem)
    -e, --enroll-mok        Enroll MOK key after signing
    -v, --verify            Verify signature after signing
    -h, --help              Show this help

Environment Variables:
    KEY_DIR        Signing key directory
    MOK_UTIL       Path to mokutil (default: mokutil)
    KERNEL_SRC     Kernel source directory

Examples:
    $0 my_module.ko
    $0 --enroll-mok my_module.ko
    $0 --key-dir /etc/kernel/keys my_module.ko
EOF
}

# Parse arguments
ENROLL_MOK=false
VERIFY_SIG=false
PRIVATE_KEY=""
CERT_FILE=""

while [[ $# -gt 0 ]]; do
    case $1 in
        -k|--key-dir)
            KEY_DIR="$2"
            shift 2
            ;;
        -p|--private-key)
            PRIVATE_KEY="$2"
            shift 2
            ;;
        -c|--cert)
            CERT_FILE="$2"
            shift 2
            ;;
        -e|--enroll-mok)
            ENROLL_MOK=true
            shift
            ;;
        -v|--verify)
            VERIFY_SIG=true
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        -*)
            log_error "Unknown option: $1"
            usage
            exit 1
            ;;
        *)
            MODULE_PATH="$1"
            shift
            ;;
    esac
done

if [[ -z "$MODULE_PATH" ]]; then
    log_error "Module path not specified"
    usage
    exit 1
fi

if [[ ! -f "$MODULE_PATH" ]]; then
    log_error "Module not found: $MODULE_PATH"
    exit 1
fi

# Default key paths
PRIVATE_KEY="${PRIVATE_KEY:-$KEY_DIR/signing_key.pem}"
CERT_FILE="${CERT_FILE:-$KEY_DIR/signing_cert.pem}"

log_info "Signing module: $MODULE_PATH"
log_info "Key directory: $KEY_DIR"
log_info "Private key: $PRIVATE_KEY"
log_info "Certificate: $CERT_FILE"

# Check for required tools
check_tool() {
    if ! command -v "$1" &> /dev/null; then
        log_error "Required tool not found: $1"
        return 1
    fi
    return 0
}

for tool in openssl kmodsign mokutil; do
    check_tool "$tool" || exit 1
done

# Check keys exist
if [[ ! -f "$PRIVATE_KEY" ]]; then
    log_error "Private key not found: $PRIVATE_KEY"
    log_info "Generate keys with: $SCRIPT_DIR/generate_keys.sh"
    exit 1
fi

if [[ ! -f "$CERT_FILE" ]]; then
    log_error "Certificate not found: $CERT_FILE"
    log_info "Generate keys with: $SCRIPT_DIR/generate_keys.sh"
    exit 1
fi

# Sign the module
log_info "Signing module with kmodsign..."
if ! kmodsign sha512 "$PRIVATE_KEY" "$CERT_FILE" "$MODULE_PATH"; then
    log_error "Module signing failed"
    exit 1
fi

log_success "Module signed successfully"

# Verify signature
if [[ "$VERIFY_SIG" == true ]]; then
    log_info "Verifying signature..."
    if kmodsign -v "$MODULE_PATH"; then
        log_success "Signature verification passed"
    else
        log_error "Signature verification failed"
        exit 1
    fi
fi

# Enroll MOK
if [[ "$ENROLL_MOK" == true ]]; then
    log_info "Enrolling MOK key..."
    if mokutil --import "$CERT_FILE"; then
        log_success "MOK enrollment requested"
        log_warn "Reboot and complete enrollment in MOK manager (blue screen on boot)"
    else
        log_error "MOK enrollment failed"
        exit 1
    fi
fi

# Show signature info
log_info "Module signature info:"
modinfo -F sig_key "$MODULE_PATH" 2>/dev/null || true
modinfo -F signer "$MODULE_PATH" 2>/dev/null || true

log_success "Done!"