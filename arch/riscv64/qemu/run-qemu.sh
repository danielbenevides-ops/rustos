#!/bin/bash
# RUSTOS riscv64 QEMU Test Script
# Runs QEMU with various machine types for testing

set -euo pipefail

# Default values
MACHINE="virt"
CPU="rv64"
MEMORY="4G"
SMP="4"
KERNEL=""
INITRD=""
DTB=""
DRIVE=""
BIOS=""
NETWORK="user"
DISPLAY="none"
SERIAL="stdio"
EXTRA_ARGS=""

# Parse arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --machine)
            MACHINE="$2"
            shift 2
            ;;
        --cpu)
            CPU="$2"
            shift 2
            ;;
        --memory)
            MEMORY="$2"
            shift 2
            ;;
        --smp)
            SMP="$2"
            shift 2
            ;;
        --kernel)
            KERNEL="$2"
            shift 2
            ;;
        --initrd)
            INITRD="$2"
            shift 2
            ;;
        --dtb)
            DTB="$2"
            shift 2
            ;;
        --drive)
            DRIVE="$2"
            shift 2
            ;;
        --bios)
            BIOS="$2"
            shift 2
            ;;
        --network)
            NETWORK="$2"
            shift 2
            ;;
        --display)
            DISPLAY="$2"
            shift 2
            ;;
        --serial)
            SERIAL="$2"
            shift 2
            ;;
        --extra)
            EXTRA_ARGS="$2"
            shift 2
            ;;
        --help)
            echo "Usage: $0 [options]"
            echo "Options:"
            echo "  --machine MACHINE    QEMU machine type (virt, sifive-hifive-unmatched, starfive-jh7100)"
            echo "  --cpu CPU            CPU type (rv64, sifive-u74, sifive-u74-mc)"
            echo "  --memory MEMORY      Memory size (4G, 8G, etc.)"
            echo "  --smp SMP            Number of CPUs"
            echo "  --kernel KERNEL      Kernel image path"
            echo "  --initrd INITRD      Initramfs image path"
            echo "  --dtb DTB            Device tree blob path"
            echo "  --drive DRIVE        Disk image path"
            echo "  --bios BIOS          BIOS/firmware path"
            echo "  --network NETWORK    Network type (user, bridge, tap)"
            echo "  --display DISPLAY    Display type (none, gtk, sdl, vnc)"
            echo "  --serial SERIAL      Serial output (stdio, file, tcp)"
            echo "  --extra EXTRA        Extra QEMU arguments"
            exit 0
            ;;
        *)
            echo "Unknown option: $1"
            exit 1
            ;;
    esac
done

# Machine-specific configuration
case $MACHINE in
    virt)
        MACHINE_ARGS="-machine virt"
        CPU_ARGS="-cpu $CPU"
        BIOS_DEFAULT="/usr/share/qemu/opensbi-riscv64-generic-fw_jump.bin"
        DTB_DEFAULT="/usr/share/qemu/dtb/qemu-virt.dtb"
        SERIAL_DEVICE="ttyS0"
        ;;
    sifive-hifive-unmatched)
        MACHINE_ARGS="-machine sifive-hifive-unmatched"
        CPU_ARGS="-cpu sifive-u74-mc"
        BIOS_DEFAULT="/usr/share/qemu/opensbi-riscv64-sifive-hifive-unmatched-fw_jump.bin"
        DTB_DEFAULT="/usr/share/qemu/dtb/sifive-hifive-unmatched.dtb"
        SERIAL_DEVICE="ttyS0"
        ;;
    starfive-jh7100)
        MACHINE_ARGS="-machine starfive-jh7100"
        CPU_ARGS="-cpu sifive-u74-mc"
        BIOS_DEFAULT="/usr/share/qemu/opensbi-riscv64-starfive-jh7100-fw_jump.bin"
        DTB_DEFAULT="/usr/share/qemu/dtb/starfive-jh7100.dtb"
        SERIAL_DEVICE="ttyS0"
        ;;
    *)
        echo "Unknown machine type: $MACHINE"
        exit 1
        ;;
esac

# Use provided BIOS or default
if [[ -z "$BIOS" && -n "$BIOS_DEFAULT" ]]; then
    BIOS="$BIOS_DEFAULT"
fi

# Use provided DTB or default
if [[ -z "$DTB" && -n "$DTB_DEFAULT" ]]; then
    DTB="$DTB_DEFAULT"
fi

# Build QEMU command
QEMU_CMD=(
    qemu-system-riscv64
    $MACHINE_ARGS
    $CPU_ARGS
    -smp "$SMP"
    -m "$MEMORY"
)

# Add BIOS if available
if [[ -n "$BIOS" && -f "$BIOS" ]]; then
    QEMU_CMD+=(-bios "$BIOS")
fi

# Add kernel
if [[ -n "$KERNEL" && -f "$KERNEL" ]]; then
    QEMU_CMD+=(-kernel "$KERNEL")
fi

# Add initrd
if [[ -n "$INITRD" && -f "$INITRD" ]]; then
    QEMU_CMD+=(-initrd "$INITRD")
fi

# Add DTB
if [[ -n "$DTB" && -f "$DTB" ]]; then
    QEMU_CMD+=(-dtb "$DTB")
fi

# Add drive
if [[ -n "$DRIVE" && -f "$DRIVE" ]]; then
    QEMU_CMD+=(-drive "if=none,file=$DRIVE,id=hd0,format=raw")
    QEMU_CMD+=(-device "virtio-blk-pci,drive=hd0")
fi

# Add network
case $NETWORK in
    user)
        QEMU_CMD+=(-netdev "user,id=net0")
        QEMU_CMD+=(-device "virtio-net-pci,netdev=net0")
        ;;
    bridge)
        QEMU_CMD+=(-netdev "bridge,id=net0,br=virbr0")
        QEMU_CMD+=(-device "virtio-net-pci,netdev=net0")
        ;;
    tap)
        QEMU_CMD+=(-netdev "tap,id=net0,ifname=tap0,script=no,downscript=no")
        QEMU_CMD+=(-device "virtio-net-pci,netdev=net0")
        ;;
esac

# Add display
case $DISPLAY in
    none)
        QEMU_CMD+=(-display none)
        ;;
    gtk)
        QEMU_CMD+=(-display gtk)
        ;;
    sdl)
        QEMU_CMD+=(-display sdl)
        ;;
    vnc)
        QEMU_CMD+=(-vnc :0)
        ;;
esac

# Add serial
case $SERIAL in
    stdio)
        QEMU_CMD+=(-serial stdio)
        ;;
    file)
        QEMU_CMD+=(-serial "file:serial.log")
        ;;
    tcp)
        QEMU_CMD+=(-serial "tcp::4444,server,nowait")
        ;;
esac

# Add kernel command line
KERNEL_CMDLINE="console=$SERIAL_DEVICE,115200 earlycon=sbi root=/dev/vda rw"
if [[ -n "$KERNEL" ]]; then
    QEMU_CMD+=(-append "$KERNEL_CMDLINE")
fi

# Add extra arguments
if [[ -n "$EXTRA_ARGS" ]]; then
    QEMU_CMD+=($EXTRA_ARGS)
fi

# Run QEMU
echo "Running QEMU with command:"
printf '%s ' "${QEMU_CMD[@]}"
echo

exec "${QEMU_CMD[@]}"