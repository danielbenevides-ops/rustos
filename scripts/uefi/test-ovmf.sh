#!/usr/bin/env bash
#
# Test UEFI boot with OVMF (QEMU -bios /usr/share/ovmf/OVMF.fd)
# Tests GRUB, Secure Boot, and boot entries
#

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$(dirname "$(dirname "$SCRIPT_DIR")")")"
DIST_DIR="${DIST_DIR:-${PROJECT_ROOT}/dist/boot/grub/uefi}"
ISO_DIR="${ISO_DIR:-${PROJECT_ROOT}/target/iso}"
WORK_DIR="${WORK_DIR:-${PROJECT_ROOT}/target/bootloader/test}"

# OVMF paths (common locations)
OVMF_CODE="/usr/share/ovmf/OVMF_CODE.fd"
OVMF_VARS="/usr/share/ovmf/OVMF_VARS.fd"
OVMF_CODE_SECURE="/usr/share/ovmf/OVMF_CODE.secboot.fd"
OVMF_VARS_SECURE="/usr/share/ovmf/OVMF_VARS.secboot.fd"

# Alternative paths
for path in \
    "/usr/share/OVMF/OVMF_CODE.fd" \
    "/usr/share/edk2/ovmf/OVMF_CODE.fd" \
    "/usr/local/share/ovmf/OVMF_CODE.fd" \
    "/opt/ovmf/OVMF_CODE.fd"; do
    [[ -f "${path}" ]] && OVMF_CODE="${path}" && break
done

for path in \
    "/usr/share/OVMF/OVMF_VARS.fd" \
    "/usr/share/edk2/ovmf/OVMF_VARS.fd" \
    "/usr/local/share/ovmf/OVMF_VARS.fd" \
    "/opt/ovmf/OVMF_VARS.fd"; do
    [[ -f "${path}" ]] && OVMF_VARS="${path}" && break
done

# Secure Boot OVMF
for path in \
    "/usr/share/ovmf/OVMF_CODE.secboot.fd" \
    "/usr/share/OVMF/OVMF_CODE.secboot.fd" \
    "/usr/share/edk2/ovmf/OVMF_CODE.secboot.fd"; do
    [[ -f "${path}" ]] && OVMF_CODE_SECURE="${path}" && break
done

for path in \
    "/usr/share/ovmf/OVMF_VARS.secboot.fd" \
    "/usr/share/OVMF/OVMF_VARS.secboot.fd" \
    "/usr/share/edk2/ovmf/OVMF_VARS.secboot.fd"; do
    [[ -f "${path}" ]] && OVMF_VARS_SECURE="${path}" && break
done

# QEMU settings
QEMU="${QEMU:-qemu-system-x86_64}"
QEMU_CORES="${QEMU_CORES:-2}"
QEMU_RAM="${QEMU_RAM:-2048}"
QEMU_DISPLAY="${QEMU_DISPLAY:-gtk}"
QEMU_SERIAL="${QEMU_SERIAL:-stdio}"

# Test image
TEST_IMG="${WORK_DIR}/test-disk.img"
TEST_IMG_SIZE="${TEST_IMG_SIZE:-4G}"
EFI_IMG="${WORK_DIR}/esp.img"
EFI_IMG_SIZE="${EFI_IMG_SIZE:-100M}"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
die() { log_error "$*"; exit 1; }

require_cmd() {
    command -v "$1" >/dev/null 2>&1 || die "Required command '$1' not found"
}

check_ovmf() {
    log_info "Checking OVMF firmware..."

    if [[ ! -f "${OVMF_CODE}" ]]; then
        log_warn "OVMF_CODE not found at ${OVMF_CODE}"
        log_info "Install OVMF: sudo apt install ovmf / sudo dnf install edk2-ovmf"
        return 1
    fi

    if [[ ! -f "${OVMF_VARS}" ]]; then
        log_warn "OVMF_VARS not found at ${OVMF_VARS}"
        return 1
    fi

    log_success "OVMF found:"
    log_info "  CODE: ${OVMF_CODE}"
    log_info "  VARS: ${OVMF_VARS}"

    if [[ -f "${OVMF_CODE_SECURE}" && -f "${OVMF_VARS_SECURE}" ]]; then
        log_success "Secure Boot OVMF found:"
        log_info "  CODE: ${OVMF_CODE_SECURE}"
        log_info "  VARS: ${OVMF_VARS_SECURE}"
    else
        log_warn "Secure Boot OVMF not found (Secure Boot tests will be skipped)"
    fi

    return 0
}

