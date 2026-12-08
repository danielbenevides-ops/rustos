#!/bin/bash
# QEMU + GDB Debugging Script for Rust Kernel Modules
# This script sets up QEMU with kernel debugging and connects GDB

set -e

# Configuration
KERNEL_DIR="${KDIR:-/lib/modules/$(uname -r)/build}"
QEMU_BIN="${QEMU:-qemu-system-x86_64}"
GDB_BIN="${GDB:-gdb}"
ARCH="${ARCH:-x86_64}"

# Default QEMU options
QEMU_OPTS=(
    -cpu host
    -smp 4
    -m 4G
    -kernel "${KERNEL_DIR}/arch/x86/boot/bzImage"
    -initrd "/boot/initrd.img-$(uname -r)"
    -append "console=ttyS0 root=/dev/sda1 rw kgdboc=ttyS0,115200 kgdbwait"
    -nographic
    -serial mon:stdio
    -gdb tcp::1234
    -S
)

# KVM acceleration if available
if [ -e /dev/kvm ]; then
    QEMU_OPTS+=(-enable-kvm)
fi

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

usage() {
    cat << EOF
Usage: $0 [OPTIONS]

QEMU + GDB Kernel Debugging Script

Options:
    -k, --kernel-dir DIR    Kernel build directory (default: $KERNEL_DIR)
    -q, --qemu BIN          QEMU binary (default: $QEMU_BIN)
    -g, --gdb BIN           GDB binary (default: $GDB_BIN)
    -a, --arch ARCH         Architecture (default: $ARCH)
    -p, --port PORT         GDB port (default: 1234)
    --no-kvm                Disable KVM acceleration
    --no-kgdbwait           Don't wait for GDB connection at boot
    --help                  Show this help

Environment Variables:
    KDIR        Kernel build directory
    QEMU        QEMU binary
    GDB         GDB binary
    ARCH        Target architecture

Examples:
    $0                      # Start QEMU with GDB on port 1234
    $0 --no-kgdbwait        # Start QEMU without waiting for GDB
    $0 -p 2345              # Use GDB port 2345
EOF
}

# Parse arguments
GDB_PORT=1234
NO_KGDBWAIT=false
NO_KVM=false

while [[ $# -gt 0 ]]; do
    case $1 in
        -k|--kernel-dir)
            KERNEL_DIR="$2"
            shift 2
            ;;
        -q|--qemu)
            QEMU_BIN="$2"
            shift 2
            ;;
        -g|--gdb)
            GDB_BIN="$2"
            shift 2
            ;;
        -a|--arch)
            ARCH="$2"
            shift 2
            ;;
        -p|--port)
            GDB_PORT="$2"
            shift 2
            ;;
        --no-kvm)
            NO_KVM=true
            shift
            ;;
        --no-kgdbwait)
            NO_KGDBWAIT=true
            shift
            ;;
        --help)
            usage
            exit 0
            ;;
        *)
            echo "Unknown option: $1"
            usage
            exit 1
            ;;
    esac
done

# Update QEMU options based on arguments
if [ "$NO_KVM" = true ]; then
    # Remove KVM option
    QEMU_OPTS=("${QEMU_OPTS[@]/-enable-kvm/}")
fi

if [ "$NO_KGDBWAIT" = true ]; then
    # Remove kgdbwait from kernel command line
    QEMU_OPTS=("${QEMU_OPTS[@]/kgdbwait/}")
fi

# Update GDB port
QEMU_OPTS=("${QEMU_OPTS[@]/tcp::1234/tcp::$GDB_PORT}")

echo -e "${GREEN}Starting QEMU for kernel debugging...${NC}"
echo "Kernel: ${KERNEL_DIR}/arch/x86/boot/bzImage"
echo "GDB Port: $GDB_PORT"
echo "Architecture: $ARCH"

# Check kernel exists
if [ ! -f "${KERNEL_DIR}/arch/x86/boot/bzImage" ]; then
    echo -e "${RED}Error: Kernel not found at ${KERNEL_DIR}/arch/x86/boot/bzImage${NC}"
    echo "Build the kernel first or set KDIR correctly."
    exit 1
fi

# Start QEMU in background
echo -e "${YELLOW}Launching QEMU...${NC}"
"$QEMU_BIN" "${QEMU_OPTS[@]}" &
QEMU_PID=$!

# Wait for QEMU to start
sleep 2

# Check if QEMU is still running
if ! kill -0 $QEMU_PID 2>/dev/null; then
    echo -e "${RED}Error: QEMU failed to start${NC}"
    exit 1
fi

echo -e "${GREEN}QEMU started (PID: $QEMU_PID)${NC}"
echo -e "${YELLOW}Starting GDB...${NC}"

# GDB commands
GDB_CMDS=(
    "set architecture i386:x86-64:intel"
    "target remote localhost:$GDB_PORT"
    "add-auto-load-safe-path $KERNEL_DIR"
    "source $KERNEL_DIR/scripts/gdb/vmlinux-gdb.py"
    "file $KERNEL_DIR/vmlinux"
)

# Create GDB script
GDB_SCRIPT=$(mktemp)
cat > "$GDB_SCRIPT" << EOF
set architecture i386:x86-64:intel
target remote localhost:$GDB_PORT
add-auto-load-safe-path $KERNEL_DIR
source $KERNEL_DIR/scripts/gdb/vmlinux-gdb.py
file $KERNEL_DIR/vmlinux
define hook-stop
    echo "\n=== Stopped ===\n"
    info registers
    bt
end
document hook-stop
    Print register state and backtrace on stop
end
EOF

# Run GDB
"$GDB_BIN" -x "$GDB_SCRIPT"

# Cleanup
rm -f "$GDB_SCRIPT"
kill $QEMU_PID 2>/dev/null || true
wait $QEMU_PID 2>/dev/null || true

echo -e "${GREEN}Debug session ended${NC}"