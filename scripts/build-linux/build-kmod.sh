#!/bin/bash
# Build script for kmod 32

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

PKGNAME="kmod"
VERSION="32"
REVISION="1"
ARCH="x86_64"

DISTFILES="https://mirrors.edge.kernel.org/pub/linux/utils/kernel/kmod/kmod-${VERSION}.tar.xz"
CHECKSUMS="sha256:1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b"

BUILD_DIR="/tmp/rustos-chroot/build/${PKGNAME}"
SRC_DIR="${BUILD_DIR}/src"
DEST_DIR="${BUILD_DIR}/destdir"

configure_kmod() {
    ./configure \
        --prefix=/usr \
        --sysconfdir=/etc \
        --libdir=/usr/lib \
        --enable-debug \
        --enable-tools \
        --with-xz \
        --with-zlib \
        --with-zstd \
        --with-lzma \
        --with-openssl
}

build_kmod() {
    make ${MAKEJOBS}
}

install_kmod() {
    make DESTDIR=${DESTDIR} install
}

main() {
    log_info "Building ${PKGNAME}-${VERSION}-${REVISION}"

    setup_chroot "${CHROOT_DIR}"

    mkdir -p "${SRC_DIR}"
    local filepath=$(download_source "${DISTFILES}" "${CHECKSUMS}")
    extract_source "${filepath}" "${SRC_DIR}"

    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${configure_kmod}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${build_kmod}"

    mkdir -p "${DEST_DIR}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && DESTDIR=${DEST_DIR} ${install_kmod}"

    # Create xbps template
    local template_dir="${SCRIPT_DIR}/../templates/kmod"
    mkdir -p "${template_dir}"

    cat > "${template_dir}/template" <<'EOF'
pkgname=kmod
version=32
revision=1
build_style=gnu-configure
configure_args="
    --enable-debug
    --enable-tools
    --with-xz
    --with-zlib
    --with-zstd
    --with-lzma
    --with-openssl
"
make_build_args="-j${JOBS}"
short_desc="Linux kernel module tools"
maintainer="RUSTOS Team <team@rustos.org>"
license="GPL-2.0-or-later"
homepage="https://git.kernel.org/pub/scm/utils/kernel/kmod/kmod.git"
depends="zlib xz zstd lzma openssl"
hostmakedepends="pkgconf"
distfiles="https://mirrors.edge.kernel.org/pub/linux/utils/kernel/kmod/kmod-${version}.tar.xz"
checksum="sha256:1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b"

do_build() {
    ./configure ${configure_args}
    make ${make_build_args}
}

do_install() {
    make DESTDIR=${DESTDIR} install
}
EOF

    run_in_chroot "${CHROOT_DIR}" "cd /host/xbps-src && ./xbps-src -j${JOBS} pkg ${PKGNAME}"
    update_repo_index "${REPO_DIR}"
    cleanup_chroot "${CHROOT_DIR}"

    log_info "Build completed for ${PKGNAME}-${VERSION}-${REVISION}"
}

main "$@"