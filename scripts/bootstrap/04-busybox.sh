#!/bin/bash
# Step 4: BusyBox Cross-Compile
# Builds BusyBox for aarch64 and riscv64 (musl and glibc)

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

# Configuration
BUSYBOX_VERSION="1.36.1"
BUSYBOX_URL="https://busybox.net/downloads/busybox-${BUSYBOX_VERSION}.tar.bz2"

TARGETS=("aarch64-musl" "aarch64-glibc" "riscv64-musl" "riscv64-glibc")
DIST_DIR="${DIST_DIR}/busybox"
MAKE_JOBS="${MAKE_JOBS:-$(nproc)}"

log "Building BusyBox ${BUSYBOX_VERSION} for targets: ${TARGETS[*]}"

# Install dependencies
install_deps() {
    log "Installing BusyBox build dependencies..."
    if command -v apt-get &>/dev/null; then
        apt-get update
        apt-get install -y \
            build-essential git wget curl \
            libncurses-dev
    elif command -v dnf &>/dev/null; then
        dnf install -y \
            gcc make git wget curl \
            ncurses-devel
    elif command -v pacman &>/dev/null; then
        pacman -Sy --noconfirm \
            base-devel git wget curl \
            ncurses
    else
        warn "Unknown package manager, assuming dependencies are installed"
    fi
}

# Download BusyBox
download_busybox() {
    local src_dir="${BUILD_DIR}/src"
    mkdir -p "${src_dir}"
    cd "${src_dir}"
    
    local tarball="busybox-${BUSYBOX_VERSION}.tar.bz2"
    if [[ ! -f "${tarball}" ]]; then
        log "Downloading BusyBox ${BUSYBOX_VERSION}..."
        download "${BUSYBOX_URL}" "${tarball}"
    fi
}

# Extract BusyBox
extract_busybox() {
    local src_dir="${BUILD_DIR}/src"
    local work_dir="${BUILD_DIR}/work"
    mkdir -p "${work_dir}"
    
    if [[ ! -d "${work_dir}/busybox-${BUSYBOX_VERSION}" ]]; then
        log "Extracting BusyBox..."
        extract "${src_dir}/busybox-${BUSYBOX_VERSION}.tar.bz2" "${work_dir}"
    fi
}

