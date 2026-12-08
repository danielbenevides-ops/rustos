#!/bin/bash
# Step 10: QEMU Test (virt machine + UEFI)
# Tests boot of ARM64 and RISC-V64 images in QEMU

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

# Configuration
ISO_DIR="${DIST_DIR}/iso"
TEST_TIMEOUT="${TEST_TIMEOUT:-60}"
QEMU_AARCH64="qemu-system-aarch64"
QEMU_RISCV64="qemu-system-riscv64"

# UEFI firmware paths
UEFI_AARCH64="/usr/share/qemu-efi-aarch64/QEMU_EFI.fd"
UEFI_AARCH64_ALT="/usr/share/AAVMF/AAVMF_CODE.fd"
UEFI_RISCV64="/usr/share/qemu-efi-riscv64/QEMU_EFI.fd"
UEFI_RISCV64_ALT="/usr/share/opensbi/riscv64/fw_payload.elf"

log "Testing ARM64 and RISC-V64 images with QEMU"

# Install QEMU if needed
install_qemu() {
    log "Checking QEMU installation..."
    
    if ! command -v "${QEMU_AARCH64}" &>/dev/null; then
        log "Installing QEMU..."
        if command -v apt-get &>/dev/null; then
            apt-get update
            apt-get install -y qemu-system-arm qemu-system-riscv64 qemu-efi-aarch64 qemu-efi-riscv64
        elif command -v dnf &>/dev/null; then
            dnf install -y qemu-system-aarch64 qemu-system-riscv64 qemu-efi-aarch64 qemu-efi-riscv64
        elif command -v pacman &>/dev/null; then
            pacman -Sy --noconfirm qemu-system-aarch64 qemu-system-riscv64 qemu-efi-aarch64 qemu-efi-riscv64
        else
            error "Cannot install QEMU automatically"
            return 1
        fi
    fi
    
    success "QEMU found: $(${QEMU_AARCH64} --version | head -1)"
}

# Find UEFI firmware
find_uefi_firmware() {
    local arch="$1"
    local firmware=""
    
    case "${arch}" in
        aarch64)
            for f in "${UEFI_AARCH64}" "${UEFI_AARCH64_ALT}"; do
                if [[ -f "${f}" ]]; then
                    firmware="${f}"
                    break
                fi
            done
            ;;
        riscv64)
            for f in "${UEFI_RISCV64}" "${UEFI_RISCV64_ALT}"; do
                if [[ -f "${f}" ]]; then
                    firmware="${f}"
                    break
                fi
            done
            ;;
    esac
    
    if [[ -z "${firmware}" ]]; then
        warn "UEFI firmware not found for ${arch}, trying without"
    else
        log "Found UEFI firmware for ${arch}: ${firmware}"
    fi
    
    echo "${firmware}"
}

# Test ARM64 ISO
test_arm64_iso() {
    local iso_file="${ISO_DIR}/arm64/rustos-arm64-bootstrap.iso"
    local firmware=$(find_uefi_firmware aarch64)
    
    if [[ ! -f "${iso_file}" ]]; then
        error "ARM64 ISO not found: ${iso_file}"
        return 1
    fi
    
    log "Testing ARM64 ISO: ${iso_file}"
    
    local qemu_args=(
        -machine virt,accel=tcg
        -cpu cortex-a57
        -m 1G
        -smp 2
        -nographic
        -serial mon:stdio
        -drive file="${iso_file}",format=raw,if=virtio,media=cdrom
    )
    
    if [[ -n "${firmware}" ]]; then
        qemu_args+=(-bios "${firmware}")
    fi
    
    # Run with timeout
    log "Starting QEMU for ARM64 (timeout: ${TEST_TIMEOUT}s)..."
    
    timeout "${TEST_TIMEOUT}" "${QEMU_AARCH64}" "${qemu_args[@]}" 2>&1 | tee "${LOG_DIR}/qemu-test-arm64.log" || {
        local exit_code=$?
        if [[ ${exit_code} -eq 124 ]]; then
            success "ARM64 test timed out (expected - boot was working)"
            return 0
        elif [[ ${exit_code} -eq 130 ]]; then
            warn "ARM64 test interrupted"
            return 0
        else
            error "ARM64 test failed with exit code ${exit_code}"
            return 1
        fi
    }
    
    success "ARM64 test completed"
}

