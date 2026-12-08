#!/bin/bash
# Step 6: QEMU User-Mode Static Binaries
# Installs and configures qemu-user-static for aarch64 and riscv64

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

# Configuration
QEMU_VERSION="8.2.0"
QEMU_URL="https://download.qemu.org/qemu-${QEMU_VERSION}.tar.xz"

TARGETS=("aarch64" "riscv64")
INSTALL_PREFIX="${CROSS_PREFIX:-/opt/cross}/qemu-user"
MAKE_JOBS="${MAKE_JOBS:-$(nproc)}"

log "Building QEMU user-mode static binaries for: ${TARGETS[*]}"

# Install dependencies
install_deps() {
    log "Installing QEMU build dependencies..."
    if command -v apt-get &>/dev/null; then
        apt-get update
        apt-get install -y \
            build-essential git wget curl \
            pkg-config libglib2.0-dev libpixman-1-dev \
            libfdt-dev libslirp-dev libcap-ng-dev \
            libattr1-dev libcap-dev librbd-dev \
            libiscsi-dev libnfs-dev liburing-dev \
            python3 python3-venv ninja-build meson \
            libsdl2-dev libgtk-3-dev libvte-2.91-dev \
            libspice-protocol-dev libspice-server-dev \
            libusb-1.0-0-dev libusbredirparser-dev \
            liblzo2-dev libsnappy-dev libzstd-dev \
            libbz2-dev liblzma-dev libnuma-dev
    elif command -v dnf &>/dev/null; then
        dnf install -y \
            gcc gcc-c++ make git wget curl \
            pkgconfig glib2-devel pixman-devel \
            libfdt-devel libslirp-devel libcap-ng-devel \
            attr-devel libcap-devel librbd-devel \
            libiscsi-devel libnfs-devel liburing-devel \
            python3 python3-virtualenv ninja-build meson \
            SDL2-devel gtk3-devel vte291-devel \
            spice-protocol spice-server-devel \
            libusb-devel usbredir-devel \
            lzo-devel snappy-devel zstd-devel \
            bzip2-devel xz-devel numactl-devel
    elif command -v pacman &>/dev/null; then
        pacman -Sy --noconfirm \
            base-devel git wget curl \
            pkgconf glib2 pixman \
            libfdt libslirp libcap-ng \
            attr libcap librbd \
            libiscsi libnfs liburing \
            python3 python-virtualenv ninja meson \
            sdl2 gtk3 vte3 \
            spice-protocol spice \
            libusb usbredir \
            lzo snappy zstd \
            bzip2 xz numactl
    else
        warn "Unknown package manager, assuming dependencies are installed"
    fi
}

# Download QEMU
download_qemu() {
    local src_dir="${BUILD_DIR}/src"
    mkdir -p "${src_dir}"
    cd "${src_dir}"
    
    local tarball="qemu-${QEMU_VERSION}.tar.xz"
    if [[ ! -f "${tarball}" ]]; then
        log "Downloading QEMU ${QEMU_VERSION}..."
        download "${QEMU_URL}" "${tarball}"
    fi
}

# Extract QEMU
extract_qemu() {
    local src_dir="${BUILD_DIR}/src"
    local work_dir="${BUILD_DIR}/work"
    mkdir -p "${work_dir}"
    
    if [[ ! -d "${work_dir}/qemu-${QEMU_VERSION}" ]]; then
        log "Extracting QEMU..."
        extract "${src_dir}/qemu-${QEMU_VERSION}.tar.xz" "${work_dir}"
    fi
}

