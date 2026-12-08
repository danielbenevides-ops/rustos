#!/bin/bash
# Step 3: Linux Kernel Cross-Compile
# Builds Linux kernel for aarch64 and riscv64 with custom config

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

# Configuration
KERNEL_VERSION="6.6"
KERNEL_MAJOR="6.x"
KERNEL_URL="https://cdn.kernel.org/pub/linux/kernel/v${KERNEL_MAJOR}/linux-${KERNEL_VERSION}.tar.xz"

# Target configurations
declare -A KERNEL_ARCH=(
    ["aarch64"]="arm64"
    ["riscv64"]="riscv"
)

declare -A KERNEL_DEFCONFIG=(
    ["aarch64"]="defconfig"
    ["riscv64"]="defconfig"
)

# Custom config fragments
CUSTOM_CONFIG="${SCRIPT_DIR}/../kernel-configs"
DIST_DIR="${DIST_DIR}/kernel"
MAKE_JOBS="${MAKE_JOBS:-$(nproc)}"

log "Building Linux kernel ${KERNEL_VERSION} for architectures: ${!KERNEL_ARCH[*]}"

# Install dependencies
install_deps() {
    log "Installing kernel build dependencies..."
    if command -v apt-get &>/dev/null; then
        apt-get update
        apt-get install -y \
            build-essential git wget curl \
            bc flex bison libssl-dev libelf-dev \
            dwarves pahole
    elif command -v dnf &>/dev/null; then
        dnf install -y \
            gcc make git wget curl \
            bc flex bison openssl-devel elfutils-libelf-devel \
            dwarves pahole
    elif command -v pacman &>/dev/null; then
        pacman -Sy --noconfirm \
            base-devel git wget curl \
            bc flex bison openssl libelf \
            dwarves pahole
    else
        warn "Unknown package manager, assuming dependencies are installed"
    fi
}

# Download kernel source
download_kernel() {
    local src_dir="${BUILD_DIR}/src"
    mkdir -p "${src_dir}"
    cd "${src_dir}"
    
    local kernel_tar="linux-${KERNEL_VERSION}.tar.xz"
    if [[ ! -f "${kernel_tar}" ]]; then
        log "Downloading Linux kernel ${KERNEL_VERSION}..."
        download "${KERNEL_URL}" "${kernel_tar}"
    fi
}

# Extract kernel
extract_kernel() {
    local src_dir="${BUILD_DIR}/src"
    local work_dir="${BUILD_DIR}/work"
    mkdir -p "${work_dir}"
    
    if [[ ! -d "${work_dir}/linux-${KERNEL_VERSION}" ]]; then
        log "Extracting kernel source..."
        extract "${src_dir}/linux-${KERNEL_VERSION}.tar.xz" "${work_dir}"
    fi
}