create_test_disk() {
    log_info "Creating test disk image..."

    mkdir -p "${WORK_DIR}"

    # Create main disk
    if [[ ! -f "${TEST_IMG}" ]]; then
        qemu-img create -f qcow2 "${TEST_IMG}" "${TEST_IMG_SIZE}" || \
            die "Failed to create test disk"
    fi

    # Create ESP image
    if [[ ! -f "${EFI_IMG}" ]]; then
        qemu-img create -f raw "${EFI_IMG}" "${EFI_IMG_SIZE}" || \
            die "Failed to create ESP image"

        # Format as FAT32
        mkfs.vfat -F 32 -n "ESP" "${EFI_IMG}" || \
            die "Failed to format ESP"

        # Mount and populate ESP
        local mount_point="${WORK_DIR}/esp-mount"
        mkdir -p "${mount_point}"

        # Use loop device
        local loop_dev=$(losetup --find --show "${EFI_IMG}" 2>/dev/null) || \
            die "Failed to setup loop device"

        mount "${loop_dev}" "${mount_point}" || \
            die "Failed to mount ESP"

        # Create EFI structure
        mkdir -p "${mount_point}/EFI/BOOT"
        mkdir -p "${mount_point}/EFI/RUSTOS"
        mkdir -p "${mount_point}/boot/grub"

        # Copy GRUB EFI binaries
        if [[ -f "${DIST_DIR}/grubx64.efi" ]]; then
            cp "${DIST_DIR}/grubx64.efi" "${mount_point}/EFI/BOOT/BOOTX64.EFI"
            cp "${DIST_DIR}/grubx64.efi" "${mount_point}/EFI/BOOT/grubx64.efi"
            cp "${DIST_DIR}/grubx64.efi" "${mount_point}/EFI/RUSTOS/grubx64.efi"
            log_success "Copied GRUB EFI"
        else
            log_warn "GRUB EFI not found at ${DIST_DIR}/grubx64.efi"
        fi

        # Copy shim if available
        if [[ -f "${DIST_DIR}/EFI/BOOT/shimx64.efi" ]]; then
            cp "${DIST_DIR}/EFI/BOOT/shimx64.efi" "${mount_point}/EFI/BOOT/"
            cp "${DIST_DIR}/EFI/BOOT/mmx64.efi" "${mount_point}/EFI/BOOT/" 2>/dev/null || true
            cp "${DIST_DIR}/EFI/BOOT/fbx64.efi" "${mount_point}/EFI/BOOT/" 2>/dev/null || true
            cp "${DIST_DIR}/EFI/BOOT/shim.cfg" "${mount_point}/EFI/BOOT/" 2>/dev/null || true
            cp "${DIST_DIR}/EFI/BOOT/MOK.der" "${mount_point}/EFI/BOOT/" 2>/dev/null || true
            log_success "Copied Secure Boot shim"
        fi

        # Copy systemd-boot if available
        if [[ -f "${DIST_DIR}/EFI/BOOT/BOOTX64.EFI.sd" ]]; then
            cp "${DIST_DIR}/EFI/BOOT/BOOTX64.EFI.sd" "${mount_point}/EFI/BOOT/"
            log_success "Copied systemd-boot"
        fi

        # Copy GRUB config and theme
        if [[ -f "${DIST_DIR}/modular/boot/grub/grub.cfg" ]]; then
            cp -r "${DIST_DIR}/modular/boot/grub/"* "${mount_point}/boot/grub/"
            log_success "Copied GRUB config and theme"
        fi

        # Create dummy kernel and initramfs for testing
        cat > "${mount_point}/boot/vmlinuz-rustos" << 'KERNELEOF'
#!/bin/sh
echo "RUSTOS Kernel (test stub)"
echo "This is a test kernel stub. Real kernel would be here."
echo "Boot successful!"
sleep 10
poweroff -f
KERNELEOF
        chmod +x "${mount_point}/boot/vmlinuz-rustos"

        cat > "${mount_point}/boot/initramfs-rustos.img" << 'INITRDEOF'
#!/bin/sh
echo "RUSTOS Initramfs (test stub)"
INITRDEOF
        chmod +x "${mount_point}/boot/initramfs-rustos.img"

        # Create startup.nsh for auto-boot
        cat > "${mount_point}/EFI/BOOT/startup.nsh" << 'NSEOF'
@echo off
echo RUSTOS Test Boot
echo ================
echo.
echo Booting GRUB...
fs0:
cd \EFI\BOOT
grubx64.efi
NSEOF

        # Unmount
        umount "${mount_point}" || log_warn "Failed to unmount ESP"
        losetup -d "${loop_dev}" || log_warn "Failed to detach loop device"

        log_success "ESP populated"
    fi
}

