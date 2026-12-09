#!/bin/bash
# Test RustOS Recovery ISO in QEMU

set -euo pipefail

ISO_FILE=""
MEMORY="2G"
CORES="2"
UEFI=false
GRAPHICS="gtk"
DISK=""
NETWORK="user"
SERIAL=false

usage() {
    cat <<EOF
Usage: test-iso.sh [OPTIONS] ISO_FILE

Options:
  -m, --memory MEM      Memory (default: 2G)
  -c, --cores N         CPU cores (default: 2)
  -u, --uefi            Use UEFI boot (requires OVMF)
  -g, --graphics TYPE   Graphics: gtk, sdl, vnc, none (default: gtk)
  -d, --disk IMG        Add disk image for testing
  -n, --network TYPE    Network: user, bridge, none (default: user)
  -s, --serial          Enable serial console
  -h, --help            Show this help

Examples:
  test-iso.sh rustos-recovery.iso
  test-iso.sh -u -m 4G rustos-recovery.iso
  test-iso.sh -d test-disk.img -n bridge rustos-recovery.iso
  test-iso.sh -g vnc -s rustos-recovery.iso
EOF
}

while [[ $# -gt 0 ]]; do
    case $1 in
        -m|--memory) MEMORY="$2"; shift 2 ;;
        -c|--cores) CORES="$2"; shift 2 ;;
        -u|--uefi) UEFI=true; shift ;;
        -g|--graphics) GRAPHICS="$2"; shift 2 ;;
        -d|--disk) DISK="$2"; shift 2 ;;
        -n|--network) NETWORK="$2"; shift 2 ;;
        -s|--serial) SERIAL=true; shift ;;
        -h|--help) usage; exit 0 ;;
        *)
            if [[ -z "$ISO_FILE" ]]; then
                ISO_FILE="$1"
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

# Build QEMU command
QEMU_CMD=(qemu-system-x86_64
    -m "$MEMORY"
    -smp "$CORES"
    -cdrom "$ISO_FILE"
    -boot d
)

# UEFI
if [[ "$UEFI" == "true" ]]; then
    OVMF_CODE="/usr/share/edk2/ovmf/OVMF_CODE.fd"
    OVMF_VARS="/usr/share/edk2/ovmf/OVMF_VARS.fd"
    
    if [[ ! -f "$OVMF_CODE" ]]; then
        OVMF_CODE="/usr/share/OVMF/OVMF_CODE.fd"
        OVMF_VARS="/usr/share/OVMF/OVMF_VARS.fd"
    fi
    
    if [[ ! -f "$OVMF_CODE" ]]; then
        echo "OVMF not found. Install edk2-ovmf or ovmf package."
        exit 1
    fi
    
    # Create writable vars file
    VARS_COPY=$(mktemp --suffix=.fd)
    cp "$OVMF_VARS" "$VARS_COPY"
    trap "rm -f $VARS_COPY" EXIT
    
    QEMU_CMD+=(-drive "if=pflash,format=raw,readonly=on,file=$OVMF_CODE")
    QEMU_CMD+=(-drive "if=pflash,format=raw,file=$VARS_COPY")
fi

# Graphics
case $GRAPHICS in
    gtk) QEMU_CMD+=(-display gtk) ;;
    sdl) QEMU_CMD+=(-display sdl) ;;
    vnc) QEMU_CMD+=(-vnc :0) ;;
    none) QEMU_CMD+=(-nographic) ;;
    *) echo "Unknown graphics: $GRAPHICS"; exit 1 ;;
esac

# Disk
if [[ -n "$DISK" ]]; then
    if [[ ! -f "$DISK" ]]; then
        echo "Creating disk image: $DISK"
        qemu-img create -f qcow2 "$DISK" 20G
    fi
    QEMU_CMD+=(-drive "file=$DISK,format=qcow2,if=virtio")
fi

# Network
case $NETWORK in
    user) QEMU_CMD+=(-netdev user,id=net0 -device virtio-net-pci,netdev=net0) ;;
    bridge) QEMU_CMD+=(-netdev bridge,id=net0,br=virbr0 -device virtio-net-pci,netdev=net0) ;;
    none) ;;
    *) echo "Unknown network: $NETWORK"; exit 1 ;;
esac

# Serial console
if [[ "$SERIAL" == "true" ]]; then
    QEMU_CMD+=(-serial stdio)
fi

# Enable KVM if available
if [[ -r /dev/kvm ]]; then
    QEMU_CMD+=(-enable-kvm -cpu host)
else
    echo "KVM not available, using TCG (slower)"
fi

echo "Starting QEMU with:"
printf '  %s\n' "${QEMU_CMD[@]}"
echo ""

exec "${QEMU_CMD[@]}"