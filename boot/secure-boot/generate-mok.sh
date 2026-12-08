#!/usr/bin/env bash
#
# RUSTOS Secure Boot MOK Key Generator
# Generates Machine Owner Keys for Secure Boot enrollment
#

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MOK_DIR="${MOK_DIR:-${SCRIPT_DIR}/../work/mok}"
VALIDITY_DAYS="${VALIDITY_DAYS:-3650}"  # 10 years
KEY_SIZE="${KEY_SIZE:-4096}"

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

Generate MOK (Machine Owner Key) for RUSTOS Secure Boot.

OPTIONS:
    -h, --help              Show this help
    -d, --dir DIR           Output directory (default: work/mok)
    -v, --validity DAYS     Certificate validity in days (default: 3650)
    -s, --size BITS         RSA key size (default: 4096)
    --cn NAME               Common Name (default: RUSTOS Secure Boot)
    --force                 Overwrite existing keys

ENVIRONMENT:
    MOK_DIR                 Output directory
    VALIDITY_DAYS           Certificate validity
    KEY_SIZE                RSA key size

OUTPUT FILES:
    MOK.priv          Private key (PEM)
    MOK.pem           Certificate (PEM)
    MOK.der           Certificate (DER) - for MOK enrollment
    MOK.pub           Public key (PEM) - for kernel signing
    MOK.cer           Certificate (DER) - alternative name
    MOK.esl           EFI Signature List - for db/dbx
    MOK.auth          Authenticated variable - for KeyTool

EOF
}

# Parse arguments
FORCE=false
CN="RUSTOS Secure Boot"

while [[ $# -gt 0 ]]; do
    case $1 in
        -h|--help)
            usage
            exit 0
            ;;
        -d|--dir)
            MOK_DIR="$2"
            shift 2
            ;;
        -v|--validity)
            VALIDITY_DAYS="$2"
            shift 2
            ;;
        -s|--size)
            KEY_SIZE="$2"
            shift 2
            ;;
        --cn)
            CN="$2"
            shift 2
            ;;
        --force)
            FORCE=true
            shift
            ;;
        *)
            log_error "Unknown option: $1"
            usage
            exit 1
            ;;
    esac
done

# Check requirements
require_cmd openssl
require_cmd cert-to-efi-sig-list 2>/dev/null || log_warn "cert-to-efi-sig-list not found (sbsigntools package)"
require_cmd sign-efi-sig-list 2>/dev/null || log_warn "sign-efi-sig-list not found (sbsigntools package)"

# Check if keys exist
if [[ -f "${MOK_DIR}/MOK.priv" && "${FORCE}" != "true" ]]; then
    log_warn "Keys already exist in ${MOK_DIR}. Use --force to overwrite."
    exit 0
fi

log_info "Generating MOK keys in ${MOK_DIR}..."
mkdir -p "${MOK_DIR}"

# Generate private key and self-signed certificate
log_info "Generating RSA ${KEY_SIZE}-bit key and self-signed certificate..."
openssl req -newkey "rsa:${KEY_SIZE}" -nodes \
    -keyout "${MOK_DIR}/MOK.priv" \
    -subj "/CN=${CN}" \
    -x509 -days "${VALIDITY_DAYS}" \
    -out "${MOK_DIR}/MOK.pem" \
    -addext "basicConstraints=critical,CA:FALSE" \
    -addext "keyUsage=digitalSignature" \
    -addext "extendedKeyUsage=codeSigning,1.3.6.1.4.1.311.10.3.1" 2>/dev/null || \
    die "Failed to generate MOK key"

# Set restrictive permissions
chmod 600 "${MOK_DIR}/MOK.priv"
chmod 644 "${MOK_DIR}/MOK.pem"

# Generate DER format for MOK enrollment
log_info "Generating DER certificate for MOK enrollment..."
openssl x509 -in "${MOK_DIR}/MOK.pem" -outform der -out "${MOK_DIR}/MOK.der" || \
    die "Failed to convert to DER"

# Generate public key for kernel module signing
log_info "Extracting public key..."
openssl x509 -in "${MOK_DIR}/MOK.pem" -pubkey -noout > "${MOK_DIR}/MOK.pub" || \
    die "Failed to extract public key"

# Generate .cer (alternative DER name)
cp "${MOK_DIR}/MOK.der" "${MOK_DIR}/MOK.cer"

# Generate EFI Signature List (.esl) if tools available
if command -v cert-to-efi-sig-list >/dev/null 2>&1; then
    log_info "Generating EFI Signature List..."
    cert-to-efi-sig-list -g "$(uuidgen)" "${MOK_DIR}/MOK.pem" "${MOK_DIR}/MOK.esl" 2>/dev/null || \
        log_warn "Failed to generate EFI Signature List"

    # Generate authenticated variable (.auth) for KeyTool
    if command -v sign-efi-sig-list >/dev/null 2>&1 && [[ -f "${MOK_DIR}/MOK.esl" ]]; then
        log_info "Generating authenticated variable for KeyTool..."
        sign-efi-sig-list -t "$(date --date='1 second' +'%Y-%m-%d %H:%M:%S')" \
            -k "${MOK_DIR}/MOK.priv" -c "${MOK_DIR}/MOK.pem" \
            db "${MOK_DIR}/MOK.esl" "${MOK_DIR}/MOK.auth" 2>/dev/null || \
            log_warn "Failed to generate authenticated variable"
    fi
fi

# Generate PKCS#7 for kernel signing (alternative format)
openssl crl2pkcs7 -nocrl -certfile "${MOK_DIR}/MOK.pem" -outform DER -out "${MOK_DIR}/MOK.p7b" 2>/dev/null || true

# Display summary
log_success "MOK keys generated successfully!"
echo
echo "Files created in ${MOK_DIR}:"
ls -la "${MOK_DIR}/"
echo
echo "=== NEXT STEPS ==="
echo "1. Enroll MOK.der in UEFI firmware:"
echo "   mokutil --import ${MOK_DIR}/MOK.der"
echo "   (Will prompt for one-time password, then reboot)"
echo
echo "2. Verify enrollment:"
echo "   mokutil --list-enrolled"
echo
echo "3. For kernel signing, use:"
echo "   Private key: ${MOK_DIR}/MOK.priv"
echo "   Certificate: ${MOK_DIR}/MOK.pem"
echo
echo "4. For systemd-boot/shim, copy to EFI partition:"
echo "   cp ${MOK_DIR}/MOK.der /boot/efi/EFI/BOOT/"
echo
echo "=== SECURITY NOTES ==="
echo "- Keep MOK.priv secure! Anyone with this key can sign bootloaders/kernels"
echo "- MOK.der is public and can be shared for enrollment"
echo "- Backup MOK.priv and MOK.pem to secure offline storage"
echo "- Consider using a hardware token (YubiKey, Nitrokey) for the private key"