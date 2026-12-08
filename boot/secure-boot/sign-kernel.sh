#!/usr/bin/env bash
#
# RUSTOS Kernel Signing Script
# Signs kernel, initramfs, and bootloaders for Secure Boot
#

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MOK_DIR="${MOK_DIR:-${SCRIPT_DIR}/../work/mok}"
OUTPUT_DIR="${OUTPUT_DIR:-${SCRIPT_DIR}/../dist/grub/uefi}"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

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
Usage: $0 [OPTIONS] [FILES...]

Sign kernel, initramfs, and bootloader binaries for Secure Boot.

OPTIONS:
    -h, --help              Show this help
    -k, --mok-dir DIR       MOK directory (default: work/mok)
    -o, --output-dir DIR    Output directory (default: dist/grub/uefi)
    -i, --input FILE        Input file to sign (can specify multiple)
    --kernel FILE           Kernel file to sign
    --initrd FILE           Initramfs file to sign
    --grub FILE             GRUB EFI binary to sign
    --shim FILE             Shim EFI binary to sign
    --all                   Sign all standard artifacts
    --verify FILE           Verify signature of file
    --clean                 Remove .signed files after signing
    --dry-run               Show what would be signed

ENVIRONMENT:
    MOK_DIR                 MOK key directory
    OUTPUT_DIR              Output directory

FILES TO SIGN (standard locations):
    vmlinuz-rustos              Kernel
    initramfs-rustos.img        Initramfs
    grubx64.efi                 GRUB UEFI
    systemd-bootx64.efi         systemd-boot
    shimx64.efi                 Shim

EXAMPLES:
    $0 --all                              # Sign all standard artifacts
    $0 --kernel /boot/vmlinuz-rustos      # Sign specific kernel
    $0 --verify /boot/vmlinuz-rustos      # Verify signature
    $0 vmlinuz-rustos initramfs-rustos.img  # Sign specific files

NOTES:
- Requires sbsigntools package (sbsign, sbverify)
- Private key (MOK.priv) and cert (MOK.pem) must exist in MOK_DIR
- Signed files replace originals unless --clean is used
- For unified kernel images (UKI), sign the final .efi file
EOF
}

# Parse arguments
SIGN_ALL=false
CLEAN_SIGNED=false
DRY_RUN=false
VERIFY_FILE=""
FILES_TO_SIGN=()

while [[ $# -gt 0 ]]; do
    case $1 in
        -h|--help)
            usage
            exit 0
            ;;
        -k|--mok-dir)
            MOK_DIR="$2"
            shift 2
            ;;
        -o|--output-dir)
            OUTPUT_DIR="$2"
            shift 2
            ;;
        -i|--input)
            FILES_TO_SIGN+=("$2")
            shift 2
            ;;
        --kernel)
            FILES_TO_SIGN+=("$2")
            shift 2
            ;;
        --initrd)
            FILES_TO_SIGN+=("$2")
            shift 2
            ;;
        --grub)
            FILES_TO_SIGN+=("$2")
            shift 2
            ;;
        --shim)
            FILES_TO_SIGN+=("$2")
            shift 2
            ;;
        --all)
            SIGN_ALL=true
            shift
            ;;
        --verify)
            VERIFY_FILE="$2"
            shift 2
            ;;
        --clean)
            CLEAN_SIGNED=true
            shift
            ;;
        --dry-run)
            DRY_RUN=true
            shift
            ;;
        *)
            FILES_TO_SIGN+=("$1")
            shift
            ;;
    esac
done

# Check requirements
require_cmd sbsign
require_cmd sbverify
require_cmd openssl

# Check MOK keys
[[ -f "${MOK_DIR}/MOK.priv" ]] || die "MOK private key not found: ${MOK_DIR}/MOK.priv"
[[ -f "${MOK_DIR}/MOK.pem" ]] || die "MOK certificate not found: ${MOK_DIR}/MOK.pem"

# Handle verify mode
if [[ -n "${VERIFY_FILE}" ]]; then
    log_info "Verifying signature: ${VERIFY_FILE}"
    if sbverify --cert "${MOK_DIR}/MOK.pem" "${VERIFY_FILE}" 2>/dev/null; then
        log_success "Signature valid!"
        exit 0
    else
        log_error "Signature INVALID or missing!"
        exit 1
    fi
fi

# Determine files to sign
if [[ "${SIGN_ALL}" == "true" ]]; then
    FILES_TO_SIGN=(
        "${OUTPUT_DIR}/vmlinuz-rustos"
        "${OUTPUT_DIR}/initramfs-rustos.img"
        "${OUTPUT_DIR}/grubx64.efi"
        "${OUTPUT_DIR}/systemd-bootx64.efi"
        "${OUTPUT_DIR}/shimx64.efi"
    )
fi

# If no files specified, check standard locations
if [[ ${#FILES_TO_SIGN[@]} -eq 0 ]]; then
    FILES_TO_SIGN=(
        "${OUTPUT_DIR}/vmlinuz-rustos"
        "${OUTPUT_DIR}/initramfs-rustos.img"
        "${OUTPUT_DIR}/grubx64.efi"
    )
fi

# Sign each file
SIGNED_COUNT=0
FAILED_COUNT=0

for file in "${FILES_TO_SIGN[@]}"; do
    # Resolve relative paths
    if [[ ! -f "${file}" && -f "${OUTPUT_DIR}/${file}" ]]; then
        file="${OUTPUT_DIR}/${file}"
    fi

    if [[ ! -f "${file}" ]]; then
        log_warn "File not found, skipping: ${file}"
        continue
    fi

    # Skip if already signed (check for signature)
    if sbverify --cert "${MOK_DIR}/MOK.pem" "${file}" >/dev/null 2>&1; then
        log_info "Already signed: $(basename "${file}")"
        continue
    fi

    log_info "Signing: $(basename "${file}")"

    if [[ "${DRY_RUN}" == "true" ]]; then
        log_info "  [DRY RUN] Would sign: ${file}"
        continue
    fi

    # Sign the file
    SIGNED_FILE="${file}.signed"
    if sbsign --key "${MOK_DIR}/MOK.priv" --cert "${MOK_DIR}/MOK.pem" \
        --output "${SIGNED_FILE}" "${file}" 2>/dev/null; then

        # Verify the signature
        if sbverify --cert "${MOK_DIR}/MOK.pem" "${SIGNED_FILE}" >/dev/null 2>&1; then
            # Replace original
            mv "${SIGNED_FILE}" "${file}"
            log_success "Signed: $(basename "${file}")"
            SIGNED_COUNT=$((SIGNED_COUNT + 1))
        else
            log_error "Signature verification failed for $(basename "${file}")"
            rm -f "${SIGNED_FILE}"
            FAILED_COUNT=$((FAILED_COUNT + 1))
        fi
    else
        log_error "Failed to sign: $(basename "${file}")"
        FAILED_COUNT=$((FAILED_COUNT + 1))
    fi
done

# Clean up .signed files if requested
if [[ "${CLEAN_SIGNED}" == "true" ]]; then
    find "${OUTPUT_DIR}" -name "*.signed" -delete 2>/dev/null || true
fi

# Summary
echo
log_info "Signing complete: ${SIGNED_COUNT} signed, ${FAILED_COUNT} failed"

if [[ ${FAILED_COUNT} -gt 0 ]]; then
    exit 1
fi