# Create BusyBox config
create_busybox_config() {
    local target="$1"
    local config_file="${BUILD_DIR}/work/busybox-${BUSYBOX_VERSION}/.config.${target}"
    
    cat > "${config_file}" <<'EOF'
# BusyBox configuration for rustos

# General
CONFIG_DESKTOP=y
CONFIG_INCLUDE_SUSv2=y
CONFIG_PLATFORM_LINUX=y
CONFIG_FEATURE_BUFFERS_GO_ON_STACK=y
CONFIG_SHOW_USAGE=y
CONFIG_FEATURE_VERBOSE_USAGE=y
CONFIG_FEATURE_COMPRESS_USAGE=y
CONFIG_FEATURE_INSTALLER=y
CONFIG_UNICODE_SUPPORT=y
CONFIG_UNICODE_USING_LOCALE=y
CONFIG_SUBST_WCHAR=63
CONFIG_LAST_SUPPORTED_WCHAR=767
CONFIG_LONG_OPTS=y
CONFIG_FEATURE_DEVPTS=y
CONFIG_FEATURE_UTMP=y
CONFIG_FEATURE_WTMP=y
CONFIG_PIDFILE_PATH="/var/run"
CONFIG_FEATURE_PIDFILE=y
CONFIG_FEATURE_SUID=y
CONFIG_FEATURE_SUID_CONFIG=y
CONFIG_FEATURE_SYSLOG=y
CONFIG_FEATURE_HAVE_RPC=y

# Build options
CONFIG_STATIC=y
CONFIG_PIE=y
CONFIG_NOMMU=n

# Coreutils
CONFIG_BASENAME=y
CONFIG_CAL=y
CONFIG_CAT=y
CONFIG_CHGRP=y
CONFIG_CHMOD=y
CONFIG_CHOWN=y
CONFIG_CHROOT=y
CONFIG_CKSUM=y
CONFIG_COMM=y
CONFIG_CP=y
CONFIG_CP_ALWAYS_COPY=y
CONFIG_CUT=y
CONFIG_DATE=y
CONFIG_FEATURE_DATE_ISOFMT=y
CONFIG_FEATURE_DATE_NANO=y
CONFIG_FEATURE_DATE_COMPAT=y
CONFIG_DD=y
CONFIG_DF=y
CONFIG_DIRNAME=y
CONFIG_DNSDOMAINNAME=y
CONFIG_DOS2UNIX=y
CONFIG_DU=y
CONFIG_ECHO=y
CONFIG_ENV=y
CONFIG_EXPAND=y
CONFIG_EXPR=y
CONFIG_EXPR_MATH_SUPPORT_64=y
CONFIG_FALSE=y
CONFIG_FLOCK=y
CONFIG_FOLD=y
CONFIG_FREE=y
CONFIG_GETOPT=y
CONFIG_GREP=y
CONFIG_GUNZIP=y
CONFIG_GZIP=y
CONFIG_HEAD=y
CONFIG_HOSTID=y
CONFIG_ID=y
CONFIG_INSTALL=y
CONFIG_LN=y
CONFIG_LOGNAME=y
CONFIG_LS=y
CONFIG_FEATURE_LS_FILETYPES=y
CONFIG_FEATURE_LS_FOLLOWLINKS=y
CONFIG_FEATURE_LS_RECURSIVE=y
CONFIG_FEATURE_LS_SORTFILES=y
CONFIG_FEATURE_LS_TIMESTAMPS=y
CONFIG_FEATURE_LS_USERNAME=y
CONFIG_FEATURE_LS_COLOR=y
CONFIG_FEATURE_LS_COLOR_IS_DEFAULT=y
CONFIG_MD5SUM=y
CONFIG_MKDIR=y
CONFIG_MKFIFO=y
CONFIG_MKNOD=y
CONFIG_MKTEMP=y
CONFIG_MORE=y
CONFIG_MV=y
CONFIG_NICE=y
CONFIG_NL=y
CONFIG_NOHUP=y
CONFIG_OD=y
CONFIG_PASTE=y
CONFIG_PRINTENV=y
CONFIG_PRINTF=y
CONFIG_PWD=y
CONFIG_READLINK=y
CONFIG_FEATURE_READLINK_FOLLOW=y
CONFIG_REALPATH=y
CONFIG_RM=y
CONFIG_RMDIR=y
CONFIG_SEQ=y
CONFIG_SLEEP=y
CONFIG_SLEEP_FLOAT=y
CONFIG_SORT=y
CONFIG_FEATURE_SORT_BIG=y
CONFIG_SPLIT=y
CONFIG_STAT=y
CONFIG_FEATURE_STAT_FORMAT=y
CONFIG_STTY=y
CONFIG_SUM=y
CONFIG_SYNC=y
CONFIG_TAC=y
CONFIG_TAIL=y
CONFIG_FEATURE_FANCY_TAIL=y
CONFIG_TEE=y
CONFIG_TEST=y
CONFIG_FEATURE_TEST_64=y
CONFIG_TOUCH=y
CONFIG_TR=y
CONFIG_TRUE=y
CONFIG_TTY=y
CONFIG_UNAME=y
CONFIG_UNEXPAND=y
CONFIG_UNIQ=y
CONFIG_UNLINK=y
CONFIG_UPTIME=y
CONFIG_USLEEP=y
CONFIG_UUDECODE=y
CONFIG_UUENCODE=y
CONFIG_WC=y
CONFIG_WHO=y
CONFIG_WHOAMI=y
CONFIG_XARGS=y
CONFIG_YES=y

# Shell
CONFIG_ASH=y
CONFIG_ASH_OPTIMIZE_FOR_SIZE=y
CONFIG_ASH_BUILTIN_ECHO=y
CONFIG_ASH_BUILTIN_PRINTF=y
CONFIG_ASH_BUILTIN_TEST=y
CONFIG_ASH_CMDCMD=y
CONFIG_ASH_EXPAND_PRMT=y
CONFIG_ASH_GETOPTS=y
CONFIG_ASH_JOB_CONTROL=y
CONFIG_ASH_ALIAS=y
CONFIG_ASH_RANDOM_SUPPORT=y
CONFIG_ASH_PROMPT_ESCAPES=y
CONFIG_ASH_BUILTIN_READ=y
CONFIG_ASH_TYPE=y
CONFIG_ASH_ULIMIT=y
CONFIG_FEATURE_SH_EXTRA_QUIET=y
CONFIG_FEATURE_SH_HISTFILESIZE=y
CONFIG_FEATURE_COMMAND_EDITING=y
CONFIG_FEATURE_COMMAND_TAB_COMPLETION=y
CONFIG_FEATURE_COMMAND_UNDO=y
CONFIG_FEATURE_COMMAND_HISTORY=15
CONFIG_FEATURE_COMMAND_SAVEHISTORY=y

# System utilities
CONFIG_DMESG=y
CONFIG_FBSET=y
CONFIG_FEATURE_FBSET_FANCY=y
CONFIG_FDFLUSH=y
CONFIG_FDFORMAT=y
CONFIG_FDISK=y
CONFIG_FEATURE_FDISK_WRITABLE=y
CONFIG_FDISK_ADVANCED=y
CONFIG_FINDFS=y
CONFIG_FLOCK=y
CONFIG_FSCK=y
CONFIG_FSTRIM=y
CONFIG_GETTY=y
CONFIG_HALT=y
CONFIG_HD=y
CONFIG_HWCLOCK=y
CONFIG_I2CGET=y
CONFIG_I2CSET=y
CONFIG_I2CDUMP=y
CONFIG_I2CDETECT=y
CONFIG_ID=y
CONFIG_KILL=y
CONFIG_KILLALL=y
CONFIG_KLOGD=y
CONFIG_LOGGER=y
CONFIG_LOGREAD=y
CONFIG_LOSSETUP=y
CONFIG_LSPCI=y
CONFIG_LSUSB=y
CONFIG_MAKDEV=y
CONFIG_MESG=y
CONFIG_MKFS_EXT4=y
CONFIG_MKFS_MINIX=y
CONFIG_MKFS_VFAT=y
CONFIG_MKSWAP=y
CONFIG_MORE=y
CONFIG_MOUNT=y
CONFIG_FEATURE_MOUNT_FAKE=y
CONFIG_FEATURE_MOUNT_VERBOSE=y
CONFIG_FEATURE_MOUNT_HELPERS=y
CONFIG_FEATURE_MOUNT_LABEL=y
CONFIG_FEATURE_MOUNT_CIFS=y
CONFIG_FEATURE_MOUNT_FLAGS=y
CONFIG_FEATURE_MOUNT_FSTAB=y
CONFIG_MOUNTPOINT=y
CONFIG_MKTEMP=y
CONFIG_PIVOT_ROOT=y
CONFIG_POWEROFF=y
CONFIG_PRINTENV=y
CONFIG_RDATE=y
CONFIG_RDEV=y
CONFIG_READPROFILE=y
CONFIG_REBOOT=y
CONFIG_RENICE=y
CONFIG_RESET=y
CONFIG_RESIZE=y
CONFIG_RTCWAKE=y
CONFIG_SCRIPT=y
CONFIG_SCRIPTREPLAY=y
CONFIG_SETCONSOLE=y
CONFIG_SETSID=y
CONFIG_SETUIDGID=y
CONFIG_SWITCH_ROOT=y
CONFIG_SYSCTL=y
CONFIG_SYNC=y
CONFIG_SYSLOGD=y
CONFIG_FEATURE_ROTATE_LOGFILE=y
CONFIG_FEATURE_REMOTE_LOG=y
CONFIG_FEATURE_IPC_SYSLOG=y
CONFIG_FEATURE_IPC_SYSLOG_BUFFER_SIZE=16
CONFIG_FEATURE_KMSG_SYSLOG=y
CONFIG_TELINIT=y
CONFIG_ULIMIT=y
CONFIG_UMOUNT=y
CONFIG_FEATURE_UMOUNT_ALL=y
CONFIG_UNAME=y
CONFIG_UPDATE=y
CONFIG_UPTIME=y

# Network utilities
CONFIG_NC=y
CONFIG_NC_SERVER=y
CONFIG_NC_EXTRA=y
CONFIG_NETSTAT=y
CONFIG_FEATURE_NETSTAT_WIDE=y
CONFIG_FEATURE_NETSTAT_PRG=y
CONFIG_NSLOOKUP=y
CONFIG_NTPD=y
CONFIG_FEATURE_NTPD_SERVER=y
CONFIG_FEATURE_NTPD_CONF=y
CONFIG_PING=y
CONFIG_PING6=y
CONFIG_FEATURE_FANCY_PING=y
CONFIG_PING4=y
CONFIG_PSCAN=y
CONFIG_ROUTE=y
CONFIG_SLATTACH=y
CONFIG_TELNET=y
CONFIG_FEATURE_TELNET_AUTOLOGIN=y
CONFIG_TELNETD=y
CONFIG_FEATURE_TELNETD_STANDALONE=y
CONFIG_TFTP=y
CONFIG_TFTPD=y
CONFIG_TRACEROUTE=y
CONFIG_TRACEROUTE6=y
CONFIG_TUNCTL=y
CONFIG_UDHCPC=y
CONFIG_UDHCPC_DEFAULT_SCRIPT="/usr/share/udhcpc/default.script"
CONFIG_UDHCPC_SLACK_FOR_BUGGY_SERVER=80
CONFIG_UDHCPC_EXTRA_OPTIONS=y
CONFIG_UDHCP_DEBUG=0
CONFIG_UDHCPD=y
CONFIG_FEATURE_UDHCP_RFC3397=y
CONFIG_DNSD=y
CONFIG_FTPD=y
CONFIG_FTPD_WRITE=y
CONFIG_FTPD_ACCEPT_BROKEN_LIST=y
CONFIG_HTTPD=y
CONFIG_FEATURE_HTTPD_RANGES=y
CONFIG_FEATURE_HTTPD_USE_SENDFILE=y
CONFIG_FEATURE_HTTPD_GZIP=y
CONFIG_FEATURE_HTTPD_BASIC_AUTH=y
CONFIG_FEATURE_HTTPD_AUTH_MD5=y
CONFIG_FEATURE_HTTPD_CONFIG_WITH_MIME_TYPES=y
CONFIG_FEATURE_HTTPD_CGI=y
CONFIG_FEATURE_HTTPD_CONFIG_WITH_SCRIPT_INTERPR=y
CONFIG_FEATURE_HTTPD_SETUID=y
CONFIG_FEATURE_HTTPD_ENCODE_URL_STR=y
CONFIG_FEATURE_HTTPD_ERROR_PAGES=y
CONFIG_INETD=y
CONFIG_FEATURE_INETD_SUPPORT_BUILTIN_ECHO=y
CONFIG_FEATURE_INETD_SUPPORT_BUILTIN_DISCARD=y
CONFIG_FEATURE_INETD_SUPPORT_BUILTIN_TIME=y
CONFIG_FEATURE_INETD_SUPPORT_BUILTIN_DAYTIME=y
CONFIG_FEATURE_INETD_SUPPORT_BUILTIN_CHARGEN=y
CONFIG_FEATURE_INETD_RPC=y

# Process utilities
CONFIG_FREE=y
CONFIG_KILL=y
CONFIG_KILLALL=y
CONFIG_PIDOF=y
CONFIG_PIDOF_SINGLE=y
CONFIG_PIDOF_OMIT=y
CONFIG_PMAP=y
CONFIG_PS=y
CONFIG_FEATURE_PS_WIDE=y
CONFIG_FEATURE_PS_TIME=y
CONFIG_FEATURE_PS_ADDITIONAL_COLUMNS=y
CONFIG_RENICE=y
CONFIG_TOP=y
CONFIG_FEATURE_TOP_CPU_USAGE_PERCENTAGE=y
CONFIG_FEATURE_TOP_CPU_GLOBAL_PERCENTS=y
CONFIG_FEATURE_TOP_SMP_CPU=y
CONFIG_FEATURE_TOP_DECIMALS=y
CONFIG_FEATURE_TOP_SMP_PROCESS=y
CONFIG_FEATURE_TOPMEM=y
CONFIG_UPTIME=y
CONFIG_VMSTAT=y
CONFIG_WATCH=y
CONFIG_WATCHDOG=y

# Editors
CONFIG_AWK=y
CONFIG_FEATURE_AWK_GNU_EXTENSIONS=y
CONFIG_CMP=y
CONFIG_DIFF=y
CONFIG_FEATURE_DIFF_LONG_OPTIONS=y
CONFIG_FEATURE_DIFF_DIR=y
CONFIG_ED=y
CONFIG_FEATURE_EDITING=y
CONFIG_FEATURE_EDITING_HISTORY=15
CONFIG_FEATURE_EDITING_SAVEHISTORY=y
CONFIG_FEATURE_EDITING_UNDO=y
CONFIG_FEATURE_EDITING_WINCH=y
CONFIG_FEATURE_EDITING_ASK_TERMINAL=y
CONFIG_FEATURE_EDITING_ASK_TERMINAL_AFTER=y
CONFIG_GREP=y
CONFIG_FEATURE_GREP_EGREP_ALIAS=y
CONFIG_FEATURE_GREP_FGREP_ALIAS=y
CONFIG_FEATURE_GREP_CONTEXT=y
CONFIG_LESS=y
CONFIG_FEATURE_LESS_MAXLINES=9999999
CONFIG_FEATURE_LESS_BRACKETS=y
CONFIG_FEATURE_LESS_FLAGS=y
CONFIG_FEATURE_LESS_MARKS=y
CONFIG_FEATURE_LESS_REGEXP=y
CONFIG_FEATURE_LESS_WINCH=y
CONFIG_NANO=y
CONFIG_FEATURE_NANO_COLOR=y
CONFIG_FEATURE_NANO_NANORC=y
CONFIG_FEATURE_NANO_MULTIBUFFER=y
CONFIG_FEATURE_NANO_INDICATOR=y
CONFIG_PATCH=y
CONFIG_SED=y
CONFIG_VI=y
CONFIG_FEATURE_VI_MAX_LEN=4096
CONFIG_FEATURE_VI_8BIT=y
CONFIG_FEATURE_VI_COLON=y
CONFIG_FEATURE_VI_YANKMARK=y
CONFIG_FEATURE_VI_SEARCH=y
CONFIG_FEATURE_VI_USE_SIGNALS=y
CONFIG_FEATURE_VI_DOT_CMD=y
CONFIG_FEATURE_VI_READONLY=y
CONFIG_FEATURE_VI_SETOPTS=y
CONFIG_FEATURE_VI_SET=y
CONFIG_FEATURE_VI_WIN_RESIZE=y
CONFIG_FEATURE_VI_OPTIMIZE_CURSOR=y
CONFIG_FEATURE_ALLOW_EXEC=y

# Archivers
CONFIG_BUNZIP2=y
CONFIG_BZIP2=y
CONFIG_CPIO=y
CONFIG_FEATURE_CPIO_O=y
CONFIG_FEATURE_CPIO_P=y
CONFIG_GUNZIP=y
CONFIG_GZIP=y
CONFIG_LZOP=y
CONFIG_LZOP_COMPRESS=y
CONFIG_TAR=y
CONFIG_FEATURE_TAR_CREATE=y
CONFIG_FEATURE_TAR_AUTODETECT=y
CONFIG_FEATURE_TAR_FROM=y
CONFIG_FEATURE_TAR_OLDGNU_COMPATIBILITY=y
CONFIG_FEATURE_TAR_OLDSUN_COMPATIBILITY=y
CONFIG_FEATURE_TAR_GNU_EXTENSIONS=y
CONFIG_FEATURE_TAR_LONG_OPTIONS=y
CONFIG_FEATURE_TAR_TO_COMMAND=y
CONFIG_UNLZMA=y
CONFIG_LZMA=y
CONFIG_UNXZ=y
CONFIG_XZ=y
CONFIG_UNZIP=y
CONFIG_ZIP=y
CONFIG_ZCAT=y
CONFIG_ZCMP=y
CONFIG_ZDIFF=y
CONFIG_ZGREP=y
CONFIG_ZMORE=y

# Login utilities
CONFIG_LAST=y
CONFIG_LOGIN=y
CONFIG_LOGNAME=y
CONFIG_PASSWD=y
CONFIG_FEATURE_PASSWD_WEAK_CHECK=y
CONFIG_SU=y
CONFIG_FEATURE_SU_SYSLOG=y
CONFIG_FEATURE_SU_CHECKS_SHELLS=y
CONFIG_SULOGIN=y

# E2fsprogs
CONFIG_CHATTR=y
CONFIG_FSCK_EXT4=y
CONFIG_LSATTR=y
CONFIG_MKFS_EXT4=y
CONFIG_TUNE2FS=y

# Modutils
CONFIG_DEPMOD=y
CONFIG_INSMOD=y
CONFIG_LSMOD=y
CONFIG_MODINFO=y
CONFIG_MODPROBE=y
CONFIG_FEATURE_MODPROBE_BLACKLIST=y
CONFIG_FEATURE_MODPROBE_INSTALL=y
CONFIG_FEATURE_MODPROBE_REMOVE=y
CONFIG_RMMOD=y

# Linux System Utilities
CONFIG_BLKDISCARD=y
CONFIG_BLKID=y
CONFIG_BLOCKDEV=y
CONFIG_DMESG=y
CONFIG_FDISK=y
CONFIG_FEATURE_FDISK_WRITABLE=y
CONFIG_FEATURE_FDISK_ADVANCED=y
CONFIG_FINDFS=y
CONFIG_FLOCK=y
CONFIG_FSCK=y
CONFIG_FSTRIM=y
CONFIG_GETOPT=y
CONFIG_HEXDUMP=y
CONFIG_HWCLOCK=y
CONFIG_IPCRM=y
CONFIG_IPCS=y
CONFIG_LOSETUP=y
CONFIG_LSPCI=y
CONFIG_LSUSB=y
CONFIG_MAKDEV=y
CONFIG_MKFS_EXT4=y
CONFIG_MKFS_MINIX=y
CONFIG_MKFS_VFAT=y
CONFIG_MKSWAP=y
CONFIG_MORE=y
CONFIG_MOUNT=y
CONFIG_FEATURE_MOUNT_FAKE=y
CONFIG_FEATURE_MOUNT_VERBOSE=y
CONFIG_FEATURE_MOUNT_HELPERS=y
CONFIG_FEATURE_MOUNT_LABEL=y
CONFIG_FEATURE_MOUNT_CIFS=y
CONFIG_FEATURE_MOUNT_FLAGS=y
CONFIG_FEATURE_MOUNT_FSTAB=y
CONFIG_MOUNTPOINT=y
CONFIG_MKTEMP=y
CONFIG_PIVOT_ROOT=y
CONFIG_POWEROFF=y
CONFIG_PRINTENV=y
CONFIG_RDATE=y
CONFIG_RDEV=y
CONFIG_READPROFILE=y
CONFIG_REBOOT=y
CONFIG_RENICE=y
CONFIG_RESET=y
CONFIG_RESIZE=y
CONFIG_RTCWAKE=y
CONFIG_SCRIPT=y
CONFIG_SCRIPTREPLAY=y
CONFIG_SETCONSOLE=y
CONFIG_SETSID=y
CONFIG_SETUIDGID=y
CONFIG_SWITCH_ROOT=y
CONFIG_SYSCTL=y
CONFIG_SYNC=y
CONFIG_SYSLOGD=y
CONFIG_FEATURE_ROTATE_LOGFILE=y
CONFIG_FEATURE_REMOTE_LOG=y
CONFIG_FEATURE_IPC_SYSLOG=y
CONFIG_FEATURE_IPC_SYSLOG_BUFFER_SIZE=16
CONFIG_FEATURE_KMSG_SYSLOG=y
CONFIG_TELINIT=y
CONFIG_ULIMIT=y
CONFIG_UMOUNT=y
CONFIG_FEATURE_UMOUNT_ALL=y
CONFIG_UNAME=y
CONFIG_UPDATE=y
CONFIG_UPTIME=y

# Common options
CONFIG_FEATURE_SEAMLESS_GZ=y
CONFIG_FEATURE_SEAMLESS_BZ2=y
CONFIG_FEATURE_SEAMLESS_LZMA=y
CONFIG_FEATURE_SEAMLESS_XZ=y
CONFIG_FEATURE_SEAMLESS_ZSTD=y
EOF
}

