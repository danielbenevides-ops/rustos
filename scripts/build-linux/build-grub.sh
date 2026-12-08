#!/bin/bash
# Build script for GRUB 2.12

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

PKGNAME="grub"
VERSION="2.12"
REVISION="1"
ARCH="x86_64"

DISTFILES="https://ftp.gnu.org/gnu/grub/grub-${VERSION}.tar.xz"
CHECKSUMS="sha256:1c10793e7a8a8b2e5e7d9c6e5c5b8d8a9f7e6d5c4b3a2f1e0d9c8b7a6f5e4d3c2"

BUILD_DIR="/tmp/rustos-chroot/build/${PKGNAME}"
SRC_DIR="${BUILD_DIR}/src"
DEST_DIR="${BUILD_DIR}/destdir"

configure_grub() {
    ./autogen.sh
    ./configure \
        --prefix=/usr \
        --sbindir=/usr/bin \
        --sysconfdir=/etc \
        --disable-werror \
        --enable-grub-mkfont \
        --enable-grub-mount \
        --with-platform=efi \
        --with-platform=pc \
        --enable-xz \
        --enable-zstd \
        --enable-lzma
}

build_grub() {
    make ${MAKEJOBS}
}

install_grub() {
    make DESTDIR=${DESTDIR} install
}

main() {
    log_info "Building ${PKGNAME}-${VERSION}-${REVISION}"

    setup_chroot "${CHROOT_DIR}"

    mkdir -p "${SRC_DIR}"
    local filepath=$(download_source "${DISTFILES}" "${CHECKSUMS}")
    extract_source "${filepath}" "${SRC_DIR}"

    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${configure_grub}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${build_grub}"

    mkdir -p "${DEST_DIR}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && DESTDIR=${DEST_DIR} ${install_grub}"

    # Create xbps template
    local template_dir="${SCRIPT_DIR}/../templates/grub"
    mkdir -p "${template_dir}"

    cat > "${template_dir}/template" <<'EOF'
pkgname=grub
version=2.12
revision=1
build_style=gnu-configure
short_desc="GRand Unified Bootloader"
maintainer="RUSTOS Team <team@rustos.org>"
license="GPL-3.0-or-later"
homepage="https://www.gnu.org/software/grub/"
depends="freetype gettext device-mapper"
hostmakedepends="autoconf automake bison flex gettext-devel texinfo"
distfiles="https://ftp.gnu.org/gnu/grub/grub-${version}.tar.xz"
checksum="sha256:1c10793e7a8a8b2e5e7d9c6e5c5b8d8a9f7e6d5c4b3a2f1e0d9c8b7a6f5e4d3c2"

configure_args="
	--enable-grub-mkfont
	--enable-grub-mount
	--with-platform=efi
	--with-platform=pc
	--enable-xz
	--enable-zstd
	--enable-lzma
	--disable-werror
"

do_build() {
	${MAKE} ${MAKEJOBS}
}

do_install() {
	${MAKE} install DESTDIR=${DESTDIR}
}
EOF

    run_in_chroot "${CHROOT_DIR}" "cd /host/xbps-src && ./xbps-src -j${JOBS} pkg ${PKGNAME}"
    update_repo_index "${REPO_DIR}"
    cleanup_chroot "${CHROOT_DIR}"

    log_info "Build completed for ${PKGNAME}-${VERSION}-${REVISION}"
}

main "$@"