# Create custom kernel configs
create_kernel_configs() {
    mkdir -p "${CUSTOM_CONFIG}"
    
    # ARM64 config fragment
    cat > "${CUSTOM_CONFIG}/arm64-rustos.config" <<'EOF'
# rustos ARM64 kernel config
CONFIG_LOCALVERSION="-rustos-arm64"
CONFIG_DEFAULT_HOSTNAME="rustos-arm64"

# Boot options
CONFIG_EFI=y
CONFIG_EFI_STUB=y
CONFIG_EFI_MIXED=y
CONFIG_CMDLINE_BOOL=y
CONFIG_CMDLINE="console=ttyAMA0,115200 root=/dev/vda ro"

# Filesystems
CONFIG_EXT4_FS=y
CONFIG_EXT4_FS_POSIX_ACL=y
CONFIG_EXT4_FS_SECURITY=y
CONFIG_BTRFS_FS=y
CONFIG_F2FS_FS=y
CONFIG_XFS_FS=y
CONFIG_OVERLAY_FS=y

# Network
CONFIG_NET=y
CONFIG_PACKET=y
CONFIG_UNIX=y
CONFIG_INET=y
CONFIG_IPV6=y
CONFIG_NETFILTER=y
CONFIG_BRIDGE=y
CONFIG_VLAN_8021Q=y

# Virtualization
CONFIG_VIRTIO=y
CONFIG_VIRTIO_PCI=y
CONFIG_VIRTIO_BALLOON=y
CONFIG_VIRTIO_BLK=y
CONFIG_VIRTIO_NET=y
CONFIG_VIRTIO_CONSOLE=y
CONFIG_VIRTIO_RNG=y
CONFIG_VIRTIO_SCSI=y
CONFIG_VIRTIO_VSOCKETS=y

# QEMU virt machine support
CONFIG_ARM64_VIRTIO=y
CONFIG_PCI_HOST_GENERIC=y
CONFIG_PCI_ECAM=y

# Device drivers
CONFIG_SCSI=y
CONFIG_BLK_DEV_SD=y
CONFIG_BLK_DEV_NVME=y
CONFIG_VIRTIO_BLK=y
CONFIG_NET_VENDOR_VIRTIO=y
CONFIG_VIRTIO_NET=y

# Serial
CONFIG_SERIAL_8250=y
CONFIG_SERIAL_8250_CONSOLE=y
CONFIG_SERIAL_OF_PLATFORM=y

# RNG
CONFIG_HW_RANDOM=y
CONFIG_HW_RANDOM_VIRTIO=y

# Crypto
CONFIG_CRYPTO=y
CONFIG_CRYPTO_AES=y
CONFIG_CRYPTO_SHA256=y
CONFIG_CRYPTO_SHA512=y

# Debug
CONFIG_DEBUG_KERNEL=y
CONFIG_DEBUG_INFO=y
CONFIG_DEBUG_INFO_DWARF5=y
CONFIG_KALLSYMS=y
CONFIG_KALLSYMS_ALL=y
EOF

    # RISC-V64 config fragment
    cat > "${CUSTOM_CONFIG}/riscv64-rustos.config" <<'EOF'
# rustos RISC-V64 kernel config
CONFIG_LOCALVERSION="-rustos-riscv64"
CONFIG_DEFAULT_HOSTNAME="rustos-riscv64"

# Boot options
CONFIG_EFI=y
CONFIG_EFI_STUB=y
CONFIG_CMDLINE_BOOL=y
CONFIG_CMDLINE="console=ttyS0,115200 root=/dev/vda ro"

# Filesystems
CONFIG_EXT4_FS=y
CONFIG_EXT4_FS_POSIX_ACL=y
CONFIG_EXT4_FS_SECURITY=y
CONFIG_BTRFS_FS=y
CONFIG_F2FS_FS=y
CONFIG_XFS_FS=y
CONFIG_OVERLAY_FS=y

# Network
CONFIG_NET=y
CONFIG_PACKET=y
CONFIG_UNIX=y
CONFIG_INET=y
CONFIG_IPV6=y
CONFIG_NETFILTER=y
CONFIG_BRIDGE=y
CONFIG_VLAN_8021Q=y

# Virtualization
CONFIG_VIRTIO=y
CONFIG_VIRTIO_PCI=y
CONFIG_VIRTIO_BALLOON=y
CONFIG_VIRTIO_BLK=y
CONFIG_VIRTIO_NET=y
CONFIG_VIRTIO_CONSOLE=y
CONFIG_VIRTIO_RNG=y
CONFIG_VIRTIO_SCSI=y
CONFIG_VIRTIO_VSOCKETS=y

# RISC-V specific
CONFIG_RISCV=y
CONFIG_RISCV_ISA_EXT_ZICBOZ=y
CONFIG_RISCV_ISA_EXT_ZICBOM=y
CONFIG_RISCV_ISA_EXT_SVINVAL=y

# QEMU virt machine support
CONFIG_PCI_HOST_GENERIC=y
CONFIG_PCI_ECAM=y

# Device drivers
CONFIG_SCSI=y
CONFIG_BLK_DEV_SD=y
CONFIG_BLK_DEV_NVME=y
CONFIG_VIRTIO_BLK=y
CONFIG_NET_VENDOR_VIRTIO=y
CONFIG_VIRTIO_NET=y

# Serial
CONFIG_SERIAL_8250=y
CONFIG_SERIAL_8250_CONSOLE=y
CONFIG_SERIAL_OF_PLATFORM=y

# RNG
CONFIG_HW_RANDOM=y
CONFIG_HW_RANDOM_VIRTIO=y

# Crypto
CONFIG_CRYPTO=y
CONFIG_CRYPTO_AES=y
CONFIG_CRYPTO_SHA256=y
CONFIG_CRYPTO_SHA512=y

# Debug
CONFIG_DEBUG_KERNEL=y
CONFIG_DEBUG_INFO=y
CONFIG_DEBUG_INFO_DWARF5=y
CONFIG_KALLSYMS=y
CONFIG_KALLSYMS_ALL=y
EOF
}

