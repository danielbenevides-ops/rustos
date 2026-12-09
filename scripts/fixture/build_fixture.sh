#!/bin/bash
set -euo pipefail

REPO_DIR="/mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current"
BUILD_DIR="/tmp/xbps-fixture-build"
MASTERDIR="${BUILD_DIR}/masterdir"
PKGDESTDIR="${BUILD_DIR}/packages"
TEMPLATES_DIR="${BUILD_DIR}/templates"

PACKAGES=(
    "base-files"
    "base-system"
    "linux"
    "linux-firmware"
    "glibc"
    "musl"
    "busybox"
    "runit"
    "runit-void"
    "xbps"
    "grub"
    "efibootmgr"
    "dhcpcd"
    "udevd"
    "kmod"
    "openssl"
    "initramfs"
)

ARCH="x86_64"

log_info() { echo -e "\033[0;32m[INFO]\033[0m $*"; }
log_warn() { echo -e "\033[1;33m[WARN]\033[0m $*"; }
log_error() { echo -e "\033[0;31m[ERROR]\033[0m $*"; }

cleanup() { log_info "Cleaning up build directory..."; rm -rf "${BUILD_DIR}"; }

setup_dirs() {
    log_info "Setting up build directories..."
    mkdir -p "${MASTERDIR}" "${PKGDESTDIR}" "${TEMPLATES_DIR}" "${REPO_DIR}"
}

create_template() {
    local pkg=$1 ver=$2 rev=$3 style=$4 desc=$5 license=$6 homepage=$7 depends=${8:-} hostmakedepends=${9:-} makedepends=${10:-} options=${11:-}
    mkdir -p "${TEMPLATES_DIR}/${pkg}"
    {
        echo "pkgname=${pkg}"
        echo "version=${ver}"
        echo "revision=${rev}"
        echo "build_style=${style}"
        echo "short_desc=\"${desc}\""
        echo "maintainer=\"Fixture Builder <fixture@rustos.local>\""
        echo "license=\"${license}\""
        echo "homepage=\"${homepage}\""
        echo "archs=\"x86_64\""
        echo "options=\"${options}\""
        [[ -n "${depends}" ]] && echo "depends=\"${depends}\""
        [[ -n "${hostmakedepends}" ]] && echo "hostmakedepends=\"${hostmakedepends}\""
        [[ -n "${makedepends}" ]] && echo "makedepends=\"${makedepends}\""
        true
    } > "${TEMPLATES_DIR}/${pkg}/template"
}

