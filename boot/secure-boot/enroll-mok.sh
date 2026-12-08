#!/usr/bin/env bash
#
# RUSTOS MOK Enrollment Helper
# Helps enroll MOK keys in UEFI firmware for Secure Boot
#

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MOK_DIR="${MOK_DIR:-${SCRIPT_DIR}/../work/mok}"
MOK_DER="${MOK_DIR}/MOK.der"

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
Usage: $0 [OPTIONS]

Enroll MOK (Machine Owner Key) for RUSTOS Secure Boot.

This script uses mokutil to enroll the MOK certificate in UEFI firmware.
After enrollment, a reboot is required to complete the process via MokManager.

OPTIONS:
    -h, --help          Show this help
    -d, --dir DIR       MOK directory (default: work/mok)
    -f, --file FILE     MOK DER file (default: MOK.der in MOK dir)
    --import            Import MOK (enroll)
    --delete            Delete enrolled MOK
    --list              List enrolled MOKs
    --test              Test if MOK is enrolled
    --password PASS     One-time password (interactive if not provided)
    --root-pw PASS      Root password for mokutil (if needed)

EXAMPLES:
    $0 --import                    # Enroll default MOK
    $0 --import -f /path/MOK.der   # Enroll specific certificate
    $0 --list                      # Show enrolled MOKs
    $0 --test                      # Check if our MOK is enrolled

NOTES:
- Requires root privileges
- System must be booted in UEFI mode with Secure Boot enabled
- After import, reboot and complete enrollment in MokManager UI
- The one-time password is only used during the next boot
EOF
}

# Parse arguments
ACTION=""
MOK_FILE=""
PASSWORD=""
ROOT_PW=""

while [[ $# -gt 0 ]]; do
    case $1 in
        -h|--help)
            usage
            exit 0
            ;;
        -d|--dir)
            MOK_DIR="$2"
            MOK_DER="${MOK_DIR}/MOK.der"
            shift 2
            ;;
        -f|--file)
            MOK_FILE="$2"
            shift 2
            ;;
        --import)
            ACTION="import"
            shift
            ;;
        --delete)
            ACTION="delete"
            shift
            ;;
        --list)
            ACTION="list"
            shift
            ;;
        --test)
            ACTION="test"
            shift
            ;;
        --password)
            PASSWORD="$2"
            shift 2
            ;;
        --root-pw)
            ROOT_PW="$2"
            shift 2
            ;;
        *)
            log_error "Unknown option: $1"
            usage
            exit 1
            ;;
    esac
done

# Default action
[[ -z "${ACTION}" ]] && ACTION="import"

# Use provided file or default
[[ -n "${MOK_FILE}" ]] && MOK_DER="${MOK_FILE}"

# Check requirements
require_cmd mokutil
require_cmd efibootmgr

# Check UEFI
[[ -d /sys/firmware/efi ]] || die "System not booted in UEFI mode"

# Check Secure Boot status
SB_STATUS=$(mokutil --sb-state 2>/dev/null | awk '{print $2}' || echo "unknown")
log_info "Secure Boot state: ${SB_STATUS}"

case "${ACTION}" in
    import)
        [[ -f "${MOK_DER}" ]] || die "MOK certificate not found: ${MOK_DER}"

        log_info "Enrolling MOK: ${MOK_DER}"

        # Prepare mokutil command
        MOKUTIL_CMD="mokutil --import ${MOK_DER}"

        if [[ -n "${PASSWORD}" ]]; then
            # Use provided password (not recommended for production)
            echo "${PASSWORD}" | ${MOKUTIL_CMD} --root-pw "${ROOT_PW:-}" 2>/dev/null || \
                ${MOKUTIL_CMD} --root-pw "${ROOT_PW:-}" || die "Failed to enroll MOK"
        else
            # Interactive password entry
            ${MOKUTIL_CMD} --root-pw "${ROOT_PW:-}" || die "Failed to enroll MOK"
        fi

        log_success "MOK enrollment requested!"
        echo
        echo "=== NEXT STEPS ==="
        echo "1. Reboot the system"
        echo "2. MokManager (blue screen) will appear"
        echo "3. Select 'Enroll MOK' -> 'Continue' -> 'Yes'"
        echo "4. Enter the one-time password you just set"
        echo "5. Select 'Reboot'"
        echo
        echo "After reboot, verify with: $0 --test"
        ;;

    delete)
        log_info "Deleting enrolled MOK..."
        mokutil --delete "${MOK_DER}" --root-pw "${ROOT_PW:-}" || die "Failed to delete MOK"
        log_success "MOK deletion requested. Reboot to complete."
        ;;

    list)
        log_info "Enrolled MOK certificates:"
        mokutil --list-enrolled || die "Failed to list enrolled MOKs"
        ;;

    test)
        [[ -f "${MOK_DER}" ]] || die "MOK certificate not found: ${MOK_DER}"

        log_info "Checking if MOK is enrolled..."

        # Get hash of our MOK
        OUR_HASH=$(openssl x509 -in "${MOK_DER}" -inform der -noout -fingerprint -sha256 2>/dev/null | cut -d= -f2 | tr -d ':' | tr '[:upper:]' '[:lower:]')

        if [[ -z "${OUR_HASH}" ]]; then
            die "Could not compute hash of ${MOK_DER}"
        fi

        log_info "Our MOK SHA256: ${OUR_HASH}"

        # Check enrolled MOKs
        ENROLLED=$(mokutil --list-enrolled 2>/dev/null | grep -i "${OUR_HASH}" || true)

        if [[ -n "${ENROLLED}" ]]; then
            log_success "MOK IS ENROLLED!"
            echo "${ENROLLED}"
        else
            log_warn "MOK is NOT enrolled"
            echo "Run $0 --import to enroll"
            exit 1
        fi
        ;;

    *)
        die "Unknown action: ${ACTION}"
        ;;
esac