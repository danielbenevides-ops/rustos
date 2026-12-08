#!/bin/bash
# Generate GPG key for Duplicity
# Run once during initial setup

set -euo pipefail

GPG_DIR="/etc/backup/gpg"
KEY_EMAIL="backup@rustos.local"
KEY_NAME="rustos Backup"

mkdir -p "$GPG_DIR"
chmod 700 "$GPG_DIR"

echo "Generating GPG key for Duplicity..."

# Create GPG batch config
cat > "$GPG_DIR/gpg-batch.conf" <<EOF
%echo Generating GPG key for Duplicity
Key-Type: RSA
Key-Length: 4096
Subkey-Type: RSA
Subkey-Length: 4096
Name-Real: $KEY_NAME
Name-Email: $KEY_EMAIL
Expire-Date: 0
Passphrase: $(cat /etc/backup/duplicity.gpg-passphrase 2>/dev/null || echo "CHANGE_ME")
%commit
%echo Done
EOF

# Generate key
gpg --homedir "$GPG_DIR" --batch --generate-key "$GPG_DIR/gpg-batch.conf"

# Get key ID
KEY_ID=$(gpg --homedir "$GPG_DIR" --list-secret-keys --with-colons | grep ^sec | cut -d: -f5 | head -1)

echo "GPG key generated: $KEY_ID"

# Export public key
gpg --homedir "$GPG_DIR" --export --armor "$KEY_ID" > "$GPG_DIR/public.key"

# Export private key (encrypted)
gpg --homedir "$GPG_DIR" --export-secret-keys --armor "$KEY_ID" > "$GPG_DIR/private.key"

chmod 600 "$GPG_DIR"/*.key

echo "Public key saved to $GPG_DIR/public.key"
echo "Private key saved to $GPG_DIR/private.key"
echo ""
echo "Add to /etc/backup/backup.conf:"
echo "DUPLICITY_GPG_KEY=\"$KEY_ID\""
echo ""
echo "IMPORTANT: Backup the private key and passphrase to a secure offline location!"