create_all_templates() {
    log_info "Creating package templates..."
    log_info "  base-files..."
    create_template base-files 3.0.14 1 meta "Base filesystem hierarchy and essential files" "custom:public-domain" "https://github.com/void-linux/void-packages" "" "" "" "emptydirs"
    log_info "  base-system..."
    create_template base-system 1.0 1 meta "Base system metapackage" "custom:meta" "https://github.com/void-linux/void-packages" "base-files glibc musl busybox runit runit-void xbps linux linux-firmware grub efibootmgr dhcpcd udevd kmod openssl initramfs" "" "" "emptydirs"
    log_info "  linux..."
    create_template linux 6.6.52 1 meta "Linux kernel meta package" "GPL-2.0-only" "https://kernel.org" "linux-firmware kmod" "" "" "emptydirs"
    log_info "  linux-firmware..."
    create_template linux-firmware 20240409 1 meta "Linux firmware files" "custom:linux-firmware" "https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git" "" "" "" "emptydirs"
    log_info "  glibc..."
    create_template glibc 2.39 1 gnu-configure "GNU C Library" "LGPL-2.1-or-later" "https://www.gnu.org/software/libc/" "" "gawk python3" "linux-headers" "!check"
    log_info "  musl..."
    create_template musl 1.2.5 1 gnu-configure "Lightweight C standard library" "MIT" "https://musl.libc.org/" "" "" "" "!check"
    log_info "  busybox..."
    create_template busybox 1.36.1 1 makefile "Tiny versions of many common UNIX utilities" "GPL-2.0-only" "https://busybox.net/" "" "" "ncurses" "!check"
    log_info "  runit..."
    create_template runit 2.1.2 1 makefile "UNIX process supervision toolkit" "BSD-3-Clause" "http://smarden.org/runit/" "" "" "" "!check"
    log_info "  runit-void..."
    create_template runit-void 20231215 1 meta "Void Linux runit service definitions" "custom:public-domain" "https://github.com/void-linux/void-packages" "runit" "" "" "emptydirs"
    log_info "  xbps..."
    create_template xbps 0.60.7 1 meson "X Binary Package System" "BSD-2-Clause" "https://github.com/void-linux/xbps" "" "meson pkg-config" "libarchive-devel zlib-devel openssl-devel libcurl-devel" "!check"
    log_info "  grub..."
    create_template grub 2.12 1 gnu-configure "GRand Unified Bootloader" "GPL-3.0-or-later" "https://www.gnu.org/software/grub/" "" "autoconf automake bison flex gettext texinfo" "freetype-devel fuse-devel gettext-devel device-mapper-devel libuuid-devel" "!check"
    log_info "  efibootmgr..."
    create_template efibootmgr 18 1 makefile "EFI boot manager utility" "GPL-2.0-or-later" "https://github.com/rhboot/efibootmgr" "" "" "efivar-devel" "!check"
    log_info "  dhcpcd..."
    create_template dhcpcd 10.0.1 1 gnu-configure "DHCP client daemon" "BSD-2-Clause" "https://roy.marples.name/projects/dhcpcd/" "" "" "" "!check"
    log_info "  udevd..."
    create_template udevd 3.2.14 1 meson "eudev - standalone udev daemon" "GPL-2.0-or-later LGPL-2.1-or-later" "https://github.com/eudev-project/eudev" "" "meson pkg-config gperf" "libkmod-devel libcap-devel" "!check"
    log_info "  kmod..."
    create_template kmod 32 1 meson "Linux kernel module tools" "GPL-2.0-or-later LGPL-2.1-or-later" "https://github.com/kmod-project/kmod" "" "meson pkg-config" "zlib-devel zstd-devel xz-devel openssl-devel" "!check"
    log_info "  openssl..."
    create_template openssl 3.3.1 1 configure "OpenSSL cryptographic library" "Apache-2.0" "https://www.openssl.org/" "" "" "" "!check"
    log_info "  initramfs..."
    create_template initramfs 1.0 1 meta "Initramfs tools and scripts" "GPL-2.0-or-later" "https://github.com/void-linux/void-packages" "kmod busybox" "" "" "emptydirs"
    log_info "All templates created"
}

build_package() {
    local pkgname=$1
    local template_dir="${TEMPLATES_DIR}/${pkgname}"

    log_info "Building ${pkgname}..."
    source "${template_dir}/template"

    local pkgdir="${MASTERDIR}/${pkgname}-${version}_${revision}"
    mkdir -p "${pkgdir}"

    if [[ "${build_style}" == "meta" ]]; then
        mkdir -p "${pkgdir}/usr/share/xbps.d"
        echo "# ${pkgname} meta package" > "${pkgdir}/usr/share/xbps.d/${pkgname}.conf"
    else
        mkdir -p "${pkgdir}/usr/bin" "${pkgdir}/usr/lib" "${pkgdir}/usr/include" "${pkgdir}/etc"
        cat > "${pkgdir}/usr/bin/${pkgname}" << BINEOF
#!/bin/sh
echo "${pkgname} ${version}-${revision}"
BINEOF
        chmod +x "${pkgdir}/usr/bin/${pkgname}"
    fi

    {
        echo '<?xml version="1.0" encoding="UTF-8"?>'
        echo '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">'
        echo '<plist version="1.0">'
        echo '<dict>'
        echo "    <key>pkgname</key>"
        echo "    <string>${pkgname}</string>"
        echo "    <key>version</key>"
        echo "    <string>${version}</string>"
        echo "    <key>revision</key>"
        echo "    <string>${revision}</string>"
        echo "    <key>architecture</key>"
        echo "    <string>${ARCH}</string>"
        echo "    <key>short_desc</key>"
        echo "    <string>${short_desc}</string>"
        echo "    <key>maintainer</key>"
        echo "    <string>${maintainer}</string>"
        echo "    <key>license</key>"
        echo "    <string>${license}</string>"
        echo "    <key>homepage</key>"
        echo "    <string>${homepage}</string>"
        echo "    <key>build_date</key>"
        echo "    <string>$(date -u +%s)</string>"
        echo "    <key>build_options</key>"
        echo "    <string>${options:-}</string>"
    } > "${pkgdir}/props.plist"

    if [[ -n "${depends:-}" ]]; then
        {
            echo "    <key>run_depends</key>"
            echo "    <array>"
            for dep in ${depends}; do
                echo "        <string>${dep}</string>"
            done
            echo "    </array>"
        } >> "${pkgdir}/props.plist"
    fi

    if [[ -n "${hostmakedepends:-}" ]]; then
        {
            echo "    <key>host_build_depends</key>"
            echo "    <array>"
            for dep in ${hostmakedepends}; do
                echo "        <string>${dep}</string>"
            done
            echo "    </array>"
        } >> "${pkgdir}/props.plist"
    fi

    if [[ -n "${makedepends:-}" ]]; then
        {
            echo "    <key>build_depends</key>"
            echo "    <array>"
            for dep in ${makedepends}; do
                echo "        <string>${dep}</string>"
            done
            echo "    </array>"
        } >> "${pkgdir}/props.plist"
    fi

    local sz=$(du -sb "${pkgdir}" | cut -f1)
    {
        echo "    <key>filename</key>"
        echo "    <string>${pkgname}-${version}_${revision}.xbps</string>"
        echo "    <key>size_pkg</key>"
        echo "    <integer>${sz}</integer>"
        echo "    <key>size_install</key>"
        echo "    <integer>${sz}</integer>"
        echo '</dict>'
        echo '</plist>'
    } >> "${pkgdir}/props.plist"

    local outfile="${PKGDESTDIR}/${pkgname}-${version}_${revision}.xbps"
    # xbps-create outputs to current directory with architecture suffix
    # Change to PKGDESTDIR, create package, then move
    local old_pwd=$(pwd)
    cd "${PKGDESTDIR}"
    xbps-create -A "${ARCH}" -n "${pkgname}-${version}_${revision}" -s "${short_desc}" \
        -l "${license}" -H "${homepage}" -m "${maintainer}" \
        --build-options "${options:-}" \
        -D "${depends:-}" \
        "${pkgdir}" 2>/dev/null
    # Find the created package (has arch suffix)
    local created_pkg=$(ls -1 ${pkgname}-${version}_${revision}.*.xbps 2>/dev/null | head -1)
    if [[ -n "${created_pkg}" && -f "${created_pkg}" ]]; then
        mv "${created_pkg}" "${outfile}"
    fi
    cd "${old_pwd}"
    zstd --rm -f "${outfile}" -o "${outfile}.zst"
    log_info "Built ${pkgname}-${version}_${revision}.xbps.zst"
}