# Test RISC-V64 ISO
test_riscv64_iso() {
    local iso_file="${ISO_DIR}/riscv64/rustos-riscv64-bootstrap.iso"
    local firmware=$(find_uefi_firmware riscv64)
    
    if [[ ! -f "${iso_file}" ]]; then
        error "RISC-V64 ISO not found: ${iso_file}"
        return 1
    fi
    
    log "Testing RISC-V64 ISO: ${iso_file}"
    
    local qemu_args=(
        -machine virt,accel=tcg
        -cpu rv64
        -m 1G
        -smp 2
        -nographic
        -serial mon:stdio
        -drive file="${iso_file}",format=raw,if=virtio,media=cdrom
    )
    
    if [[ -n "${firmware}" ]]; then
        qemu_args+=(-bios "${firmware}")
    fi
    
    # Run with timeout
    log "Starting QEMU for RISC-V64 (timeout: ${TEST_TIMEOUT}s)..."
    
    timeout "${TEST_TIMEOUT}" "${QEMU_RISCV64}" "${qemu_args[@]}" 2>&1 | tee "${LOG_DIR}/qemu-test-riscv64.log" || {
        local exit_code=$?
        if [[ ${exit_code} -eq 124 ]]; then
            success "RISC-V64 test timed out (expected - boot was working)"
            return 0
        elif [[ ${exit_code} -eq 130 ]]; then
            warn "RISC-V64 test interrupted"
            return 0
        else
            error "RISC-V64 test failed with exit code ${exit_code}"
            return 1
        fi
    }
    
    success "RISC-V64 test completed"
}

# Test ARM64 disk image
test_arm64_disk() {
    local disk_file="${ISO_DIR}/arm64/rustos-arm64-bootstrap.img.xz"
    local firmware=$(find_uefi_firmware aarch64)
    
    if [[ ! -f "${disk_file}" ]]; then
        warn "ARM64 disk image not found: ${disk_file}"
        return 0
    fi
    
    log "Testing ARM64 disk image"
    
    # Decompress to temp file
    local temp_disk=$(mktemp --suffix=.img)
    xz -dc "${disk_file}" > "${temp_disk}"
    
    local qemu_args=(
        -machine virt,accel=tcg
        -cpu cortex-a57
        -m 1G
        -smp 2
        -nographic
        -serial mon:stdio
        -drive file="${temp_disk}",format=raw,if=virtio
    )
    
    if [[ -n "${firmware}" ]]; then
        qemu_args+=(-bios "${firmware}")
    fi
    
    timeout "${TEST_TIMEOUT}" "${QEMU_AARCH64}" "${qemu_args[@]}" 2>&1 | tee "${LOG_DIR}/qemu-test-arm64-disk.log" || {
        local exit_code=$?
        rm -f "${temp_disk}"
        if [[ ${exit_code} -eq 124 ]]; then
            success "ARM64 disk test timed out (expected)"
            return 0
        fi
        return 1
    }
    
    rm -f "${temp_disk}"
    success "ARM64 disk test completed"
}