run_qemu_basic() {
    log_info "Running QEMU with basic UEFI (no Secure Boot)..."

    local ovmf_vars_copy="${WORK_DIR}/OVMF_VARS.fd"
    cp "${OVMF_VARS}" "${ovmf_vars_copy}"

    ${QEMU} \
        -machine q35,accel=kvm \
        -cpu host \
        -smp "${QEMU_CORES}" \
        -m "${QEMU_RAM}" \
        -display "${QEMU_DISPLAY}" \
        -serial "${QEMU_SERIAL}" \
        -drive if=pflash,format=raw,readonly=on,file="${OVMF_CODE}" \
        -drive if=pflash,format=raw,file="${ovmf_vars_copy}" \
        -drive if=virtio,format=qcow2,file="${TEST_IMG}" \
        -drive if=virtio,format=raw,file="${EFI_IMG}" \
        -netdev user,id=net0 -device virtio-net-pci,netdev=net0 \
        -name "RUSTOS UEFI Test" \
        "$@"
}

run_qemu_secure_boot() {
    log_info "Running QEMU with Secure Boot OVMF..."

    if [[ ! -f "${OVMF_CODE_SECURE}" || ! -f "${OVMF_VARS_SECURE}" ]]; then
        log_error "Secure Boot OVMF not available"
        return 1
    fi

    local ovmf_vars_copy="${WORK_DIR}/OVMF_VARS_SECURE.fd"
    cp "${OVMF_VARS_SECURE}" "${ovmf_vars_copy}"

    ${QEMU} \
        -machine q35,accel=kvm \
        -cpu host \
        -smp "${QEMU_CORES}" \
        -m "${QEMU_RAM}" \
        -display "${QEMU_DISPLAY}" \
        -serial "${QEMU_SERIAL}" \
        -drive if=pflash,format=raw,readonly=on,file="${OVMF_CODE_SECURE}" \
        -drive if=pflash,format=raw,file="${ovmf_vars_copy}" \
        -drive if=virtio,format=qcow2,file="${TEST_IMG}" \
        -drive if=virtio,format=raw,file="${EFI_IMG}" \
        -netdev user,id=net0 -device virtio-net-pci,netdev=net0 \
        -name "RUSTOS Secure Boot Test" \
        "$@"
}

run_qemu_headless() {
    log_info "Running QEMU headless (serial console only)..."

    local ovmf_vars_copy="${WORK_DIR}/OVMF_VARS.fd"
    cp "${OVMF_VARS}" "${ovmf_vars_copy}"

    ${QEMU} \
        -machine q35,accel=kvm \
        -cpu host \
        -smp "${QEMU_CORES}" \
        -m "${QEMU_RAM}" \
        -nographic \
        -serial mon:stdio \
        -drive if=pflash,format=raw,readonly=on,file="${OVMF_CODE}" \
        -drive if=pflash,format=raw,file="${ovmf_vars_copy}" \
        -drive if=virtio,format=qcow2,file="${TEST_IMG}" \
        -drive if=virtio,format=raw,file="${EFI_IMG}" \
        -netdev user,id=net0 -device virtio-net-pci,netdev=net0 \
        -name "RUSTOS UEFI Headless" \
        "$@"
}

test_grub_shell() {
    log_info "Testing GRUB shell commands..."

    # This would require expect or similar to automate
    log_warn "GRUB shell test requires manual interaction"
    log_info "In GRUB shell, try:"
    echo "  grub> ls"
    echo "  grub> ls (hd0,gpt1)/"
    echo "  grub> configfile (hd0,gpt1)/boot/grub/grub.cfg"
    echo "  grub> linux /boot/vmlinuz-rustos console=ttyS0,115200"
    echo "  grub> initrd /boot/initramfs-rustos.img"
    echo "  grub> boot"
}

