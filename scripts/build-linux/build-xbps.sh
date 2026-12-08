#!/bin/bash
# Build script for xbps 0.60.5

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

PKGNAME="xbps"
VERSION="0.60.5"
REVISION="1"
ARCH="x86_64"

DISTFILES="https://github.com/void-linux/xbps/archive/refs/tags/0.60.5.tar.gz"
CHECKSUMS="sha256:0c68f5d7b4c8e5a3d2b8f7e1c6d9a4e3f0b2c1d8e7f6a5b4c3d2e1f0a9b8c7d6"

BUILD_DIR="/tmp/rustos-chroot/build/${PKGNAME}"
SRC_DIR="${BUILD_DIR}/src"
DEST_DIR="${BUILD_DIR}/destdir"

configure_xbps() {
    meson setup build \
        --prefix=/usr \
        --libdir=lib \
        --sysconfdir=/etc \
        --localstatedir=/var \
        -Ddocs=false \
        -Dstatic=false
}

build_xbps() {
    meson compile -C build
}

install_xbps() {
    DESTDIR="${DESTDIR}" meson install -C build
}

main() {
    log_info "Building ${PKGNAME}-${VERSION}-${REVISION}"

    setup_chroot "${CHROOT_DIR}"

    mkdir -p "${SRC_DIR}"
    local filepath=$(download_source "${DISTFILES}" "${CHECKSUMS}")
    extract_source "${filepath}" "${SRC_DIR}"

    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${configure_xbps}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${build_xbps}"

    mkdir -p "${DEST_DIR}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && DESTDIR=${DEST_DIR} ${install_xbps}"

    # Create xbps template
    local template_dir="${SCRIPT_DIR}/../templates/xbps"
    mkdir -p "${template_dir}"

    cat > "${template_dir}/template" <<'EOF'
pkgname=xbps
version=0.60.5
revision=1
build_style=meson
short_desc="XBPS package manager"
maintainer="RUSTOS Team <team@rustos.org>"
license="BSD-2-Clause"
homepage="https://github.com/void-linux/xbps"
depends="libarchive openssl"
hostmakedepends="meson pkgconf"
distfiles="https://github.com/void-linux/xbps/archive/refs/tags/0.60.5.tar.gz"
checksum="sha256:0c68f5d7b4c8e5a3d2b8f7e1c6d9a4e3f0b2c1d8e7f6a5b4c3d2e1f0a9b8c7d6"

do_build() {
    meson_build
}

do_install() {
    meson_install
}
EOF

    run_in_chroot "${CHROOT_DIR}" "cd /host/xbps-src && ./xbps-src -j${JOBS} pkg ${PKGNAME}"
    update_repo_index "${REPO_DIR}"
    cleanup_chroot "${CHROOT_DIR}"

    log_info "Build completed for ${PKGNAME}-${VERSION}-${REVISION}"
}

main "$@"