# Build BusyBox for target
build_busybox() {
    local target="$1"
    local arch="${target%-*}"
    local libc="${target##*-}"
    local work_dir="${BUILD_DIR}/work/busybox-${BUSYBOX_VERSION}"
    local build_dir="${BUILD_DIR}/build-busybox-${target}"
    local output_dir="${DIST_DIR}/${target}"
    local cross_compile=""
    
    # Load cross-env
    if [[ -f "${SCRIPT_DIR}/../cross-env.sh" ]]; then
        source "${SCRIPT_DIR}/../cross-env.sh"
    fi
    
    case "${target}" in
        aarch64-musl)
            cross_compile="${AARCH64_TARGET}-"
            ;;
        aarch64-glibc)
            cross_compile="aarch64-linux-gnu-"
            ;;
        riscv64-musl)
            cross_compile="${RISCV64_TARGET}-"
            ;;
        riscv64-glibc)
            cross_compile="riscv64-linux-gnu-"
            ;;
    esac
    
    log "Building BusyBox for ${target} (cross: ${cross_compile})"
    
    mkdir -p "${build_dir}" "${output_dir}"
    cd "${work_dir}"
    
    # Clean
    make CROSS_COMPILE="${cross_compile}" O="${build_dir}" distclean \
        2>&1 | tee "${LOG_DIR}/busybox-${target}-distclean.log"
    
    # Create config
    create_busybox_config "${target}"
    cp "${work_dir}/.config.${target}" "${build_dir}/.config"
    
    # Build
    make CROSS_COMPILE="${cross_compile}" O="${build_dir}" -j"${MAKE_JOBS}" \
        2>&1 | tee "${LOG_DIR}/busybox-${target}-build.log"
    
    # Install
    make CROSS_COMPILE="${cross_compile}" O="${build_dir}" \
        CONFIG_PREFIX="${output_dir}" install \
        2>&1 | tee "${LOG_DIR}/busybox-${target}-install.log"
    
    # Verify
    if [[ -x "${output_dir}/bin/busybox" ]]; then
        success "BusyBox for ${target} built successfully"
        "${cross_compile}strip" "${output_dir}/bin/busybox" 2>/dev/null || true
        ls -lh "${output_dir}/bin/busybox"
    else
        error "BusyBox build failed for ${target}"
        return 1
    fi
}

