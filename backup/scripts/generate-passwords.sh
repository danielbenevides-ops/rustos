#!/bin/bash
# Generate secure passwords for backup encryption
# Run once during initial setup

set -euo pipefail

PASS_DIR="/etc/backup"

mkdir -p "$PASS_DIR"
chmod 700 "$PASS_DIR"

echo "Generating encryption passwords..."

# Generate random passwords
RESTIC_PASS=$(openssl rand -base64 48 | tr -d "=+/" | cut -c1-64)
BORG_PASS=$(openssl rand -base64 48 | tr -d "=+/" | cut -c1-64)
KOPIA_PASS=$(openssl rand -base64 48 | tr -d "=+/" | cut -c1-64)
DUPLICITY_PASS=$(openssl rand -base64 48 | tr -d "=+/" | cut -c1-64)
RCLONE_PASS=$(openssl rand -base64 32 | tr -d "=+/" | cut -c1-44)
RCLONE_SALT=$(openssl rand -base64 32 | tr -d "=+/" | cut -c1-44)

# Save to files
echo "$RESTIC_PASS" > "$PASS_DIR/restic.password"
echo "$BORG_PASS" > "$PASS_DIR/borg.passphrase"
echo "$KOPIA_PASS" > "$PASS_DIR/kopia.password"
echo "$DUPLICITY_PASS" > "$PASS_DIR/duplicity.gpg-passphrase"

chmod 600 "$PASS_DIR"/*.password "$PASS_DIR"/*.passphrase

echo "Passwords generated and saved to $PASS_DIR/"
echo ""
echo "IMPORTANT: Backup these passwords to a secure location!"
echo ""
echo "Restic:      $RESTIC_PASS"
echo "Borg:        $BORG_PASS"
echo "Kopia:       $KOPIA_PASS"
echo "Duplicity:   $DUPLICITY_PASS"
echo "Rclone:      $RCLONE_PASS"
echo "Rclone Salt: $RCLONE_SALT"
echo ""
echo "Update /etc/rclone/rclone.conf with the rclone passwords."