#!/bin/bash
# Customize RustOS Recovery ISO
# Add/remove files, modify configs, inject scripts

set -euo pipefail

ISO_FILE=""
OUTPUT_ISO=""
WORK_DIR="/tmp/iso-customize"
SCRIPTS_DIR=""
CONFIG_FILE=""
KERNEL_PARAMS=""

usage() {
    cat <<EOF
Usage: customize-iso.sh [OPTIONS] INPUT_ISO OUTPUT_ISO

Options:
  -s, --scripts DIR       Directory of scripts to add to /usr/local/bin
  -c, --config FILE       Configuration file to add to /etc/recovery.conf
  -k, --kernel-params STR Additional kernel parameters
  -w, --work-dir DIR      Working directory (default: /tmp/iso-customize)
  -h, --help              Show this help

Examples:
  customize-iso.sh -s ./my-scripts -c ./my-config.conf input.iso output.iso
  customize-iso.sh -k "rd.live.image debug" input.iso output.iso
EOF
}

while [[ $# -gt 0 ]]; do
    case $1 in
        -s|--scripts) SCRIPTS_DIR="$2"; shift 2 ;;
        -c|--config) CONFIG_FILE="$2"; shift 2 ;;
        -k|--kernel-params) KERNEL_PARAMS="$2"; shift 2 ;;
        -w|--work-dir) WORK_DIR="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *)
            if [[ -z "$ISO_FILE" ]]; then
                ISO_FILE="$1"
            elif [[ -z "$OUTPUT_ISO" ]]; then
                OUTPUT_ISO="$1"
            else
                echo "Too many arguments"
                usage
                exit 1
            fi
            shift
            ;;
    esac
done

[[ -z "$ISO_FILE" || -z "$OUTPUT_ISO" ]] && { usage; exit 1; }
[[ ! -f "$ISO_FILE" ]] && { echo "Input ISO not found: $ISO_FILE"; exit 1; }

# Clean up previous work dir
rm -rf "$WORK_DIR"
mkdir -p "$WORK_DIR"

echo "=== Customizing ISO ==="
echo "Input:  $ISO_FILE"
echo "Output: $OUTPUT_ISO"
echo "Work:   $WORK_DIR"

# Extract ISO
echo "Extracting ISO..."
xorriso -osirrox on -indev "$ISO_FILE" -extract / "$WORK_DIR/iso"

# Add scripts
if [[ -n "$SCRIPTS_DIR" && -d "$SCRIPTS_DIR" ]]; then
    echo "Adding scripts from $SCRIPTS_DIR..."
    mkdir -p "$WORK_DIR/iso/live-root/usr/local/bin"
    cp "$SCRIPTS_DIR"/* "$WORK_DIR/iso/live-root/usr/local/bin/"
    chmod +x "$WORK_DIR/iso/live-root/usr/local/bin/"*
fi

# Add config
if [[ -n "$CONFIG_FILE" && -f "$CONFIG_FILE" ]]; then
    echo "Adding config $CONFIG_FILE..."
    mkdir -p "$WORK_DIR/iso/live-root/etc"
    cp "$CONFIG_FILE" "$WORK_DIR/iso/live-root/etc/recovery.conf"
fi

# Modify kernel parameters
if [[ -n "$KERNEL_PARAMS" ]]; then
    echo "Modifying kernel parameters..."
    GRUB_CFG="$WORK_DIR/iso/boot/grub/grub.cfg"
    if [[ -f "$GRUB_CFG" ]]; then
        sed -i "s|rd.live.image quiet|rd.live.image quiet $KERNEL_PARAMS|g" "$GRUB_CFG"
    fi
    
    GRUB_EFI_CFG="$WORK_DIR/iso/efi/boot/grub.cfg"
    if [[ -f "$GRUB_EFI_CFG" ]]; then
        sed -i "s|rd.live.image quiet|rd.live.image quiet $KERNEL_PARAMS|g" "$GRUB_EFI_CFG"
    fi
    
    SYSLINUX_CFG="$WORK_DIR/iso/boot/syslinux/syslinux.cfg"
    if [[ -f "$SYSLINUX_CFG" ]]; then
        sed -i "s|rd.live.image quiet|rd.live.image quiet $KERNEL_PARAMS|g" "$SYSLINUX_CFG"
    fi
fi

# Rebuild squashfs if live-root was modified
if [[ -d "$WORK_DIR/iso/live-root" ]]; then
    echo "Rebuilding squashfs..."
    mksquashfs "$WORK_DIR/iso/live-root" "$WORK_DIR/iso/live/filesystem.squashfs" \
        -comp zstd -Xcompression-level 19 -b 1M -noappend
    rm -rf "$WORK_DIR/iso/live-root"
fi

# Recreate ISO
echo "Creating customized ISO..."
xorriso -as mkisofs \
    -iso-level 3 \
    -full-iso9660-filenames \
    -volid "RustOS-Recovery" \
    -appid "RustOS Recovery Live ISO" \
    -publisher "RustOS Project" \
    -preparer "RustOS Recovery Builder" \
    -eltorito-boot boot/grub/bios.img \
    -eltorito-catalog boot/grub/boot.cat \
    -no-emul-boot -boot-load-size 4 -boot-info-table \
    -eltorito-alt-boot \
    -eltorito-boot efi/boot/bootx64.efi \
    -eltorito-catalog efi/boot/boot.cat \
    -no-emul-boot \
    -isohybrid-gpt-basdat \
    -isohybrid-apm-hfsplus \
    -output "$OUTPUT_ISO" \
    "$WORK_DIR/iso"

echo "Customized ISO created: $OUTPUT_ISO"
ls -lh "$OUTPUT_ISO"

# Cleanup
rm -rf "$WORK_DIR"