# Create initramfs with BusyBox
create_initramfs() {
    local target="$1"
    local arch="${target%-*}"
    local libc="${target##*-}"
    local busybox_dir="${DIST_DIR}/${target}"
    local initramfs_dir="${BUILD_DIR}/initramfs-${target}"
    local output_dir="${DIST_DIR}/${target}"
    
    log "Creating initramfs for ${target}"
    
    rm -rf "${initramfs_dir}"
    mkdir -p "${initramfs_dir}"/{bin,sbin,etc,proc,sys,dev,root,home,tmp,var,lib,lib64,usr/bin,usr/sbin,usr/lib,usr/lib64}
    
    # Copy BusyBox
    cp -a "${busybox_dir}"/* "${initramfs_dir}/"
    
    # Create init script
    cat > "${initramfs_dir}/init" <<'INITEOF'
#!/bin/busybox sh
# rustos initramfs init script

export PATH=/bin:/sbin:/usr/bin:/usr/sbin

# Mount essential filesystems
mount -t proc none /proc
mount -t sysfs none /sys
mount -t devtmpfs none /dev
mkdir -p /dev/pts
mount -t devpts none /dev/pts

# Set hostname
hostname rustos

# Start logging
exec 0</dev/console
exec 1>/dev/console
exec 2>/dev/console

echo "=== rustos initramfs ==="
echo "Arch: ARCH_PLACEHOLDER"
echo "Libc: LIBC_PLACEHOLDER"
echo ""

# Drop to shell
exec /bin/busybox sh
INITEOF
    
    sed -i "s/ARCH_PLACEHOLDER/${arch}/g" "${initramfs_dir}/init"
    sed -i "s/LIBC_PLACEHOLDER/${libc}/g" "${initramfs_dir}/init"
    chmod +x "${initramfs_dir}/init"
    
    # Create essential symlinks
    cd "${initramfs_dir}"
    for prog in $(./bin/busybox --list); do
        ln -sf busybox "bin/${prog}" 2>/dev/null || true
        ln -sf busybox "sbin/${prog}" 2>/dev/null || true
        ln -sf busybox "usr/bin/${prog}" 2>/dev/null || true
        ln -sf busybox "usr/sbin/${prog}" 2>/dev/null || true
    done
    
    # Create device nodes
    mknod -m 622 "${initramfs_dir}/dev/console" c 5 1 2>/dev/null || true
    mknod -m 666 "${initramfs_dir}/dev/null" c 1 3 2>/dev/null || true
    mknod -m 666 "${initramfs_dir}/dev/zero" c 1 5 2>/dev/null || true
    mknod -m 666 "${initramfs_dir}/dev/tty" c 5 0 2>/dev/null || true
    mknod -m 444 "${initramfs_dir}/dev/random" c 1 8 2>/dev/null || true
    mknod -m 444 "${initramfs_dir}/dev/urandom" c 1 9 2>/dev/null || true
    ln -sf /proc/self/fd "${initramfs_dir}/dev/fd" 2>/dev/null || true
    ln -sf /proc/self/fd/0 "${initramfs_dir}/dev/stdin" 2>/dev/null || true
    ln -sf /proc/self/fd/1 "${initramfs_dir}/dev/stdout" 2>/dev/null || true
    ln -sf /proc/self/fd/2 "${initramfs_dir}/dev/stderr" 2>/dev/null || true
    
    # Create initramfs
    cd "${initramfs_dir}"
    find . -print0 | cpio --null -ov --format=newc | gzip -9 > "${output_dir}/initramfs-${target}.cpio.gz"
    
    success "Initramfs for ${target} created: ${output_dir}/initramfs-${target}.cpio.gz"
    ls -lh "${output_dir}/initramfs-${target}.cpio.gz"
}

# Main
main() {
    install_deps
    download_busybox
    extract_busybox
    
    for target in "${TARGETS[@]}"; do
        build_busybox "${target}"
        create_initramfs "${target}"
    done
    
    success "BusyBox cross-compilation completed!"
    log "Binaries in: ${DIST_DIR}"
}

main "$@"