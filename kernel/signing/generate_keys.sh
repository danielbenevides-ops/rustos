#!/bin/bash
# Generate Signing Keys for Kernel Modules
# Creates MOK-compatible keys for Secure Boot

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
KEY_DIR="${KEY_DIR:-$SCRIPT_DIR/keys}"
KEY_NAME="${KEY_NAME:-kernel_module_signing}"
VALIDITY_DAYS="${VALIDITY_DAYS:-3650}"  # 10 years
KEY_SIZE="${KEY_SIZE:-4096}"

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
Usage: $0 [OPTIONS]

Generate signing keys for kernel modules (MOK/Secure Boot compatible).

Options:
    -d, --key-dir DIR       Output directory for keys (default: $KEY_DIR)
    -n, --name NAME         Base name for key files (default: $KEY_NAME)
    -v, --validity DAYS     Certificate validity in days (default: $VALIDITY_DAYS)
    -s, --key-size BITS     RSA key size in bits (default: $KEY_SIZE)
    -h, --help              Show this help

Environment Variables:
    KEY_DIR        Output directory
    KEY_NAME       Base name for keys
    VALIDITY_DAYS  Certificate validity
    KEY_SIZE       RSA key size

Output Files:
    \$KEY_DIR/\$KEY_NAME_key.pem      Private key (PEM)
    \$KEY_DIR/\$KEY_NAME_cert.pem     Public certificate (PEM)
    \$KEY_DIR/\$KEY_NAME_cert.der     Public certificate (DER)
    \$KEY_DIR/\$KEY_NAME_pubkey.x509  Public key for kernel (X.509)

Example:
    $0 --key-dir /etc/kernel/keys --name my_signing_key
EOF
}

while [[ $# -gt 0 ]]; do
    case $1 in
        -d|--key-dir)
            KEY_DIR="$2"
            shift 2
            ;;
        -n|--name)
            KEY_NAME="$2"
            shift 2
            ;;
        -v|--validity)
            VALIDITY_DAYS="$2"
            shift 2
            ;;
        -s|--key-size)
            KEY_SIZE="$2"
            shift 2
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

# Create key directory
mkdir -p "$KEY_DIR"
chmod 700 "$KEY_DIR"

PRIVATE_KEY="$KEY_DIR/${KEY_NAME}_key.pem"
CERT_PEM="$KEY_DIR/${KEY_NAME}_cert.pem"
CERT_DER="$KEY_DIR/${KEY_NAME}_cert.der"
PUBKEY_X509="$KEY_DIR/${KEY_NAME}_pubkey.x509"

log_info "Generating kernel module signing keys..."
log_info "Directory: $KEY_DIR"
log_info "Key name: $KEY_NAME"
log_info "Validity: $VALIDITY_DAYS days"
log_info "Key size: $KEY_SIZE bits"

# Check for openssl
if ! command -v openssl &> /dev/null; then
    log_error "openssl not found. Install openssl package."
    exit 1
fi

# Generate private key
log_info "Generating RSA private key ($KEY_SIZE bits)..."
if ! openssl genrsa -out "$PRIVATE_KEY" "$KEY_SIZE"; then
    log_error "Failed to generate private key"
    exit 1
fi
chmod 600 "$PRIVATE_KEY"
log_success "Private key: $PRIVATE_KEY"

# Generate self-signed certificate
log_info "Generating self-signed X.509 certificate..."
SUBJECT="/CN=$KEY_NAME Kernel Module Signing Key/OU=Kernel Modules/O=Rust-for-Linux"
if ! openssl req -new -x509 -key "$PRIVATE_KEY" -out "$CERT_PEM" \
    -days "$VALIDITY_DAYS" -subj "$SUBJECT" -sha256; then
    log_error "Failed to generate certificate"
    exit 1
fi
log_success "Certificate (PEM): $CERT_PEM"

# Convert to DER format (for MOK enrollment)
log_info "Converting certificate to DER format..."
if ! openssl x509 -in "$CERT_PEM" -outform der -out "$CERT_DER"; then
    log_error "Failed to convert to DER"
    exit 1
fi
log_success "Certificate (DER): $CERT_DER"

# Extract public key in X.509 format for kernel
log_info "Extracting public key for kernel..."
if ! openssl x509 -in "$CERT_PEM" -pubkey -noout > "$PUBKEY_X509"; then
    log_error "Failed to extract public key"
    exit 1
fi
log_success "Public key (X.509): $PUBKEY_X509"

# Verify the key pair
log_info "Verifying key pair..."
if openssl rsa -in "$PRIVATE_KEY" -pubout -outform pem | diff - "$PUBKEY_X509" >/dev/null; then
    log_success "Key pair verified successfully"
else
    log_error "Key pair verification failed"
    exit 1
fi

# Display certificate info
log_info "Certificate details:"
openssl x509 -in "$CERT_PEM" -text -noout | head -20

# Create kernel config snippet
CONFIG_SNIPPET="$KEY_DIR/kernel_config_snippet.txt"
cat > "$CONFIG_SNIPPET" <<EOF
# Add to kernel .config for module signing:
CONFIG_MODULE_SIG=y
CONFIG_MODULE_SIG_ALL=y
CONFIG_MODULE_SIG_SHA512=y
CONFIG_MODULE_SIG_KEY="$(realpath "$PRIVATE_KEY")"
CONFIG_SYSTEM_TRUSTED_KEYS="$(realpath "$CERT_PEM")"
CONFIG_SYSTEM_EXTRA_CERTIFICATE=y
CONFIG_SYSTEM_EXTRA_CERTIFICATE_SIZE=4096
EOF

log_info "Kernel config snippet saved to: $CONFIG_SNIPPET"
cat "$CONFIG_SNIPPET"

# Create mokutil enrollment command
ENROLL_CMD="$KEY_DIR/enroll_mok.sh"
cat > "$ENROLL_CMD" <<EOF
#!/bin/bash
# MOK Enrollment Script
# Run this after reboot to enroll the key

mokutil --import "$(realpath "$CERT_DER")"
echo "Reboot and complete enrollment in MOK manager (blue screen)"
EOF
chmod +x "$ENROLL_CMD"
log_info "MOK enrollment script: $ENROLL_CMD"

# Summary
echo
log_success "Key generation complete!"
echo
echo "Files created:"
echo "  Private key:     $PRIVATE_KEY"
echo "  Certificate:     $CERT_PEM"
echo "  Certificate:     $CERT_DER (for MOK)"
echo "  Public key:      $PUBKEY_X509 (for kernel)"
echo "  Kernel config:   $CONFIG_SNIPPET"
echo "  Enroll script:   $ENROLL_CMD"
echo
echo "To use with kernel build, add to .config:"
cat "$CONFIG_SNIPPET"
echo
echo "To enroll in MOK (run after reboot):"
echo "  $ENROLL_CMD"
echo
echo "To sign a module:"
echo "  $SCRIPT_DIR/sign_module.sh --key-dir $KEY_DIR <module.ko>"