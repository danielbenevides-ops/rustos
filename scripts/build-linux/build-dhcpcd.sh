#!/bin/bash
# Build script for dhcpcd 10.0.1

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

PKGNAME="dhcpcd"
VERSION="10.0.1"
REVISION="1"
ARCH="x86_64"

DISTFILES="https://roy.marples.name/downloads/dhcpcd/dhcpcd-${VERSION}.tar.xz"
CHECKSUMS="sha256:1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b"

BUILD_DIR="/tmp/rustos-chroot/build/${PKGNAME}"
SRC_DIR="${BUILD_DIR}/src"
DEST_DIR="${BUILD_DIR}/destdir"

configure_dhcpcd() {
    ./configure \
        --prefix=/usr \
        --sbindir=/usr/bin \
        --sysconfdir=/etc \
        --enable-ipv6 \
        --enable-dhcpv6 \
        --enable-ndisc \
        --enable-dhcpv4
}

build_dhcpcd() {
    make ${MAKEJOBS}
}

install_dhcpcd() {
    make install DESTDIR="${DESTDIR}"
}

main() {
    log_info "Building ${PKGNAME}-${VERSION}-${REVISION}"

    setup_chroot "${CHROOT_DIR}"

    mkdir -p "${SRC_DIR}"
    local filepath=$(download_source "${DISTFILES}" "${CHECKSUMS}")
    extract_source "${filepath}" "${SRC_DIR}"

    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${configure_dhcpcd}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${build_dhcpcd}"

    mkdir -p "${DEST_DIR}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && DESTDIR=${DEST_DIR} ${install_dhcpcd}"

    # Create xbps template
    local template_dir="${SCRIPT_DIR}/../templates/dhcpcd"
    mkdir -p "${template_dir}"

    cat > "${template_dir}/template" <<'EOF'
# Template file for 'dhcpcd'
pkgname=dhcpcd
version=10.0.1
revision=1
build_style=gnu-configure
short_desc="DHCP client daemon"
maintainer="RUSTOS Team <team@rustos.org>"
license="BSD-2-Clause"
homepage="https://roy.marples.name/projects/dhcpcd"
depends="libelf"
hostmakedepends="pkgconf"
configure_args="--enable-ipv6 --enable-dhcpv6 --enable-ndisc --enable-dhcpv4"
distfiles="https://roy.marples.name/downloads/dhcpcd/dhcpcd-${version}.tar.xz"

do_build() {
	make
}

do_install() {
	make install DESTDIR="${DESTDIR}"
}
EOF

    run_in_chroot "${CHROOT_DIR}" "cd /host/xbps-src && ./xbps-src -j${JOBS} pkg ${PKGNAME}"
    update_repo_index "${REPO_DIR}"
    cleanup_chroot "${CHROOT_DIR}"

    log_info "Build completed for ${PKGNAME}-${VERSION}-${REVISION}"
}

main "$@"