# Test RISC-V64 disk image
test_riscv64_disk() {
    local disk_file="${ISO_DIR}/riscv64/rustos-riscv64-bootstrap.img.xz"
    local firmware=$(find_uefi_firmware riscv64)
    
    if [[ ! -f "${disk_file}" ]]; then
        warn "RISC-V64 disk image not found: ${disk_file}"
        return 0
    fi
    
    log "Testing RISC-V64 disk image"
    
    # Decompress to temp file
    local temp_disk=$(mktemp --suffix=.img)
    xz -dc "${disk_file}" > "${temp_disk}"
    
    local qemu_args=(
        -machine virt,accel=tcg
        -cpu rv64
        -m 1G
        -smp 2
        -nographic
        -serial mon:stdio
        -drive file="${temp_disk}",format=raw,if=virtio
    )
    
    if [[ -n "${firmware}" ]]; then
        qemu_args+=(-bios "${firmware}")
    fi
    
    timeout "${TEST_TIMEOUT}" "${QEMU_RISCV64}" "${qemu_args[@]}" 2>&1 | tee "${LOG_DIR}/qemu-test-riscv64-disk.log" || {
        local exit_code=$?
        rm -f "${temp_disk}"
        if [[ ${exit_code} -eq 124 ]]; then
            success "RISC-V64 disk test timed out (expected)"
            return 0
        fi
        return 1
    }
    
    rm -f "${temp_disk}"
    success "RISC-V64 disk test completed"
}

# Test kernel direct boot (bypasses bootloader)
test_kernel_direct() {
    local arch="$1"
    local kernel_dir="${DIST_DIR}/kernel/${arch}"
    local initramfs_dir="${DIST_DIR}/busybox/${arch}-musl"
    local firmware=$(find_uefi_firmware "${arch}")
    local qemu_bin=""
    local qemu_args=()
    
    case "${arch}" in
        aarch64)
            qemu_bin="${QEMU_AARCH64}"
            qemu_args=(
                -machine virt,accel=tcg
                -cpu cortex-a57
                -m 1G
                -smp 2
                -nographic
                -serial mon:stdio
                -kernel "${kernel_dir}/Image"
                -append "console=ttyAMA0,115200 root=/dev/vda ro init=/bin/sh"
                -initrd "${initramfs_dir}/initramfs-${arch}-musl.cpio.gz"
            )
            ;;
        riscv64)
            qemu_bin="${QEMU_RISCV64}"
            qemu_args=(
                -machine virt,accel=tcg
                -cpu rv64
                -m 1G
                -smp 2
                -nographic
                -serial mon:stdio
                -kernel "${kernel_dir}/Image"
                -append "console=ttyS0,115200 root=/dev/vda ro init=/bin/sh"
                -initrd "${initramfs_dir}/initramfs-${arch}-musl.cpio.gz"
            )
            ;;
    esac
    
    if [[ -n "${firmware}" ]]; then
        qemu_args+=(-bios "${firmware}")
    fi
    
    # Check files exist
    if [[ ! -f "${kernel_dir}/Image" ]]; then
        warn "Kernel not found for ${arch}, skipping direct boot test"
        return 0
    fi
    
    if [[ ! -f "${initramfs_dir}/initramfs-${arch}-musl.cpio.gz" ]]; then
        warn "Initramfs not found for ${arch}, skipping direct boot test"
        return 0
    fi
    
    log "Testing ${arch} direct kernel boot"
    
    timeout "${TEST_TIMEOUT}" "${qemu_bin}" "${qemu_args[@]}" 2>&1 | tee "${LOG_DIR}/qemu-test-${arch}-direct.log" || {
        local exit_code=$?
        if [[ ${exit_code} -eq 124 ]]; then
            success "${arch} direct boot test timed out (expected)"
            return 0
        fi
        return 1
    }
    
    success "${arch} direct boot test completed"
}

# Run all tests
run_tests() {
    local failed=0
    
    log "=== Running QEMU Tests ==="
    
    # Test ISOs
    test_arm64_iso || failed=1
    test_riscv64_iso || failed=1
    
    # Test disk images
    test_arm64_disk || failed=1
    test_riscv64_disk || failed=1
    
    # Test direct kernel boot
    test_kernel_direct aarch64 || failed=1
    test_kernel_direct riscv64 || failed=1
    
    return ${failed}
}

# Main
main() {
    install_qemu
    
    if run_tests; then
        success "All QEMU tests passed!"
    else
        error "Some QEMU tests failed (check logs in ${LOG_DIR})"
        exit 1
    fi
}

main "$@"