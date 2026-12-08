#!/bin/bash
# QEMU + GDB Debugging Script for Rust Kernel Modules
# Starts QEMU with GDB stub and provides debugging helpers

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
KERNEL_SRC="${KERNEL_SRC:-/lib/modules/$(uname -r)/build}"
ARCH="${ARCH:-$(uname -m | sed 's/x86_64/x86_64/; s/aarch64/arm64/; s/riscv64/riscv/')}"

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

Start QEMU with GDB stub for kernel module debugging.

Options:
    -k, --kernel-src DIR    Kernel source directory (default: $KERNEL_SRC)
    -a, --arch ARCH         Architecture: x86_64, arm64, riscv64 (default: $ARCH)
    -m, --memory SIZE       Memory size (default: 2G)
    -c, --cpus N            Number of CPUs (default: 2)
    -g, --gdb-port PORT     GDB port (default: 1234)
    --kernel IMAGE          Kernel image path
    --initrd FILE           Initrd path
    --cmdline ARGS          Kernel command line
    --no-graphics           Run without graphics (nographic)
    --snapshot              Use snapshot mode (disk changes not saved)
    --shared-dir DIR        Share host directory with guest
    -h, --help              Show this help

Examples:
    $0                                      # Default x86_64
    $0 --arch arm64                         # ARM64
    $0 --arch riscv64                       # RISC-V
    $0 --kernel /path/to/bzImage --initrd /path/to/initrd
    $0 --shared-dir /path/to/modules        # Share modules directory

GDB Connection:
    In another terminal:
    gdb vmlinux
    (gdb) target remote :1234
    (gdb) continue
EOF
}

MEMORY="2G"
CPUS=2
GDB_PORT=1234
KERNEL_IMAGE=""
INITRD=""
CMDLINE=""
NO_GRAPHICS=true
SNAPSHOT=false
SHARED_DIR=""

while [[ $# -gt 0 ]]; do
    case $1 in
        -k|--kernel-src)
            KERNEL_SRC="$2"
            shift 2
            ;;
        -a|--arch)
            ARCH="$2"
            shift 2
            ;;
        -m|--memory)
            MEMORY="$2"
            shift 2
            ;;
        -c|--cpus)
            CPUS="$2"
            shift 2
            ;;
        -g|--gdb-port)
            GDB_PORT="$2"
            shift 2
            ;;
        --kernel)
            KERNEL_IMAGE="$2"
            shift 2
            ;;
        --initrd)
            INITRD="$2"
            shift 2
            ;;
        --cmdline)
            CMDLINE="$2"
            shift 2
            ;;
        --no-graphics)
            NO_GRAPHICS=true
            shift
            ;;
        --snapshot)
            SNAPSHOT=true
            shift
            ;;
        --shared-dir)
            SHARED_DIR="$2"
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

# Architecture-specific settings
KERNEL_ARCH=""
QEMU_SYSTEM=""
QEMU_CPU=""
QEMU_MACHINE=""
KERNEL_IMAGE_DEFAULT=""
SERIAL_DEVICE=""
CONSOLE_DEVICE=""

case "$ARCH" in
    x86_64)
        KERNEL_ARCH="x86"
        QEMU_SYSTEM="qemu-system-x86_64"
        QEMU_CPU="host"
        QEMU_MACHINE="pc,q35,accel=kvm:tcg"
        KERNEL_IMAGE_DEFAULT="$KERNEL_SRC/arch/x86/boot/bzImage"
        SERIAL_DEVICE="ttyS0"
        CONSOLE_DEVICE="ttyS0"
        ;;
    arm64|aarch64)
        KERNEL_ARCH="arm64"
        QEMU_SYSTEM="qemu-system-aarch64"
        QEMU_CPU="cortex-a57"
        QEMU_MACHINE="virt,gic-version=3"
        KERNEL_IMAGE_DEFAULT="$KERNEL_SRC/arch/arm64/boot/Image"
        SERIAL_DEVICE="ttyAMA0"
        CONSOLE_DEVICE="ttyAMA0"
        ;;
    riscv64|riscv)
        KERNEL_ARCH="riscv"
        QEMU_SYSTEM="qemu-system-riscv64"
        QEMU_CPU="rv64gcb"
        QEMU_MACHINE="virt"
        KERNEL_IMAGE_DEFAULT="$KERNEL_SRC/arch/riscv/boot/Image"
        SERIAL_DEVICE="ttyS0"
        CONSOLE_DEVICE="ttyS0"
        ;;
    *)
        log_error "Unsupported architecture: $ARCH"
        exit 1
        ;;
