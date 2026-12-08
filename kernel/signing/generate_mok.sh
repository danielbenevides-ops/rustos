#!/bin/bash
# Generate MOK (Machine Owner Key) for kernel module signing
# This script creates a key pair and certificate for signing kernel modules

set -e

# Configuration
KEY_DIR="$(dirname "$0")"
KEY_NAME="MOK"
KEY_SIZE=2048
VALIDITY_DAYS=36500  # ~100 years
SUBJECT="/CN=Rust Kernel Module Signing/"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

echo -e "${GREEN}Generating MOK key pair for kernel module signing...${NC}"

# Create key directory if it doesn't exist
mkdir -p "$KEY_DIR"

# Generate private key
echo "Generating RSA private key (${KEY_SIZE} bits)..."
openssl genrsa -out "${KEY_DIR}/${KEY_NAME}.priv" ${KEY_SIZE}

# Generate public key (DER format for MOK)
echo "Generating public key (DER format)..."
openssl rsa -in "${KEY_DIR}/${KEY_NAME}.priv" -pubout -outform DER -out "${KEY_DIR}/${KEY_NAME}.der"

# Generate self-signed certificate (PEM format)
echo "Generating self-signed certificate (PEM format)..."
openssl req -new -x509 -key "${KEY_DIR}/${KEY_NAME}.priv" \
    -out "${KEY_DIR}/${KEY_NAME}.pem" \
    -days ${VALIDITY_DAYS} \
    -subj "${SUBJECT}"

# Generate certificate in DER format (for MOK import)
echo "Generating certificate (DER format for MOK)..."
openssl x509 -in "${KEY_DIR}/${KEY_NAME}.pem" -outform DER -out "${KEY_DIR}/${KEY_NAME}.der"

# Display certificate info
echo -e "\n${GREEN}Certificate information:${NC}"
openssl x509 -in "${KEY_DIR}/${KEY_NAME}.pem" -text -noout | head -20

# Set permissions
chmod 600 "${KEY_DIR}/${KEY_NAME}.priv"
chmod 644 "${KEY_DIR}/${KEY_NAME}.der" "${KEY_DIR}/${KEY_NAME}.pem"

echo -e "\n${GREEN}MOK key pair generated successfully!${NC}"
echo -e "Private key: ${KEY_DIR}/${KEY_NAME}.priv"
echo -e "Public key (DER): ${KEY_DIR}/${KEY_NAME}.der"
echo -e "Certificate (PEM): ${KEY_DIR}/${KEY_NAME}.pem"
echo -e "\n${YELLOW}To enroll the key in UEFI Secure Boot:${NC}"
echo -e "  mokutil --import ${KEY_DIR}/${KEY_NAME}.der"
echo -e "\n${YELLOW}To sign a kernel module:${NC}"
echo -e "  scripts/sign-file sha256 ${KEY_DIR}/${KEY_NAME}.priv ${KEY_DIR}/${KEY_NAME}.der module.ko"
echo -e "\n${YELLOW}To verify a signed module:${NC}"
echo -e "  modinfo -F signer module.ko"
echo -e "  modinfo -F sig_key module.ko"

# Create a helper script for signing
cat > "${KEY_DIR}/sign_module.sh" << 'EOF'
#!/bin/bash
# Helper script to sign kernel modules

KEY_DIR="$(dirname "$0")"
PRIV_KEY="${KEY_DIR}/MOK.priv"
CERT="${KEY_DIR}/MOK.der"
SIGN_TOOL="/usr/src/kernels/$(uname -r)/scripts/sign-file"

if [ $# -lt 1 ]; then
    echo "Usage: $0 <module.ko> [module2.ko ...]"
    exit 1
fi

if [ ! -f "$PRIV_KEY" ] || [ ! -f "$CERT" ]; then
    echo "Error: MOK keys not found. Run generate_mok.sh first."
    exit 1
fi

if [ ! -f "$SIGN_TOOL" ]; then
    # Try to find sign-file in kernel build directory
    SIGN_TOOL="$(find /lib/modules/$(uname -r) -name sign-file 2>/dev/null | head -1)"
    if [ -z "$SIGN_TOOL" ]; then
        echo "Error: sign-file tool not found. Install kernel-devel package."
        exit 1
    fi
fi

for module in "$@"; do
    if [ ! -f "$module" ]; then
        echo "Warning: $module not found, skipping"
        continue
    fi

    echo "Signing $module..."
    "$SIGN_TOOL" sha256 "$PRIV_KEY" "$CERT" "$module"
    echo "Signed: $module"
done
EOF

chmod +x "${KEY_DIR}/sign_module.sh"
echo -e "\n${GREEN}Created helper script: ${KEY_DIR}/sign_module.sh${NC}"