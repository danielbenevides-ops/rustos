#!/bin/bash
# Build script for runit 2.2.0

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

PKGNAME="runit"
VERSION="2.2.0"
REVISION="1"
ARCH="x86_64"

DISTFILES="http://smarden.org/runit/runit-${VERSION}.tar.gz"
CHECKSUMS="sha256:6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5f6a7b"

BUILD_DIR="/tmp/rustos-chroot/build/${PKGNAME}"
SRC_DIR="${BUILD_DIR}/src"
DEST_DIR="${BUILD_DIR}/destdir"

build_runit() {
    make ${MAKEJOBS}
}

install_runit() {
    # Install binaries
    for bin in runsv runsvdir runsvchdir sv svlogd chpst; do
        install -D -m 755 ${bin} ${DESTDIR}/usr/bin/${bin}
    done
    install -D -m 755 utmpset ${DESTDIR}/usr/bin/utmpset

    # Install man pages
    install -d -m 755 ${DESTDIR}/usr/share/man/man8
    for man in *.8; do
        install -m 644 ${man} ${DESTDIR}/usr/share/man/man8/
    done

    # Create /etc/runit/1 and /etc/runit/2 (runit stages)
    install -d -m 755 ${DESTDIR}/etc/runit
    cat > ${DESTDIR}/etc/runit/1 << 'EOF'
#!/bin/sh
# Stage 1: System initialization
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
runsvdir -P /etc/runit/runsvdir/default &
EOF
    chmod +x ${DESTDIR}/etc/runit/1

    cat > ${DESTDIR}/etc/runit/2 << 'EOF'
#!/bin/sh
# Stage 2: Run services
exec runsvdir -P /etc/runit/runsvdir/default
EOF
    chmod +x ${DESTDIR}/etc/runit/2

    # Create default service directory
    install -d -m 755 ${DESTDIR}/etc/runit/runsvdir/default
}

main() {
    log_info "Building ${PKGNAME}-${VERSION}-${REVISION}"

    setup_chroot "${CHROOT_DIR}"

    mkdir -p "${SRC_DIR}"
    local filepath=$(download_source "${DISTFILES}" "${CHECKSUMS}")
    extract_source "${filepath}" "${SRC_DIR}"

    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && ${build_runit}"

    mkdir -p "${DEST_DIR}"
    run_in_chroot "${CHROOT_DIR}" "cd ${SRC_DIR} && DESTDIR=${DEST_DIR} ${install_runit}"

    # Create xbps template
    local template_dir="${SCRIPT_DIR}/../templates/runit"
    mkdir -p "${template_dir}"

    cat > "${template_dir}/template" <<'EOF'
pkgname=runit
version=2.2.0
revision=1
build_style=make
make_build_args="-j${JOBS}"
short_desc="UNIX init scheme with service supervision"
maintainer="RUSTOS Team <team@rustos.org>"
license="BSD-3-Clause"
homepage="http://smarden.org/runit/"
distfiles="http://smarden.org/runit/runit-${version}.tar.gz"
checksum="sha256:6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5f6a7b"

do_build() {
    make ${make_build_args}
}

do_install() {
    # Install binaries
    for bin in runsv runsvdir runsvchdir sv svlogd chpst; do
        install -D -m 755 ${bin} ${DESTDIR}/usr/bin/${bin}
    done
    install -D -m 755 utmpset ${DESTDIR}/usr/bin/utmpset

    # Install man pages
    install -d -m 755 ${DESTDIR}/usr/share/man/man8
    for man in *.8; do
        install -m 644 ${man} ${DESTDIR}/usr/share/man/man8/
    done

    # Create /etc/runit/1 and /etc/runit/2 (runit stages)
    install -d -m 755 ${DESTDIR}/etc/runit
    cat > ${DESTDIR}/etc/runit/1 << 'EOF'
#!/bin/sh
# Stage 1: System initialization
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
runsvdir -P /etc/runit/runsvdir/default &
EOF
    chmod +x ${DESTDIR}/etc/runit/1

    cat > ${DESTDIR}/etc/runit/2 << 'EOF'
#!/bin/sh
# Stage 2: Run services
exec runsvdir -P /etc/runit/runsvdir/default
EOF
    chmod +x ${DESTDIR}/etc/runit/2

    # Create default service directory
    install -d -m 755 ${DESTDIR}/etc/runit/runsvdir/default
}
EOF

    run_in_chroot "${CHROOT_DIR}" "cd /host/xbps-src && ./xbps-src -j${JOBS} pkg ${PKGNAME}"
    update_repo_index "${REPO_DIR}"
    cleanup_chroot "${CHROOT_DIR}"

    log_info "Build completed for ${PKGNAME}-${VERSION}-${REVISION}"
}

main "$@"