esac

# Use default kernel image if not specified
KERNEL_IMAGE="${KERNEL_IMAGE:-$KERNEL_IMAGE_DEFAULT}"
INITRD="${INITRD:-/boot/initrd.img-$(uname -r)}"

# Check kernel image
if [[ ! -f "$KERNEL_IMAGE" ]]; then
    log_error "Kernel image not found: $KERNEL_IMAGE"
    log_info "Build kernel or specify --kernel"
    exit 1
fi

# Check QEMU
if ! command -v "$QEMU_SYSTEM" &> /dev/null; then
    log_error "QEMU not found: $QEMU_SYSTEM"
    log_info "Install: apt install qemu-system-${KERNEL_ARCH}"
    exit 1
fi

# Build QEMU command
QEMU_CMD=("$QEMU_SYSTEM")
QEMU_CMD+=("-kernel" "$KERNEL_IMAGE")
QEMU_CMD+=("-m" "$MEMORY")
QEMU_CMD+=("-smp" "$CPUS")
QEMU_CMD+=("-cpu" "$QEMU_CPU")
QEMU_CMD+=("-machine" "$QEMU_MACHINE")

# Initrd
if [[ -f "$INITRD" ]]; then
    QEMU_CMD+=("-initrd" "$INITRD")
fi

# Kernel command line
DEFAULT_CMDLINE="console=$CONSOLE_DEVICE earlyprintk=$SERIAL_DEVICE kgdboc=$SERIAL_DEVICE,115200 kgdbwait"
CMDLINE="${CMDLINE:-$DEFAULT_CMDLINE}"
QEMU_CMD+=("-append" "$CMDLINE")

# Serial/GDB
if [[ "$NO_GRAPHICS" == true ]]; then
    QEMU_CMD+=("-nographic")
    QEMU_CMD+=("-serial" "stdio")
else
    QEMU_CMD+=("-serial" "stdio")
fi

# GDB stub
QEMU_CMD+=("-s" "-S")
QEMU_CMD+=("-gdb" "tcp::$GDB_PORT")

# Snapshot mode
if [[ "$SNAPSHOT" == true ]]; then
    QEMU_CMD+=("-snapshot")
fi

# Shared directory (virtio-9p)
if [[ -n "$SHARED_DIR" ]]; then
    QEMU_CMD+=("-virtfs" "local,path=$SHARED_DIR,mount_tag=hostshare,security_model=mapped-xattr,id=hostshare")
    # Add 9p kernel command line
    CMDLINE="$CMDLINE rootflags=trans=virtio,version=9p2000.L,cache=mmap"
    QEMU_CMD+=("-append" "$CMDLINE")
fi

# Network (user mode)
QEMU_CMD+=("-netdev" "user,id=net0,hostfwd=tcp::2222-:22")
QEMU_CMD+=("-device" "virtio-net-pci,netdev=net0")

# RNG
QEMU_CMD+=("-device" "virtio-rng-pci")

# Display
if [[ "$NO_GRAPHICS" != true ]]; then
    QEMU_CMD+=("-display" "gtk,gl=on")
fi

# Log
log_info "Starting QEMU for $ARCH debugging..."
log_info "Kernel: $KERNEL_IMAGE"
log_info "Initrd: $INITRD"
log_info "Memory: $MEMORY"
log_info "CPUs: $CPUS"
log_info "GDB Port: $GDB_PORT"
log_info "Serial: $SERIAL_DEVICE"
log_info "Command: ${QEMU_CMD[*]}"

echo
log_info "=========================================="
log_info "GDB Connection Instructions:"
log_info "=========================================="
echo "In another terminal, run:"
echo "  gdb $KERNEL_SRC/vmlinux"
echo "  (gdb) target remote :$GDB_PORT"
echo "  (gdb) continue"
echo
echo "To load module symbols after module loads:"
echo "  (gdb) add-symbol-file /path/to/module.ko <load_address>"
echo
echo "Find load address with:"
echo "  (gdb) p modules.next"
echo "  (gdb) lsmod  # if using kgdb script"
echo
log_info "=========================================="

# Run QEMU
exec "${QEMU_CMD[@]}"