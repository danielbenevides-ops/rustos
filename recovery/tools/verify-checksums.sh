#!/bin/bash
# Checksum Verification for RustOS Recovery ISO

set -euo pipefail

ISO_FILE=""
CHECKSUM_FILE=""
ALGORITHM="sha256"

usage() {
    cat <<EOF
Usage: verify-checksums.sh [OPTIONS] ISO_FILE [CHECKSUM_FILE]

Options:
  -a, --algorithm ALGO  Checksum algorithm: sha256, sha512, md5 (default: sha256)
  -h, --help            Show this help

Examples:
  verify-checksums.sh rustos-recovery.iso
  verify-checksums.sh rustos-recovery.iso SHA256SUMS
  verify-checksums.sh -a sha512 rustos-recovery.iso SHA512SUMS
EOF
}

while [[ $# -gt 0 ]]; do
    case $1 in
        -a|--algorithm) ALGORITHM="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *)
            if [[ -z "$ISO_FILE" ]]; then
                ISO_FILE="$1"
            elif [[ -z "$CHECKSUM_FILE" ]]; then
                CHECKSUM_FILE="$1"
            else
                echo "Too many arguments"
                usage
                exit 1
            fi
            shift
            ;;
    esac
done

[[ -z "$ISO_FILE" ]] && { usage; exit 1; }
[[ ! -f "$ISO_FILE" ]] && { echo "ISO file not found: $ISO_FILE"; exit 1; }

# Determine checksum file if not provided
if [[ -z "$CHECKSUM_FILE" ]]; then
    case $ALGORITHM in
        sha256) CHECKSUM_FILE="SHA256SUMS" ;;
        sha512) CHECKSUM_FILE="SHA512SUMS" ;;
        md5) CHECKSUM_FILE="MD5SUMS" ;;
        *) echo "Unknown algorithm: $ALGORITHM"; exit 1 ;;
    esac
fi

if [[ ! -f "$CHECKSUM_FILE" ]]; then
    echo "Checksum file not found: $CHECKSUM_FILE"
    echo "Generating checksum for $ISO_FILE..."
    case $ALGORITHM in
        sha256) sha256sum "$ISO_FILE" ;;
        sha512) sha512sum "$ISO_FILE" ;;
        md5) md5sum "$ISO_FILE" ;;
    esac
    exit 0
fi

echo "Verifying $ISO_FILE against $CHECKSUM_FILE ($ALGORITHM)..."

# Extract expected checksum for this file
ISO_BASENAME=$(basename "$ISO_FILE")
EXPECTED=$(grep "$ISO_BASENAME" "$CHECKSUM_FILE" | awk '{print $1}')

if [[ -z "$EXPECTED" ]]; then
    echo "ERROR: No checksum found for $ISO_BASENAME in $CHECKSUM_FILE"
    exit 1
fi

# Calculate actual checksum
case $ALGORITHM in
    sha256) ACTUAL=$(sha256sum "$ISO_FILE" | awk '{print $1}') ;;
    sha512) ACTUAL=$(sha512sum "$ISO_FILE" | awk '{print $1}') ;;
    md5) ACTUAL=$(md5sum "$ISO_FILE" | awk '{print $1}') ;;
esac

echo "Expected: $EXPECTED"
echo "Actual:   $ACTUAL"

if [[ "$EXPECTED" == "$ACTUAL" ]]; then
    echo "✓ Verification PASSED"
    exit 0
else
    echo "✗ Verification FAILED"
    exit 1
fi