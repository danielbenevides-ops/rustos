#!/bin/bash
# Step 7: chroot with qemu-user for aarch64/riscv64
# Sets up chroot environments for cross-building and testing

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

# Configuration
CHROOT_BASE="${CHROOT_BASE:-/opt/chroot}"
TARGETS=("aarch64-musl" "aarch64-glibc" "riscv64-musl" "riscv64-glibc")

log "Setting up chroot environments for: ${TARGETS[*]}"
log "Chroot base: ${CHROOT_BASE}"

# Check for qemu-user
check_qemu_user() {
    for target in "${TARGETS[@]}"; do
        local arch="${target%-*}"
        local qemu_bin="/opt/cross/qemu-user/${arch}/bin/qemu-${arch}-static"
        if [[ ! -x "${qemu_bin}" ]]; then
            error "qemu-user not found for ${arch}: ${qemu_bin}"
            error "Run 06-qemu-user.sh first"
            return 1
        fi
    done
    success "qemu-user binaries found"
}

# Create base chroot structure
create_chroot_structure() {
    local target="$1"
    local chroot_dir="${CHROOT_BASE}/${target}"
    
    log "Creating chroot structure for ${target} at ${chroot_dir}"
    
    mkdir -p "${chroot_dir}"/{bin,sbin,etc,proc,sys,dev,root,home,tmp,var,lib,lib64,usr,opt,run}
    mkdir -p "${chroot_dir}"/usr/{bin,sbin,lib,lib64,include,share,local}
    mkdir -p "${chroot_dir}"/var/{lib,log,cache,spool,lock,run}
    mkdir -p "${chroot_dir}"/etc/{skel,profile.d,init.d,rc.d}
    
    # Create essential symlinks
    cd "${chroot_dir}"
    ln -sf usr/bin bin 2>/dev/null || true
    ln -sf usr/sbin sbin 2>/dev/null || true
    ln -sf usr/lib lib 2>/dev/null || true
    ln -sf usr/lib64 lib64 2>/dev/null || true
    ln -sf run var/run 2>/dev/null || true
    ln -sf run/lock var/lock 2>/dev/null || true
}

