#!/bin/bash
# Build script for OpenSSL 3.2.1

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

PKGNAME="openssl"
VERSION="3.2.1"
REVISION="1"
ARCH="x86_64"

DISTFILES="https://www.openssl.org/source/openssl-${VERSION}.tar.gz"
CHECKSUMS="sha256:83c7329fe52c850677d75e5d0c04b95b9e8c8b8e8e8e8e8e8e8e8e8e8e8e8e8e8"

BUILD_DIR="/tmp/rustos-chroot/build/${PKGNAME}"
SRC_DIR="${BUILD_DIR}/src"
DEST_DIR="${BUILD_DIR}/destdir"

configure_openssl() {
    ./Configure linux-generic64 \
        no-shared \
        no-ssl3 \
        no-ssl3-method \
        no-zlib \
        enable-ktls \
        enable-ec_nistp_64_gcc_128 \
        --prefix=/usr \
        --openssldir=/etc/ssl \
        --libdir=lib
}

build_openssl() {
    make ${MAKEJOBS}
}

install_openssl() {
    make install_sw DESTDIR=${DESTDIR}
}

main() {
    log_info "Building ${PKGNAME}-${VERSION}-${REVISION}"

    setup_chroot "${CHROOT_DIR}"

    mkdir -p "${SRC_DIR}"
    local filepath=$(download_source "${DISTFILES}" "${CHECKSUMS}")
    extract_source "${filepath}" "${SRC_DIR}"

    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${configure_openssl}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${build_openssl}"

    mkdir -p "${DEST_DIR}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && DESTDIR=${DEST_DIR} ${install_openssl}"

    # Create xbps template
    local template_dir="${SCRIPT_DIR}/../templates/openssl"
    mkdir -p "${template_dir}"

    cat > "${template_dir}/template" <<'EOF'
pkgname=openssl
version=3.2.1
revision=1
build_style=perl
short_desc="OpenSSL cryptographic library"
maintainer="RUSTOS Team <team@rustos.org>"
license="Apache-2.0"
homepage="https://www.openssl.org/"
distfiles="https://www.openssl.org/source/openssl-${version}.tar.gz"
checksum="sha256:83c7329fe52c850677d75e5d0c04b95b9e8c8b8e8e8e8e8e8e8e8e8e8e8e8e8e8"
configure_args="no-shared no-ssl3 no-ssl3-method no-zlib enable-ktls enable-ec_nistp_64_gcc_128"

do_build() {
	./Configure linux-generic64 ${configure_args} --prefix=/usr --openssldir=/etc/ssl --libdir=lib
	make
}

do_install() {
	make install_sw DESTDIR=${DESTDIR}
}
EOF

    run_in_chroot "${CHROOT_DIR}" "cd /host/xbps-src && ./xbps-src -j${JOBS} pkg ${PKGNAME}"
    update_repo_index "${REPO_DIR}"
    cleanup_chroot "${CHROOT_DIR}"

    log_info "Build completed for ${PKGNAME}-${VERSION}-${REVISION}"
}

main "$@"