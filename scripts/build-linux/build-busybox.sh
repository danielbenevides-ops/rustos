#!/bin/bash
# Build script for busybox 1.36.1

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

PKGNAME="busybox"
VERSION="1.36.1"
REVISION="1"
ARCH="x86_64"

DISTFILES="https://busybox.net/downloads/busybox-${VERSION}.tar.bz2"
CHECKSUMS="sha256:4a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b"

BUILD_DIR="/tmp/rustos-chroot/build/${PKGNAME}"
SRC_DIR="${BUILD_DIR}/src"
DEST_DIR="${BUILD_DIR}/destdir"

configure_busybox() {
    make defconfig
    # Enable common utilities
    sed -i 's/# CONFIG_INETD is not set/CONFIG_INETD=y/' .config
    sed -i 's/# CONFIG_TELNETD is not set/CONFIG_TELNETD=y/' .config
    sed -i 's/# CONFIG_HTTPD is not set/CONFIG_HTTPD=y/' .config
    sed -i 's/# CONFIG_UDHCPD is not set/CONFIG_UDHCPD=y/' .config
    sed -i 's/# CONFIG_NTPD is not set/CONFIG_NTPD=y/' .config
    sed -i 's/# CONFIG_UDHCP_DEBUG is not set/CONFIG_UDHCP_DEBUG=y/' .config
    # Enable static build
    sed -i 's/# CONFIG_STATIC is not set/CONFIG_STATIC=y/' .config
}

build_busybox() {
    make ${MAKEJOBS}
}

install_busybox() {
    make CONFIG_PREFIX=${DESTDIR} install
    # Create symlinks for common commands
    for cmd in sh ls cp mv rm mkdir rmdir cat echo grep sed awk find tar gzip gunzip vi less more head tail wc sort uniq cut tr tee; do
        ln -sf busybox ${DESTDIR}/usr/bin/${cmd}
    done
    # Also create /bin symlinks
    mkdir -p ${DESTDIR}/bin
    for cmd in sh ls cp mv rm mkdir rmdir cat echo; do
        ln -sf /usr/bin/busybox ${DESTDIR}/bin/${cmd}
    done
}

main() {
    log_info "Building ${PKGNAME}-${VERSION}-${REVISION}"

    setup_chroot "${CHROOT_DIR}"

    mkdir -p "${SRC_DIR}"
    local filepath=$(download_source "${DISTFILES}" "${CHECKSUMS}")
    extract_source "${filepath}" "${SRC_DIR}"

    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${configure_busybox}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${build_busybox}"

    mkdir -p "${DEST_DIR}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && DESTDIR=${DEST_DIR} ${install_busybox}"

    # Create xbps template
    local template_dir="${SCRIPT_DIR}/../templates/busybox"
    mkdir -p "${template_dir}"

    cat > "${template_dir}/template" <<'EOF'
pkgname=busybox
version=1.36.1
revision=1
build_style=configure
configure_script=./configure
configure_args="
    --enable-static
    --disable-pam
    --disable-selinux
"
make_build_args="-j${JOBS}"
short_desc="The Swiss Army Knife of Embedded Linux"
maintainer="RUSTOS Team <team@rustos.org>"
license="GPL-2.0-only"
homepage="https://busybox.net/"
distfiles="https://busybox.net/downloads/busybox-${version}.tar.bz2"
checksum="sha256:4a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b"

do_configure() {
    make defconfig
    sed -i 's/# CONFIG_INETD is not set/CONFIG_INETD=y/' .config
    sed -i 's/# CONFIG_TELNETD is not set/CONFIG_TELNETD=y/' .config
    sed -i 's/# CONFIG_HTTPD is not set/CONFIG_HTTPD=y/' .config
    sed -i 's/# CONFIG_UDHCPD is not set/CONFIG_UDHCPD=y/' .config
}

do_build() {
    make ${make_build_args}
}

do_install() {
    make CONFIG_PREFIX=${DESTDIR} install
    for cmd in sh ls cp mv rm mkdir rmdir cat echo grep sed awk find tar gzip gunzip; do
        ln -sf busybox ${DESTDIR}/usr/bin/${cmd}
    done
}
EOF

    run_in_chroot "${CHROOT_DIR}" "cd /host/xbps-src && ./xbps-src -j${JOBS} pkg ${PKGNAME}"
    update_repo_index "${REPO_DIR}"
    cleanup_chroot "${CHROOT_DIR}"

    log_info "Build completed for ${PKGNAME}-${VERSION}-${REVISION}"
}

main "$@"