# Build kernel for architecture
build_kernel() {
    local arch="$1"
    local kernel_arch="${KERNEL_ARCH[${arch}]}"
    local defconfig="${KERNEL_DEFCONFIG[${arch}]}"
    local config_fragment="${CUSTOM_CONFIG}/${arch}-rustos.config"
    local work_dir="${BUILD_DIR}/work/linux-${KERNEL_VERSION}"
    local build_dir="${BUILD_DIR}/build-kernel-${arch}"
    local output_dir="${DIST_DIR}/${arch}"
    local cross_compile=""
    
    # Determine cross-compile prefix
    if [[ -f "${SCRIPT_DIR}/../cross-env.sh" ]]; then
        source "${SCRIPT_DIR}/../cross-env.sh"
    fi
    
    case "${arch}" in
        aarch64)
            cross_compile="${AARCH64_TARGET}-"
            ;;
        riscv64)
            cross_compile="${RISCV64_TARGET}-"
            ;;
    esac
    
    log "Building kernel for ${arch} (${kernel_arch})"
    
    mkdir -p "${build_dir}" "${output_dir}"
    cd "${work_dir}"
    
    # Clean
    make ARCH="${kernel_arch}" CROSS_COMPILE="${cross_compile}" O="${build_dir}" mrproper \
        2>&1 | tee "${LOG_DIR}/kernel-${arch}-mrproper.log"
    
    # Base config
    make ARCH="${kernel_arch}" CROSS_COMPILE="${cross_compile}" O="${build_dir}" "${defconfig}" \
        2>&1 | tee "${LOG_DIR}/kernel-${arch}-defconfig.log"
    
    # Apply custom config
    if [[ -f "${config_fragment}" ]]; then
        log "Applying custom config fragment for ${arch}"
        cat "${config_fragment}" >> "${build_dir}/.config"
    fi
    
    # Olddefconfig to resolve dependencies
    make ARCH="${kernel_arch}" CROSS_COMPILE="${cross_compile}" O="${build_dir}" olddefconfig \
        2>&1 | tee "${LOG_DIR}/kernel-${arch}-olddefconfig.log"
    
    # Build kernel
    make ARCH="${kernel_arch}" CROSS_COMPILE="${cross_compile}" O="${build_dir}" -j"${MAKE_JOBS}" \
        2>&1 | tee "${LOG_DIR}/kernel-${arch}-build.log"
    
    # Install modules
    make ARCH="${kernel_arch}" CROSS_COMPILE="${cross_compile}" O="${build_dir}" \
        INSTALL_MOD_PATH="${output_dir}" modules_install \
        2>&1 | tee "${LOG_DIR}/kernel-${arch}-modules-install.log"
    
    # Copy kernel image
    case "${arch}" in
        aarch64)
            cp "${build_dir}/arch/arm64/boot/Image" "${output_dir}/Image"
            cp "${build_dir}/arch/arm64/boot/Image.gz" "${output_dir}/Image.gz" 2>/dev/null || true
            # Copy DTBs
            mkdir -p "${output_dir}/dtb"
            cp "${build_dir}/arch/arm64/boot/dts/arm64"/*.dtb "${output_dir}/dtb/" 2>/dev/null || true
            ;;
        riscv64)
            cp "${build_dir}/arch/riscv/boot/Image" "${output_dir}/Image"
            cp "${build_dir}/arch/riscv/boot/Image.gz" "${output_dir}/Image.gz" 2>/dev/null || true
            # Copy DTBs
            mkdir -p "${output_dir}/dtb"
            cp "${build_dir}/arch/riscv/boot/dts"/*.dtb "${output_dir}/dtb/" 2>/dev/null || true
            ;;
    esac
    
    # Copy config
    cp "${build_dir}/.config" "${output_dir}/config-${KERNEL_VERSION}-${arch}"
    
    success "Kernel for ${arch} built successfully"
    ls -lh "${output_dir}/Image"*
}

# Build DTBs for specific boards
build_dtb() {
    local arch="$1"
    local kernel_arch="${KERNEL_ARCH[${arch}]}"
    local build_dir="${BUILD_DIR}/build-kernel-${arch}"
    local output_dir="${DIST_DIR}/${arch}"
    local cross_compile=""
    
    case "${arch}" in
        aarch64)
            cross_compile="${AARCH64_TARGET}-"
            ;;
        riscv64)
            cross_compile="${RISCV64_TARGET}-"
            ;;
    esac
    
    log "Building DTBs for ${arch}"
    
    cd "${BUILD_DIR}/work/linux-${KERNEL_VERSION}"
    
    make ARCH="${kernel_arch}" CROSS_COMPILE="${cross_compile}" O="${build_dir}" dtbs \
        2>&1 | tee "${LOG_DIR}/kernel-${arch}-dtbs.log"
    
    mkdir -p "${output_dir}/dtb"
    case "${arch}" in
        aarch64)
            cp "${build_dir}/arch/arm64/boot/dts/arm64"/*.dtb "${output_dir}/dtb/"
            ;;
        riscv64)
            cp "${build_dir}/arch/riscv/boot/dts"/*.dtb "${output_dir}/dtb/"
            ;;
    esac
    
    success "DTBs for ${arch} built"
}

# Main
main() {
    install_deps
    download_kernel
    extract_kernel
    create_kernel_configs
    
    for arch in "${!KERNEL_ARCH[@]}"; do
        build_kernel "${arch}"
        build_dtb "${arch}"
    done
    
    success "Linux kernel cross-compilation completed!"
    log "Kernel images in: ${DIST_DIR}"
}

main "$@"