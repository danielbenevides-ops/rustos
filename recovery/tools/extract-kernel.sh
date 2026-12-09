#!/bin/bash
# Extract kernel and initramfs from RustOS Recovery ISO

set -euo pipefail

ISO_FILE=""
OUTPUT_DIR="./extracted"

usage() {
    cat <<EOF
Usage: extract-kernel.sh [OPTIONS] ISO_FILE [OUTPUT_DIR]

Options:
  -k, --kernel-only      Extract only kernel
  -i, --initramfs-only   Extract only initramfs
  -s, --squashfs-only    Extract only squashfs
  -a, --all              Extract all (default)
  -h, --help             Show this help

Examples:
  extract-kernel.sh rustos-recovery.iso
  extract-kernel.sh -k rustos-recovery.iso ./kernel
  extract-kernel.sh -i rustos-recovery.iso ./initramfs
EOF
}

EXTRACT_KERNEL=true
EXTRACT_INITRAMFS=true
EXTRACT_SQUASHFS=true

while [[ $# -gt 0 ]]; do
    case $1 in
        -k|--kernel-only) EXTRACT_KERNEL=true; EXTRACT_INITRAMFS=false; EXTRACT_SQUASHFS=false; shift ;;
        -i|--initramfs-only) EXTRACT_KERNEL=false; EXTRACT_INITRAMFS=true; EXTRACT_SQUASHFS=false; shift ;;
        -s|--squashfs-only) EXTRACT_KERNEL=false; EXTRACT_INITRAMFS=false; EXTRACT_SQUASHFS=true; shift ;;
        -a|--all) EXTRACT_KERNEL=true; EXTRACT_INITRAMFS=true; EXTRACT_SQUASHFS=true; shift ;;
        -h|--help) usage; exit 0 ;;
        *)
            if [[ -z "$ISO_FILE" ]]; then
                ISO_FILE="$1"
            elif [[ -z "$OUTPUT_DIR" ]]; then
                OUTPUT_DIR="$1"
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

mkdir -p "$OUTPUT_DIR"

echo "Extracting from $ISO_FILE to $OUTPUT_DIR..."

# Create temporary mount point
TMP_MNT=$(mktemp -d)
trap "umount $TMP_MNT 2>/dev/null || true; rmdir $TMP_MNT 2>/dev/null || true" EXIT

mount -o loop,ro "$ISO_FILE" "$TMP_MNT"

if [[ "$EXTRACT_KERNEL" == "true" ]]; then
    if [[ -f "$TMP_MNT/live/vmlinuz" ]]; then
        cp "$TMP_MNT/live/vmlinuz" "$OUTPUT_DIR/vmlinuz"
        echo "✓ Kernel extracted: $OUTPUT_DIR/vmlinuz"
        file "$OUTPUT_DIR/vmlinuz"
    else
        echo "✗ Kernel not found in ISO"
    fi
fi

if [[ "$EXTRACT_INITRAMFS" == "true" ]]; then
    if [[ -f "$TMP_MNT/live/initramfs.img" ]]; then
        cp "$TMP_MNT/live/initramfs.img" "$OUTPUT_DIR/initramfs.img"
        echo "✓ Initramfs extracted: $OUTPUT_DIR/initramfs.img"
        file "$OUTPUT_DIR/initramfs.img"
    else
        echo "✗ Initramfs not found in ISO"
    fi
fi

if [[ "$EXTRACT_SQUASHFS" == "true" ]]; then
    if [[ -f "$TMP_MNT/live/filesystem.squashfs" ]]; then
        cp "$TMP_MNT/live/filesystem.squashfs" "$OUTPUT_DIR/filesystem.squashfs"
        echo "✓ Squashfs extracted: $OUTPUT_DIR/filesystem.squashfs"
        echo "  Size: $(du -h "$OUTPUT_DIR/filesystem.squashfs" | cut -f1)"
    else
        echo "✗ Squashfs not found in ISO"
    fi
fi

# Extract GRUB config
if [[ -f "$TMP_MNT/boot/grub/grub.cfg" ]]; then
    cp "$TMP_MNT/boot/grub/grub.cfg" "$OUTPUT_DIR/grub.cfg"
    echo "✓ GRUB config extracted: $OUTPUT_DIR/grub.cfg"
fi

# Extract UEFI GRUB config
if [[ -f "$TMP_MNT/efi/boot/grub.cfg" ]]; then
    cp "$TMP_MNT/efi/boot/grub.cfg" "$OUTPUT_DIR/grub-uefi.cfg"
    echo "✓ UEFI GRUB config extracted: $OUTPUT_DIR/grub-uefi.cfg"
fi

umount "$TMP_MNT"

echo ""
echo "Extraction complete. Files in $OUTPUT_DIR:"
ls -lh "$OUTPUT_DIR"