verify_boot() {
    log_info "Verifying boot artifacts..."

    local errors=0

    [[ -f "${DIST_DIR}/grubx64.efi" ]] || { log_error "Missing grubx64.efi"; errors=$((errors+1)); }
    [[ -f "${DIST_DIR}/EFI/BOOT/BOOTX64.EFI" ]] || { log_error "Missing BOOTX64.EFI"; errors=$((errors+1)); }
    [[ -f "${DIST_DIR}/modular/boot/grub/grub.cfg" ]] || log_warn "Missing GRUB config"

    if [[ ${errors} -eq 0 ]]; then
        log_success "Boot artifacts verified"
        return 0
    else
        log_error "${errors} critical artifacts missing"
        return 1
    fi
}

cleanup() {
    log_info "Cleaning up test environment..."

    # Detach any loop devices
    for loop in $(losetup -l | grep "${WORK_DIR}" | awk '{print $1}'); do
        losetup -d "${loop}" 2>/dev/null || true
    done

    # Remove test images if requested
    if [[ "${CLEANUP:-false}" == "true" ]]; then
        rm -f "${TEST_IMG}" "${EFI_IMG}"
        rm -f "${WORK_DIR}/OVMF_VARS"*.fd
        log_success "Test images removed"
    fi
}

main() {
    local mode="${1:-basic}"

    require_cmd qemu-system-x86_64
    require_cmd qemu-img
    require_cmd mkfs.vfat
    require_cmd losetup

    case "${mode}" in
        --verify)
            verify_boot
            ;;
        --create-disk)
            check_ovmf
            create_test_disk
            ;;
        basic)
            check_ovmf
            verify_boot
            create_test_disk
            log_info "Starting QEMU (basic UEFI)..."
            log_info "Press Ctrl+A then X to exit QEMU monitor"
            run_qemu_basic
            ;;
        secure)
            check_ovmf
            verify_boot
            create_test_disk
            log_info "Starting QEMU (Secure Boot)..."
            run_qemu_secure_boot
            ;;
        headless)
            check_ovmf
            verify_boot
            create_test_disk
            log_info "Starting QEMU (headless, serial console)..."
            run_qemu_headless
            ;;
        grub-shell)
            check_ovmf
            verify_boot
            create_test_disk
            test_grub_shell
            run_qemu_basic -s -S  # Start with GDB server, paused
            ;;
        cleanup)
            cleanup
            ;;
        *)
            cat << EOF
Usage: $0 [MODE]

Test UEFI boot with OVMF/QEMU

MODES:
    basic          Basic UEFI boot test (default)
    secure         Secure Boot test (requires OVMF secboot)
    headless       Headless test (serial console only)
    grub-shell     Test GRUB shell (pauses at startup)
    --verify       Verify boot artifacts only
    --create-disk  Create test disk images only
    cleanup        Clean up test environment

ENVIRONMENT:
    DIST_DIR         GRUB distribution directory
    ISO_DIR          ISO output directory
    WORK_DIR         Work directory for test images
    OVMF_CODE        OVMF CODE.fd path
    OVMF_VARS        OVMF VARS.fd path
    OVMF_CODE_SECURE Secure Boot OVMF CODE.fd path
    OVMF_VARS_SECURE Secure Boot OVMF VARS.fd path
    QEMU             QEMU binary (default: qemu-system-x86_64)
    QEMU_CORES       CPU cores (default: 2)
    QEMU_RAM         RAM in MB (default: 2048)
    QEMU_DISPLAY     Display backend (default: gtk)
    QEMU_SERIAL      Serial backend (default: stdio)
    TEST_IMG_SIZE    Test disk size (default: 4G)
    EFI_IMG_SIZE     ESP size (default: 100M)
    CLEANUP          Clean up after test (default: false)

EXAMPLES:
    $0                                    # Basic UEFI test
    $0 secure                             # Secure Boot test
    $0 headless                           # Headless (CI-friendly)
    $0 --verify                           # Check artifacts only
    QEMU_DISPLAY=none QEMU_SERIAL=stdio $0 headless  # CI mode

OVMF INSTALLATION:
    Ubuntu/Debian: sudo apt install ovmf
    Fedora:        sudo dnf install edk2-ovmf
    Arch:          sudo pacman -S edk2-ovmf
    Manual:        Download from https://www.kraxel.org/repos/jenkins/edk2/
EOF
            exit 1
            ;;
    esac

    cleanup
}

main "$@"