# Populate chroot with BusyBox
populate_busybox() {
    local target="$1"
    local chroot_dir="${CHROOT_BASE}/${target}"
    local busybox_dir="${DIST_DIR}/busybox/${target}"
    
    log "Populating chroot with BusyBox for ${target}"
    
    if [[ ! -d "${busybox_dir}" ]]; then
        error "BusyBox not found for ${target} at ${busybox_dir}"
        error "Run 04-busybox.sh first"
        return 1
    fi
    
    # Copy BusyBox
    cp -a "${busybox_dir}"/* "${chroot_dir}/"
    
    # Create essential symlinks
    cd "${chroot_dir}"
    for prog in $(./bin/busybox --list); do
        ln -sf busybox "bin/${prog}" 2>/dev/null || true
        ln -sf busybox "sbin/${prog}" 2>/dev/null || true
        ln -sf busybox "usr/bin/${prog}" 2>/dev/null || true
        ln -sf busybox "usr/sbin/${prog}" 2>/dev/null || true
    done
}

# Setup qemu-user in chroot
setup_qemu_in_chroot() {
    local target="$1"
    local arch="${target%-*}"
    local chroot_dir="${CHROOT_BASE}/${target}"
    local qemu_bin="/opt/cross/qemu-user/${arch}/bin/qemu-${arch}-static"
    
    log "Setting up qemu-user in chroot for ${target}"
    
    mkdir -p "${chroot_dir}/usr/bin"
    cp "${qemu_bin}" "${chroot_dir}/usr/bin/"
    
    # Create wrapper script
    cat > "${chroot_dir}/usr/bin/qemu-wrapper" <<EOF
#!/bin/sh
# qemu-user wrapper for chroot
exec /usr/bin/qemu-${arch}-static -L / "\$@"
EOF
    chmod +x "${chroot_dir}/usr/bin/qemu-wrapper"
}

# Create essential config files
create_config_files() {
    local target="$1"
    local chroot_dir="${CHROOT_BASE}/${target}"
    local arch="${target%-*}"
    local libc="${target##*-}"
    
    log "Creating config files for ${target}"
    
    # /etc/passwd
    cat > "${chroot_dir}/etc/passwd" <<EOF
root:x:0:0:root:/root:/bin/sh
daemon:x:1:1:daemon:/usr/sbin:/bin/false
bin:x:2:2:bin:/bin:/bin/false
sys:x:3:3:sys:/dev:/bin/false
sync:x:4:65534:sync:/bin:/bin/sync
games:x:5:60:games:/usr/games:/bin/false
man:x:6:12:man:/var/cache/man:/bin/false
lp:x:7:7:lp:/var/spool/lpd:/bin/false
mail:x:8:8:mail:/var/mail:/bin/false
news:x:9:9:news:/var/spool/news:/bin/false
uucp:x:10:10:uucp:/var/spool/uucp:/bin/false
proxy:x:13:13:proxy:/bin:/bin/false
www-data:x:33:33:www-data:/var/www:/bin/false
backup:x:34:34:backup:/var/backups:/bin/false
list:x:38:38:Mailing List Manager:/var/list:/bin/false
irc:x:39:39:ircd:/var/run/ircd:/bin/false
gnats:x:41:41:Gnats Bug-Reporting System (admin):/var/lib/gnats:/bin/false
nobody:x:65534:65534:nobody:/nonexistent:/bin/false
user:x:1000:1000:user,,,:/home/user:/bin/sh
EOF
    
    # /etc/group
    cat > "${chroot_dir}/etc/group" <<EOF
root:x:0:
daemon:x:1:
bin:x:2:
sys:x:3:
adm:x:4:
tty:x:5:
disk:x:6:
lp:x:7:
mail:x:8:
news:x:9:
uucp:x:10:
man:x:12:
proxy:x:13:
kmem:x:15:
dialout:x:20:
fax:x:21:
voice:x:22:
cdrom:x:24:
floppy:x:25:
tape:x:26:
sudo:x:27:
audio:x:29:
dip:x:30:
www-data:x:33:
backup:x:34:
operator:x:37:
list:x:38:
irc:x:39:
src:x:40:
gnats:x:41:
shadow:x:42:
utmp:x:43:
video:x:44:
sasl:x:45:
plugdev:x:46:
staff:x:50:
games:x:60:
users:x:100:
nogroup:x:65534:
user:x:1000:
EOF
    
    # /etc/shadow (no passwords)
    cat > "${chroot_dir}/etc/shadow" <<EOF
root:*:19000:0:99999:7:::
daemon:*:19000:0:99999:7:::
bin:*:19000:0:99999:7:::
sys:*:19000:0:99999:7:::
sync:*:19000:0:99999:7:::
games:*:19000:0:99999:7:::
man:*:19000:0:99999:7:::
lp:*:19000:0:99999:7:::
mail:*:19000:0:99999:7:::
news:*:19000:0:99999:7:::
uucp:*:19000:0:99999:7:::
proxy:*:19000:0:99999:7:::
www-data:*:19000:0:99999:7:::
backup:*:19000:0:99999:7:::
list:*:19000:0:99999:7:::
irc:*:19000:0:99999:7:::
gnats:*:19000:0:99999:7:::
nobody:*:19000:0:99999:7:::
user:*:19000:0:99999:7:::
EOF
    
    # /etc/hostname
    echo "rustos-${target}" > "${chroot_dir}/etc/hostname"
    
    # /etc/hosts
    cat > "${chroot_dir}/etc/hosts" <<EOF
127.0.0.1    localhost
::1          localhost
127.0.1.1    rustos-${target}
EOF
    
    # /etc/resolv.conf
    cat > "${chroot_dir}/etc/resolv.conf" <<EOF
nameserver 8.8.8.8
nameserver 1.1.1.1
EOF
    
    # /etc/fstab
    cat > "${chroot_dir}/etc/fstab" <<EOF
# <file system> <mount point> <type> <options> <dump> <pass>
proc            /proc           proc    defaults        0       0
sysfs           /sys            sysfs   defaults        0       0
devtmpfs        /dev            devtmpfs defaults      0       0
devpts          /dev/pts        devpts  defaults        0       0
tmpfs           /dev/shm        tmpfs   defaults        0       0
tmpfs           /run            tmpfs   defaults        0       0
tmpfs           /tmp            tmpfs   defaults        0       0
EOF
    
    # /etc/profile
    cat > "${chroot_dir}/etc/profile" <<EOF
# System-wide profile

export PATH="/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
export PS1='\u@\h:\w\$ '

if [ -d /etc/profile.d ]; then
    for i in /etc/profile.d/*.sh; do
        if [ -r \$i ]; then
            . \$i
        fi
    done
    unset i
fi

# Architecture info
export RUSTOS_ARCH="${arch}"
export RUSTOS_LIBC="${libc}"
EOF
    
    # /etc/profile.d/rustos.sh
    cat > "${chroot_dir}/etc/profile.d/rustos.sh" <<EOF
#!/bin/sh
# rustos environment

export CC="/usr/bin/cc"
export CXX="/usr/bin/c++"
export AR="/usr/bin/ar"
export RANLIB="/usr/bin/ranlib"
export STRIP="/usr/bin/strip"
export PKG_CONFIG_PATH="/usr/lib/pkgconfig:/usr/share/pkgconfig"
export PKG_CONFIG_LIBDIR="/usr/lib/pkgconfig:/usr/share/pkgconfig"
EOF
    chmod +x "${chroot_dir}/etc/profile.d/rustos.sh"
    
    # /etc/os-release
    cat > "${chroot_dir}/etc/os-release" <<EOF
NAME="rustos"
VERSION="bootstrap"
ID=rustos
PRETTY_NAME="rustos (${target})"
VERSION_ID="bootstrap"
HOME_URL="https://github.com/rustos/rustos"
SUPPORT_URL="https://github.com/rustos/rustos/issues"
BUG_REPORT_URL="https://github.com/rustos/rustos/issues"
EOF
    
    # /etc/ld.so.conf
    cat > "${chroot_dir}/etc/ld.so.conf" <<EOF
/usr/lib
/usr/lib64
/usr/local/lib
/usr/local/lib64
/lib
/lib64
EOF
    
    # Create ld.so.cache
    if command -v ldconfig &>/dev/null; then
        ldconfig -r "${chroot_dir}" 2>/dev/null || true
    fi
}

# Create init script for chroot
create_chroot_init() {
    local target="$1"
    local chroot_dir="${CHROOT_BASE}/${target}"
    
    cat > "${chroot_dir}/init" <<'EOF'
#!/bin/sh
# chroot init script

export PATH=/bin:/sbin:/usr/bin:/usr/sbin

# Mount virtual filesystems
mount -t proc none /proc 2>/dev/null || true
mount -t sysfs none /sys 2>/dev/null || true
mount -t devtmpfs none /dev 2>/dev/null || true
mkdir -p /dev/pts
mount -t devpts none /dev/pts 2>/dev/null || true
mkdir -p /dev/shm
mount -t tmpfs none /dev/shm 2>/dev/null || true
mkdir -p /run
mount -t tmpfs none /run 2>/dev/null || true
mkdir -p /tmp
mount -t tmpfs none /tmp 2>/dev/null || true

# Set hostname
hostname -F /etc/hostname 2>/dev/null || true

# Start logging
exec 0</dev/console
exec 1>/dev/console
exec 2>/dev/null

echo "=== rustos chroot ==="
echo "Arch: $(cat /etc/os-release | grep PRETTY_NAME | cut -d= -f2)"
echo ""

# Execute command or shell
if [ $# -gt 0 ]; then
    exec "$@"
else
    exec /bin/sh
fi
EOF
    chmod +x "${chroot_dir}/init"
}

# Create chroot enter script
create_enter_script() {
    local target="$1"
    local chroot_dir="${CHROOT_BASE}/${target}"
    local enter_script="${SCRIPT_DIR}/../chroot-enter-${target}"
    
    cat > "${enter_script}" <<EOF
#!/bin/bash
# Enter rustos chroot for ${target}

set -euo pipefail

CHROOT_DIR="${chroot_dir}"

if [[ ! -d "\${CHROOT_DIR}" ]]; then
    echo "Chroot not found: \${CHROOT_DIR}"
    echo "Run 07-chroot-setup.sh first"
    exit 1
fi

# Check if running as root
if [[ \$EUID -ne 0 ]]; then
    echo "This script must be run as root"
    exit 1
fi

# Mount virtual filesystems
mount -t proc none \${CHROOT_DIR}/proc 2>/dev/null || true
mount -t sysfs none \${CHROOT_DIR}/sys 2>/dev/null || true
mount -t devtmpfs none \${CHROOT_DIR}/dev 2>/dev/null || true
mount -t devpts none \${CHROOT_DIR}/dev/pts 2>/dev/null || true
mount -t tmpfs none \${CHROOT_DIR}/dev/shm 2>/dev/null || true
mount -t tmpfs none \${CHROOT_DIR}/run 2>/dev/null || true
mount -t tmpfs none \${CHROOT_DIR}/tmp 2>/dev/null || true

# Bind mount host directories if needed
mount --bind /dev \${CHROOT_DIR}/dev 2>/dev/null || true

# Enter chroot
if [[ \$# -eq 0 ]]; then
    chroot \${CHROOT_DIR} /init
else
    chroot \${CHROOT_DIR} /init "\$@"
fi

# Cleanup
umount \${CHROOT_DIR}/dev/pts 2>/dev/null || true
umount \${CHROOT_DIR}/dev/shm 2>/dev/null || true
umount \${CHROOT_DIR}/dev 2>/dev/null || true
umount \${CHROOT_DIR}/run 2>/dev/null || true
umount \${CHROOT_DIR}/tmp 2>/dev/null || true
umount \${CHROOT_DIR}/sys 2>/dev/null || true
umount \${CHROOT_DIR}/proc 2>/dev/null || true
EOF
    chmod +x "${enter_script}"
    
    success "Created enter script: ${enter_script}"
}

# Build xbps in chroot
bootstrap_xbps_in_chroot() {
    local target="$1"
    local chroot_dir="${CHROOT_BASE}/${target}"
    local arch="${target%-*}"
    local libc="${target##*-}"
    
    log "Bootstrapping xbps in chroot for ${target}"
    
    # This would be run inside the chroot
    cat > "${chroot_dir}/bootstrap-xbps.sh" <<EOF
#!/bin/sh
# Bootstrap xbps inside chroot

set -e

# Install base packages
xbps-install -S -y base-system

# Install build tools
xbps-install -y \\
    build-essential \\
    git \\
    wget \\
    curl \\
    pkg-config \\
    python3 \\
    meson \\
    ninja

# Configure xbps for cross-compilation
mkdir -p /etc/xbps.d
cat > /etc/xbps.d/00-cross.conf <<XBPS_EOF
# Cross-compilation settings
repository=/var/cache/xbps/rustos-\${RUSTOS_ARCH}-\${RUSTOS_LIBC}
XBPS_EOF

echo "xbps bootstrapped in chroot"
EOF
    chmod +x "${chroot_dir}/bootstrap-xbps.sh"
}

# Main
main() {
    check_qemu_user
    
    for target in "${TARGETS[@]}"; do
        log "=== Setting up chroot for ${target} ==="
        
        create_chroot_structure "${target}"
        populate_busybox "${target}"
        setup_qemu_in_chroot "${target}"
        create_config_files "${target}"
        create_chroot_init "${target}"
        create_enter_script "${target}"
        bootstrap_xbps_in_chroot "${target}"
        
        success "Chroot for ${target} ready at ${CHROOT_BASE}/${target}"
    done
    
    # Create master enter script
    cat > "${SCRIPT_DIR}/../chroot-enter" <<'EOF'
#!/bin/bash
# Master chroot enter script

set -euo pipefail

CHROOT_BASE="/opt/chroot"

usage() {
    cat <<EOU
Usage: $0 <target> [command...]

Targets:
  aarch64-musl
  aarch64-glibc
  riscv64-musl
  riscv64-glibc

Examples:
  $0 aarch64-musl
  $0 riscv64-glibc /bin/bash
EOU
    exit 1
}

if [[ $# -lt 1 ]]; then
    usage
fi

TARGET="$1"
shift

ENTER_SCRIPT="${CHROOT_BASE}/../chroot-enter-${TARGET}"
if [[ ! -x "${ENTER_SCRIPT}" ]]; then
    echo "Enter script not found for ${TARGET}"
    exit 1
fi

exec "${ENTER_SCRIPT}" "$@"
EOF
    chmod +x "${SCRIPT_DIR}/../chroot-enter"
    
    success "Chroot environments setup completed!"
    log "Chroots in: ${CHROOT_BASE}"
    log "Enter with: ${SCRIPT_DIR}/../chroot-enter <target>"
}

main "$@"