# Build QEMU user-mode for target
build_qemu_user() {
    local target="$1"
    local work_dir="${BUILD_DIR}/work/qemu-${QEMU_VERSION}"
    local build_dir="${BUILD_DIR}/build-qemu-user-${target}"
    local install_dir="${INSTALL_PREFIX}/${target}"
    
    log "Building QEMU user-mode for ${target}"
    
    mkdir -p "${build_dir}" "${install_dir}"
    cd "${work_dir}"
    
    # Configure for user-mode only, static build
    local target_list="${target}-linux-user"
    case "${target}" in
        aarch64)
            target_list="${target_list},aarch64_be-linux-user"
            ;;
        riscv64)
            target_list="${target_list},riscv32-linux-user"
            ;;
    esac
    
    # Static build configuration
    meson setup "${build_dir}" \
        --prefix="${install_dir}" \
        --buildtype=release \
        -Dtarget_list="${target_list}" \
        -Dstatic=true \
        -Doptimization=3 \
        -Dwerror=false \
        -Ddocs=disabled \
        -Dgtk=disabled \
        -Dsdl=disabled \
        -Dvte=disabled \
        -Dspice=disabled \
        -Dlibusb=disabled \
        -Dlibiscsi=disabled \
        -Dlibnfs=disabled \
        -Dlibrbd=disabled \
        -Dlibslirp=disabled \
        -Dfdt=disabled \
        -Dcapstone=disabled \
        -Dtpm=disabled \
        -Dcrypto=disabled \
        -Dtls=disabled \
        2>&1 | tee "${LOG_DIR}/qemu-user-${target}-configure.log"
    
    # Build
    ninja -C "${build_dir}" -j"${MAKE_JOBS}" \
        2>&1 | tee "${LOG_DIR}/qemu-user-${target}-build.log"
    
    # Install
    ninja -C "${build_dir}" install \
        2>&1 | tee "${LOG_DIR}/qemu-user-${target}-install.log"
    
    # Verify
    if [[ -x "${install_dir}/bin/qemu-${target}-static" ]]; then
        success "QEMU user-mode for ${target} built"
        "${install_dir}/bin/qemu-${target}-static" --version
    else
        error "QEMU user-mode build failed for ${target}"
        return 1
    fi
}

# Register QEMU with binfmt_misc
register_binfmt() {
    log "Registering QEMU with binfmt_misc..."
    
    # Check if binfmt_misc is mounted
    if [[ ! -d /proc/sys/fs/binfmt_misc ]]; then
        log "Mounting binfmt_misc..."
        mount -t binfmt_misc none /proc/sys/fs/binfmt_misc 2>/dev/null || {
            warn "Could not mount binfmt_misc, skipping registration"
            return 0
        }
    fi
    
    # Register each target
    for target in "${TARGETS[@]}"; do
        local qemu_bin="${INSTALL_PREFIX}/${target}/bin/qemu-${target}-static"
        if [[ -x "${qemu_bin}" ]]; then
            local fmt_file="/proc/sys/fs/binfmt_misc/qemu-${target}"
            if [[ ! -f "${fmt_file}" ]]; then
                log "Registering ${target}..."
                case "${target}" in
                    aarch64)
                        echo ':qemu-aarch64:M::\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\xb7\x00:\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff:/opt/cross/qemu-user/aarch64/bin/qemu-aarch64-static:' > /proc/sys/fs/binfmt_misc/register
                        ;;
                    riscv64)
                        echo ':qemu-riscv64:M::\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\xf3\x00:\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff:/opt/cross/qemu-user/riscv64/bin/qemu-riscv64-static:' > /proc/sys/fs/binfmt_misc/register
                        ;;
                esac
                success "Registered ${target} with binfmt_misc"
            else
                log "${target} already registered"
            fi
        fi
    done
}

# Create wrapper scripts
create_wrappers() {
    local wrapper_dir="${SCRIPT_DIR}/../qemu-wrappers"
    mkdir -p "${wrapper_dir}"
    
    # qemu-user wrapper
    cat > "${wrapper_dir}/qemu-user" <<'EOF'
#!/bin/bash
# qemu-user wrapper for cross-architecture execution

set -euo pipefail

QEMU_PREFIX="/opt/cross/qemu-user"

usage() {
    cat <<EOU
Usage: $0 <arch> <command> [args...]

Architectures:
  aarch64   Run aarch64 binary
  riscv64   Run riscv64 binary

Example:
  qemu-user aarch64 /bin/bash
  qemu-user riscv64 ./myprogram
EOU
    exit 1
}

if [[ $# -lt 2 ]]; then
    usage
fi

ARCH="$1"
shift

case "${ARCH}" in
    aarch64)
        exec "${QEMU_PREFIX}/aarch64/bin/qemu-aarch64-static" "$@"
        ;;
    riscv64)
        exec "${QEMU_PREFIX}/riscv64/bin/qemu-riscv64-static" "$@"
        ;;
    *)
        echo "Unknown architecture: ${ARCH}"
        usage
        ;;
esac
EOF
    chmod +x "${wrapper_dir}/qemu-user"
    
    # qemu-user with custom rootfs
    cat > "${wrapper_dir}/qemu-user-chroot" <<'EOF'
