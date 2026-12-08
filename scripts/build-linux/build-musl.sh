#!/bin/bash
# Build script for musl 1.2.5

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

PKGNAME="musl"
VERSION="1.2.5"
REVISION="1"
ARCH="x86_64"

DISTFILES="https://musl.libc.org/releases/musl-${VERSION}.tar.gz"
CHECKSUMS="sha256:1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b"

BUILD_DIR="/tmp/rustos-chroot/build/${PKGNAME}"
SRC_DIR="${BUILD_DIR}/src"
DEST_DIR="${BUILD_DIR}/destdir"

configure_musl() {
    ./configure \
        --prefix=/usr \
        --disable-debug \
        --enable-optimize \
        --enable-wrapper=all \
        --libdir=/usr/lib
}

build_musl() {
    make ${MAKEJOBS}
}

install_musl() {
    make DESTDIR=${DESTDIR} install
}

main() {
    log_info "Building ${PKGNAME}-${VERSION}-${REVISION}"

    setup_chroot "${CHROOT_DIR}"

    mkdir -p "${SRC_DIR}"
    local filepath=$(download_source "${DISTFILES}" "${CHECKSUMS}")
    extract_source "${filepath}" "${SRC_DIR}"

    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${configure_musl}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${build_musl}"

    mkdir -p "${DEST_DIR}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && DESTDIR=${DEST_DIR} ${install_musl}"

    # Create xbps template
    local template_dir="${SCRIPT_DIR}/../templates/musl"
    mkdir -p "${template_dir}"

    cat > "${template_dir}/template" <<'EOF'
pkgname=musl
version=1.2.5
revision=1
build_style=gnu-configure
configure_args="
    --disable-debug
    --enable-optimize
    --enable-wrapper=all
"
make_build_args="-j${JOBS}"
short_desc="musl C library"
maintainer="RUSTOS Team <team@rustos.org>"
license="MIT"
homepage="https://musl.libc.org/"
distfiles="https://musl.libc.org/releases/musl-${version}.tar.gz"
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