build_all_packages() {
    log_info "Building all packages..."
    for pkg in "${PACKAGES[@]}"; do
        build_package "${pkg}"
    done
    log_info "All packages built"
}

create_repo_metadata() {
    log_info "Creating repository metadata..."
    cd "${PKGDESTDIR}"
    xbps-rindex -a *.xbps.zst
    # Check for modern xbps repository format
    if [[ -f "x86_64-repodata" ]]; then
        log_info "Created x86_64-repodata (modern binary format)"
    fi
    # Also check for legacy plist files
    for idx in index.plist stage.plist index-meta.plist; do
        [[ -f "${idx}" ]] && log_info "Created ${idx}" || log_warn "${idx} not found (using modern format)"
    done
    log_info "Repository metadata created"
}

copy_to_repo() {
    log_info "Copying packages and metadata to repository..."
    # Clean old packages first
    rm -f "${REPO_DIR}"/*.xbps "${REPO_DIR}"/*.xbps.zst "${REPO_DIR}"/x86_64-repodata* "${REPO_DIR}"/index.plist "${REPO_DIR}"/stage.plist "${REPO_DIR}"/index-meta.plist 2>/dev/null || true
    cp "${PKGDESTDIR}"/*.xbps.zst "${REPO_DIR}/"
    # Copy modern repository metadata
    [[ -f "${PKGDESTDIR}/x86_64-repodata" ]] && cp "${PKGDESTDIR}/x86_64-repodata" "${REPO_DIR}/"
    # Copy legacy plist files if they exist
    [[ -f "${PKGDESTDIR}/index.plist" ]] && cp "${PKGDESTDIR}/index.plist" "${REPO_DIR}/"
    [[ -f "${PKGDESTDIR}/stage.plist" ]] && cp "${PKGDESTDIR}/stage.plist" "${REPO_DIR}/"
    [[ -f "${PKGDESTDIR}/index-meta.plist" ]] && cp "${PKGDESTDIR}/index-meta.plist" "${REPO_DIR}/"
    log_info "Repository copied to ${REPO_DIR}"
}

verify_repo() {
    log_info "Verifying repository..."
    local test_root="/tmp/xbps-test-root"
    rm -rf "${test_root}"
    mkdir -p "${test_root}/var/db/xbps/keys"

    if [[ ! -f "${test_root}/var/db/xbps/keys/repo-pubkey.plist" ]]; then
        cat > "${test_root}/var/db/xbps/keys/repo-pubkey.plist" << KEYEOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>repository</key>
    <string>file://${REPO_DIR}</string>
    <key>key</key>
    <data>
    LS0tLS1CRUdJTiBQVUJMSUMgS0VZLS0tLS0KTUlJQklqQU5CZ2txaGtpRzl3MEJBUUVGQUFPQ0FROEFNSUlCQ2dLQ0FRRUF4aG9JekxKZ09hN3Z5YlZxCk1tYWdZS3RrZ3hKdmVZNE82MEI4TGpBZ0dBWU5yQUdKYkJjZzVjRlVYWjlGdWkxNW5SZ3lDZ1lFQXlXZGUKZlJ0b2JmWkRQN3Z6aG1ZcWl5NXVyZ3lDZ1lFQXlXZGUKLS0tLS1FTkQgUFVCTElDIEtFWS0tLS0tCg==
    </data>
</dict>
</plist>
KEYEOF
    fi

    log_info "Testing xbps-install..."
    XBPS_ARCH="${ARCH}" xbps-install -y -r "${test_root}" -R "file://${REPO_DIR}" base-files 2>&1 | head -20 || true

    log_info "Packages in repository:"
    XBPS_ARCH="${ARCH}" xbps-query -R "file://${REPO_DIR}" -s "" 2>/dev/null | head -20 || true
    
    log_info "Repository structure:"
    ls -la "${REPO_DIR}/"
}

create_rebuild_script() {
    log_info "Creating rebuild script..."
    cat > "${REPO_DIR}/../rebuild_fixture.sh" << REBUILDEOF
#!/bin/bash
set -euo pipefail
SCRIPT_DIR="\$(cd "\$(dirname "\${BASH_SOURCE[0]}")" && pwd)"
BUILD_SCRIPT="/mnt/h/rustos/scripts/fixture/build_fixture.sh"
[[ ! -f "\${BUILD_SCRIPT}" ]] && { echo "Build script not found at \${BUILD_SCRIPT}"; exit 1; }
echo "Rebuilding fixture repository..."
bash "\${BUILD_SCRIPT}"
echo "Fixture rebuild complete!"
REBUILDEOF
    chmod +x "${REPO_DIR}/../rebuild_fixture.sh"
    log_info "Rebuild script created at ${REPO_DIR}/../rebuild_fixture.sh"
}

finalize_repo() {
    log_info "Finalizing repository with proper package index..."
    cd "${REPO_DIR}"
    # Remove old index files
    rm -f x86_64-repodata* index.plist stage.plist index-meta.plist 2>/dev/null || true
    # Decompress packages for indexing
    for f in *.xbps.zst; do
        zstd -dcf "$f" > "${f%.zst}"
    done
    # Create fresh index from uncompressed packages
    XBPS_ARCH="${ARCH}" xbps-rindex -a *.xbps 2>&1
    # Compress index
    if [[ -f x86_64-repodata ]]; then
        zstd --rm -f x86_64-repodata -o x86_64-repodata.zst
    fi
    log_info "Repository finalized"
}

main() {
    log_info "Starting fixture repository build..."
    log_info "Repository directory: ${REPO_DIR}"
    log_info "Build directory: ${BUILD_DIR}"
    # Only cleanup on error, not on success
    trap 'cleanup_on_error' ERR
    log_info "Calling setup_dirs..."
    setup_dirs
    log_info "setup_dirs done"
    log_info "Calling create_all_templates..."
    create_all_templates
    log_info "create_all_templates done"
    log_info "Calling build_all_packages..."
    build_all_packages
    log_info "build_all_packages done"
    log_info "Calling create_repo_metadata..."
    create_repo_metadata
    log_info "create_repo_metadata done"
    log_info "Calling copy_to_repo..."
    copy_to_repo
    log_info "copy_to_repo done"
    log_info "Calling verify_repo..."
    verify_repo
    log_info "verify_repo done"
    log_info "Calling create_rebuild_script..."
    create_rebuild_script
    log_info "create_rebuild_script done"
    # Finalize repository with proper index
    log_info "Finalizing repository..."
    finalize_repo
    log_info "Fixture repository build complete!"
    log_info "Repository location: ${REPO_DIR}"
    log_info "To rebuild: bash ${REPO_DIR}/../rebuild_fixture.sh"
}

cleanup_on_error() {
    log_error "Build failed, cleaning up..."
    cleanup
}

# Only run main if script is executed directly (not sourced)
if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
    main "$@"
fi