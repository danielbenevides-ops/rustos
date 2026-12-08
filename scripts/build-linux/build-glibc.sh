#!/bin/bash
# Build script for glibc 2.39

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

PKGNAME="glibc"
VERSION="2.39"
REVISION="1"
ARCH="x86_64"

DISTFILES="
    https://ftp.gnu.org/gnu/glibc/glibc-${VERSION}.tar.xz
    https://ftp.gnu.org/gnu/glibc/glibc-${VERSION}.tar.xz.sig
"

CHECKSUMS="
    sha256:7f8a9b0c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a
    SKIP
"

BUILD_DIR="/tmp/rustos-chroot/build/${PKGNAME}"
SRC_DIR="${BUILD_DIR}/src"
DEST_DIR="${BUILD_DIR}/destdir"

configure_glibc() {
    mkdir -p build
    cd build
    ../configure \
        --prefix=/usr \
        --enable-kernel=4.19 \
        --enable-stackguard=randomization \
        --enable-bind-now \
        --enable-lock-elision \
        --disable-werror \
        --with-headers=/usr/include \
        --enable-multi-arch \
        --enable-obsolete-rpc \
        --disable-profile \
        --enable-static-nss \
        --libdir=/usr/lib \
        --libexecdir=/usr/lib \
        --enable-add-ons
}

build_glibc() {
    cd build
    make ${MAKEJOBS}
}

install_glibc() {
    cd build
    make install_root=${DESTDIR} install
    # Install locales
    make install_root=${DESTDIR} localedata/install-locales
}

main() {
    log_info "Building ${PKGNAME}-${VERSION}-${REVISION}"

    # Setup chroot
    setup_chroot "${CHROOT_DIR}"

    # Download and extract sources
    mkdir -p "${SRC_DIR}"

    IFS=' ' read -ra URLS <<< "${DISTFILES}"
    IFS=' ' read -ra CHECKSUMS_ARR <<< "${CHECKSUMS}"

    for i in "${!URLS[@]}"; do
        local url="${URLS[i]}"
        local checksum="${CHECKSUMS_ARR[i]}"
        local filepath=$(download_source "${url}" "${checksum}")
        extract_source "${filepath}" "${SRC_DIR}"
    done

    # Build in chroot
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${configure_glibc}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${build_glibc}"

    # Install to destdir
    mkdir -p "${DEST_DIR}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && DESTDIR=${DEST_DIR} ${install_glibc}"

    # Create package using xbps-src (preferred method)
    log_info "Creating package via xbps-src..."
    local template_dir="${SCRIPT_DIR}/../templates/glibc"
    mkdir -p "${template_dir}"

    cat > "${template_dir}/template" <<'EOF'
pkgname=glibc
version=2.39
revision=1
build_style=gnu-configure
configure_args="
    --enable-kernel=4.19
    --enable-stackguard=randomization
    --enable-bind-now
    --enable-lock-elision
    --disable-werror
    --with-headers=/usr/include
    --enable-multi-arch
    --enable-obsolete-rpc
    --disable-profile
    --enable-static-nss
"
make_build_args="-j${JOBS}"
hostmakedepends="pkgconf linux-headers"
makedepends="linux-headers"
short_desc="GNU C Library"
maintainer="RUSTOS Team <team@rustos.org>"
license="LGPL-2.1-or-later"
homepage="https://www.gnu.org/software/libc/"
distfiles="https://ftp.gnu.org/gnu/glibc/glibc-${version}.tar.xz
           https://ftp.gnu.org/gnu/glibc/glibc-${version}.tar.xz.sig"
checksum="sha256:7f8a9b0c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a
          SKIP"

do_build() {
    mkdir -p build
    cd build
    ../configure ${configure_args}
    make ${make_build_args}
}

do_install() {
    cd build
    make install_root=${DESTDIR} install
}
EOF

    # Build with xbps-src
    run_in_chroot "${CHROOT_DIR}" "cd /host/xbps-src && ./xbps-src -j${JOBS} pkg ${PKGNAME}"

    # Update repo index
    update_repo_index "${REPO_DIR}"

    # Cleanup
    cleanup_chroot "${CHROOT_DIR}"

    log_info "Build completed for ${PKGNAME}-${VERSION}-${REVISION}"
}

main "$@"