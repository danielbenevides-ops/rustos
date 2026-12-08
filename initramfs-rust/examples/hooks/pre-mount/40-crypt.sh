#!/bin/sh
# Open LUKS encrypted devices

set -e

if ! command -v cryptsetup >/dev/null 2>&1; then
    echo "cryptsetup not available, skipping LUKS"
    exit 0
fi

echo "Processing LUKS encrypted devices..."

# Process /etc/crypttab if it exists
if [ -f /etc/crypttab ]; then
    while read -r name device password options; do
        # Skip comments and empty lines
        case "$name" in
            \#*|"") continue ;;
        esac

        echo "  Opening LUKS device: $name ($device)"

        # Build cryptsetup options
        opts=""
        case "$options" in
            *discard*) opts="$opts --allow-discards" ;;
            *readonly*) opts="$opts --readonly" ;;
            *keyfile*) opts="$opts --key-file=$password" ;;
            *) opts="$opts --key-file=-" ;;
        esac

        # Try to open
        if [ "$password" = "none" ] || [ "$password" = "-" ]; then
            # Interactive password prompt
            cryptsetup luksOpen $opts "$device" "$name" || echo "  Warning: failed to open $device"
        else
            # Key file
            cryptsetup luksOpen $opts --key-file="$password" "$device" "$name" || echo "  Warning: failed to open $device"
        fi
    done < /etc/crypttab
fi

echo "LUKS processing complete."