#!/bin/bash
# qemu-user with chroot-like environment

set -euo pipefail

QEMU_PREFIX="/opt/cross/qemu-user"

usage() {
    cat <<EOU
Usage: $0 <arch> <rootfs> <command> [args...]

Architectures:
  aarch64   Run aarch64 binary in rootfs
  riscv64   Run riscv64 binary in rootfs

Example:
  qemu-user-chroot aarch64 /path/to/rootfs /bin/bash
EOU
    exit 1
}

if [[ $# -lt 3 ]]; then
    usage
fi

ARCH="$1"
ROOTFS="$2"
shift 2

if [[ ! -d "${ROOTFS}" ]]; then
    echo "Rootfs not found: ${ROOTFS}"
    exit 1
fi

case "${ARCH}" in
    aarch64)
        QEMU="${QEMU_PREFIX}/aarch64/bin/qemu-aarch64-static"
        ;;
    riscv64)
        QEMU="${QEMU_PREFIX}/riscv64/bin/qemu-riscv64-static"
        ;;
    *)
        echo "Unknown architecture: ${ARCH}"
        usage
        ;;
esac

# Copy qemu binary to rootfs if not present
mkdir -p "${ROOTFS}/usr/bin"
cp "${QEMU}" "${ROOTFS}/usr/bin/"

exec "${QEMU}" -L "${ROOTFS}" "$@"
EOF
    chmod +x "${wrapper_dir}/qemu-user-chroot"
    
    success "QEMU user-mode wrappers created in ${wrapper_dir}"
}

# Install systemd-binfmt service (optional)
create_binfmt_service() {
    local service_dir="/etc/systemd/system"
    if [[ -d "${service_dir}" && $EUID -eq 0 ]]; then
        log "Creating systemd-binfmt service..."
        cat > "${service_dir}/qemu-user-static.service" <<'EOF'
[Unit]
Description=QEMU User Static Binary Format Registration
Documentation=man:systemd-binfmt.service(8)
DefaultDependencies=no
Before=sysinit.target
ConditionPathExists=/proc/sys/fs/binfmt_misc/
ConditionPathExists=!/proc/sys/fs/binfmt_misc/qemu-aarch64
ConditionPathExists=!/proc/sys/fs/binfmt_misc/qemu-riscv64

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/opt/cross/qemu-user/register-binfmt.sh
TimeoutSec=0

[Install]
WantedBy=sysinit.target
EOF
        
        # Create registration script
        cat > "/opt/cross/qemu-user/register-binfmt.sh" <<'REGISTER_EOF'
#!/bin/bash
# Register QEMU user-mode binaries with binfmt_misc

QEMU_PREFIX="/opt/cross/qemu-user"

mount -t binfmt_misc none /proc/sys/fs/binfmt_misc 2>/dev/null || true

# aarch64
if [[ -x "${QEMU_PREFIX}/aarch64/bin/qemu-aarch64-static" ]]; then
    echo ':qemu-aarch64:M::\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\xb7\x00:\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff:/opt/cross/qemu-user/aarch64/bin/qemu-aarch64-static:' > /proc/sys/fs/binfmt_misc/register 2>/dev/null || true
fi

# riscv64
if [[ -x "${QEMU_PREFIX}/riscv64/bin/qemu-riscv64-static" ]]; then
    echo ':qemu-riscv64:M::\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\xf3\x00:\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff:/opt/cross/qemu-user/riscv64/bin/qemu-riscv64-static:' > /proc/sys/fs/binfmt_misc/register 2>/dev/null || true
fi
REGISTER_EOF
        chmod +x "/opt/cross/qemu-user/register-binfmt.sh"
        
        systemctl daemon-reload
        systemctl enable qemu-user-static.service
        success "systemd-binfmt service created and enabled"
    else
        log "Skipping systemd service (not root or systemd not found)"
    fi
}

# Main
main() {
    install_deps
    download_qemu
    extract_qemu
    
    for target in "${TARGETS[@]}"; do
        build_qemu_user "${target}"
    done
    
    register_binfmt
    create_wrappers
    create_binfmt_service
    
    success "QEMU user-mode static binaries completed!"
    log "Binaries in: ${INSTALL_PREFIX}"
    log "Wrappers in: ${SCRIPT_DIR}/../qemu-wrappers"
}

main "$@"