#!/bin/bash
# Build script for efibootmgr 18

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

PKGNAME="efibootmgr"
VERSION="18"
REVISION="1"
ARCH="x86_64"

DISTFILES="https://github.com/rhboot/efibootmgr/archive/refs/tags/${VERSION}.tar.gz"
CHECKSUMS="sha256:1a9d6c8f7c3b8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3"

BUILD_DIR="/tmp/rustos-chroot/build/${PKGNAME}"
SRC_DIR="${BUILD_DIR}/src"
DEST_DIR="${BUILD_DIR}/destdir"

build_efibootmgr() {
    make ${MAKEJOBS}
}

install_efibootmgr() {
    make install DESTDIR="${DESTDIR}" PREFIX=/usr
}

main() {
    log_info "Building ${PKGNAME}-${VERSION}-${REVISION}"

    setup_chroot "${CHROOT_DIR}"

    mkdir -p "${SRC_DIR}"
    local filepath=$(download_source "${DISTFILES}" "${CHECKSUMS}")
    extract_source "${filepath}" "${SRC_DIR}"

    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${build_efibootmgr}"

    mkdir -p "${DEST_DIR}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && DESTDIR=${DEST_DIR} ${install_efibootmgr}"

    # Create xbps template
    local template_dir="${SCRIPT_DIR}/../templates/efibootmgr"
    mkdir -p "${template_dir}"

    cat > "${template_dir}/template" <<'EOF'
# Template file for 'efibootmgr'
pkgname=efibootmgr
version=18
revision=1
build_style=make
short_desc="EFI boot manager"
maintainer="RUSTOS Team <team@rustos.org>"
license="GPL-2.0-or-later"
homepage="https://github.com/rhboot/efibootmgr"
distfiles="https://github.com/rhboot/efibootmgr/archive/refs/tags/${version}.tar.gz"
checksum="sha256:1a9d6c8f7c3b8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3"
depends="efivar pciutils zlib"
hostmakedepends="pkgconf"

do_build() {
	make
}

do_install() {
	make install DESTDIR="${DESTDIR}" PREFIX=/usr
}
EOF

    run_in_chroot "${CHROOT_DIR}" "cd /host/xbps-src && ./xbps-src -j${JOBS} pkg ${PKGNAME}"
    update_repo_index "${REPO_DIR}"
    cleanup_chroot "${CHROOT_DIR}"

    log_info "Build completed for ${PKGNAME}-${VERSION}-${REVISION}"
}

main "$@"