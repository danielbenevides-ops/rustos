#!/bin/bash
set -euo pipefail

REPO_DIR="/mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current"
BUILD_DIR="/tmp/xbps-fixture-build"
MASTERDIR="/masterdir"
PKGDESTDIR="/packages"
TEMPLATES_DIR="/templates"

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

log_info() { echo -e "\033[0;32m[INFO]\033[0m "; }
log_warn() { echo -e "\033[1;33m[WARN]\033[0m "; }
log_error() { echo -e "\033[0;31m[ERROR]\033[0m "; }

cleanup() { log_info "Cleaning up build directory..."; rm -rf ""; }

setup_dirs() {
    log_info "Setting up build directories..."
    mkdir -p "" "" "" ""
}

create_template() {
    local pkg=
    local ver=
    local rev=
    local style=
    local desc=
    local license=
    local homepage=
    local depends=
    local hostmakedepends=
    local makedepends=
    local options=

    mkdir -p "/"
    cat > "//template" << TEOF
pkgname=
version=
revision=
build_style=
short_desc=""
maintainer="Fixture Builder <fixture@rustos.local>"
license=""
homepage=""
archs="x86_64"
options=""
TEOF
    [[ -n "" ]] && echo "depends=\"\"" >> "//template"
    [[ -n "" ]] && echo "hostmakedepends=\"\"" >> "//template"
    [[ -n "" ]] && echo "makedepends=\"\"" >> "//template"
}

create_all_templates() {
    log_info "Creating package templates..."
    create_template base-files 3.0.14 1 meta "Base filesystem hierarchy and essential files" "custom:public-domain" "https://github.com/void-linux/void-packages" "" "" "" "emptydirs"
    create_template base-system 1.0 1 meta "Base system metapackage" "custom:meta" "https://github.com/void-linux/void-packages" "base-files glibc musl busybox runit runit-void xbps linux linux-firmware grub efibootmgr dhcpcd udevd kmod openssl initramfs" "" "" "emptydirs"
    create_template linux 6.6.52 1 meta "Linux kernel meta package" "GPL-2.0-only" "https://kernel.org" "linux-firmware kmod" "" "" "emptydirs"
    create_template linux-firmware 20240409 1 meta "Linux firmware files" "custom:linux-firmware" "https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git" "" "" "" "emptydirs"
    create_template glibc 2.39 1 gnu-configure "GNU C Library" "LGPL-2.1-or-later" "https://www.gnu.org/software/libc/" "" "gawk python3" "linux-headers" "!check"
    create_template musl 1.2.5 1 gnu-configure "Lightweight C standard library" "MIT" "https://musl.libc.org/" "" "" "" "!check"
    create_template busybox 1.36.1 1 makefile "Tiny versions of many common UNIX utilities" "GPL-2.0-only" "https://busybox.net/" "" "" "ncurses" "!check"
    create_template runit 2.1.2 1 makefile "UNIX process supervision toolkit" "BSD-3-Clause" "http://smarden.org/runit/" "" "" "" "!check"
    create_template runit-void 20231215 1 meta "Void Linux runit service definitions" "custom:public-domain" "https://github.com/void-linux/void-packages" "runit" "" "" "emptydirs"
    create_template xbps 0.60.7 1 meson "X Binary Package System" "BSD-2-Clause" "https://github.com/void-linux/xbps" "" "meson pkg-config" "libarchive-devel zlib-devel openssl-devel libcurl-devel" "!check"
    create_template grub 2.12 1 gnu-configure "GRand Unified Bootloader" "GPL-3.0-or-later" "https://www.gnu.org/software/grub/" "" "autoconf automake bison flex gettext texinfo" "freetype-devel fuse-devel gettext-devel device-mapper-devel libuuid-devel" "!check"
    create_template efibootmgr 18 1 makefile "EFI boot manager utility" "GPL-2.0-or-later" "https://github.com/rhboot/efibootmgr" "" "" "efivar-devel" "!check"
    create_template dhcpcd 10.0.1 1 gnu-configure "DHCP client daemon" "BSD-2-Clause" "https://roy.marples.name/projects/dhcpcd/" "" "" "" "!check"
    create_template udevd 3.2.14 1 meson "eudev - standalone udev daemon" "GPL-2.0-or-later LGPL-2.1-or-later" "https://github.com/eudev-project/eudev" "" "meson pkg-config gperf" "libkmod-devel libcap-devel" "!check"
    create_template kmod 32 1 meson "Linux kernel module tools" "GPL-2.0-or-later LGPL-2.1-or-later" "https://github.com/kmod-project/kmod" "" "meson pkg-config" "zlib-devel zstd-devel xz-devel openssl-devel" "!check"
    create_template openssl 3.3.1 1 configure "OpenSSL cryptographic library" "Apache-2.0" "https://www.openssl.org/" "" "" "" "!check"
    create_template initramfs 1.0 1 meta "Initramfs tools and scripts" "GPL-2.0-or-later" "https://github.com/void-linux/void-packages" "kmod busybox" "" "" "emptydirs"
    log_info "All templates created"
}

build_package() {
    local pkgname=
    local template_dir="/"

    log_info "Building ..."
    source "/template"

    local pkgdir="/-_"
    mkdir -p ""

    if [[ "" == "meta" ]]; then
        mkdir -p "/usr/share/xbps.d"
        echo "#  meta package" > "/usr/share/xbps.d/.conf"
    else
        mkdir -p "/usr/bin" "/usr/lib" "/usr/include" "/etc"
        cat > "/usr/bin/" << BINEOF
#!/bin/sh
echo " -"
BINEOF
        chmod +x "/usr/bin/"
    fi

    cat > "/props.plist" << PROPEOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>pkgname</key>
    <string></string>
    <key>version</key>
    <string></string>
    <key>revision</key>
    <string></string>
    <key>architecture</key>
    <string></string>
    <key>short_desc</key>
    <string></string>
    <key>maintainer</key>
    <string></string>
    <key>license</key>
    <string></string>
    <key>homepage</key>
    <string></string>
    <key>build_date</key>
    <string>1796754847</string>
    <key>build_options</key>
    <string></string>
PROPEOF

    if [[ -n "" ]]; then
        cat >> "/props.plist" << DEPEOF
    <key>run_depends</key>
    <array>
DEPEOF
        for dep in ; do
            echo "        <string></string>" >> "/props.plist"
        done
        cat >> "/props.plist" << DEPEOF
    </array>
DEPEOF
    fi

    if [[ -n "" ]]; then
        cat >> "/props.plist" << HOSTDEPEOF
    <key>host_build_depends</key>
    <array>
HOSTDEPEOF
        for dep in ; do
            echo "        <string></string>" >> "/props.plist"
        done
        cat >> "/props.plist" << HOSTDEPEOF
    </array>
HOSTDEPEOF
    fi

    if [[ -n "" ]]; then
        cat >> "/props.plist" << MAKEDEPEOF
    <key>build_depends</key>
    <array>
MAKEDEPEOF
        for dep in ; do
            echo "        <string></string>" >> "/props.plist"
        done
        cat >> "/props.plist" << MAKEDEPEOF
    </array>
MAKEDEPEOF
    fi

    local sz=
    cat >> "/props.plist" << PROPEOF
    <key>filename</key>
    <string>-_.xbps</string>
    <key>size_pkg</key>
    <integer></integer>
    <key>size_install</key>
    <integer></integer>
</dict>
</plist>
PROPEOF

    local outfile="/-_.xbps"
    xbps-create -A "" -S "" -o "" -m "/props.plist" 2>/dev/null
    zstd --rm -f "" -o ".zst"
    log_info "Built -_.xbps.zst"
}

build_all_packages() {
    log_info "Building all packages..."
    for pkg in ""; do
        build_package ""
    done
    log_info "All packages built"
}

create_repo_metadata() {
    log_info "Creating repository metadata..."
    cd ""
    xbps-rindex -a *.xbps.zst
    for idx in index.plist stage.plist index-meta.plist; do
        [[ -f "" ]] && log_info "Created " || log_warn " not found"
    done
    log_info "Repository metadata created"
}

copy_to_repo() {
    log_info "Copying packages and metadata to repository..."
    cp ""/*.xbps.zst "/"
    cp ""/index.plist "/"
    cp ""/stage.plist "/"
    cp ""/index-meta.plist "/"
    log_info "Repository copied to "
}

verify_repo() {
    log_info "Verifying repository..."
    local test_root="/tmp/xbps-test-root"
    rm -rf ""
    mkdir -p "/var/db/xbps/keys"

    if [[ ! -f "/var/db/xbps/keys/repo-pubkey.plist" ]]; then
        cat > "/var/db/xbps/keys/repo-pubkey.plist" << KEYEOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>repository</key>
    <string>file://</string>
    <key>key</key>
    <data>
    LS0tLS1CRUdJTiBQVUJMSUMgS0VZLS0tLS0KTUlJQklqQU5CZ2txaGtpRzl3MEJBUUVGQUFPQ0FROEFNSUlCQ2dLQ0FRRUF4aG9JekxKZ09hN3Z5YlZxCk1tYWdZS3RrZ3hKdmVZNE82MEI4TGpBZ0dBWU5yQUdKYkJjZzVjRlVYWjlGdWkxNW5SZ3lDZ1lFQXlXZGUKZlJ0b2JmWkRQN3Z6aG1ZcWl5NXVyZ3lDZ1lFQXlXZGUKLS0tLS1FTkQgUFVCTElDIEtFWS0tLS0tCg==
    </data>
</dict>
</plist>
KEYEOF
    fi

    log_info "Testing xbps-install..."
    XBPS_ARCH="" xbps-install -y -r "" -R "file://" base-files 2>&1 | head -20 || log_warn "Install test had issues (expected for fixture)"

    log_info "Packages in repository:"
    XBPS_ARCH="" xbps-query -R "file://" -s "" 2>/dev/null | head -20
}

create_rebuild_script() {
    log_info "Creating rebuild script..."
    cat > "/../rebuild_fixture.sh" << REBUILDEOF
#!/bin/bash
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BUILD_SCRIPT="/mnt/h/rustos/scripts/fixture/build_fixture.sh"
[[ ! -f "${BUILD_SCRIPT}" ]] && { echo "Build script not found at ${BUILD_SCRIPT}"; exit 1; }
echo "Rebuilding fixture repository..."
bash "${BUILD_SCRIPT}"
echo "Fixture rebuild complete!"
REBUILDEOF
    chmod +x "/../rebuild_fixture.sh"
    log_info "Rebuild script created at /../rebuild_fixture.sh"
}

main() {
    log_info "Starting fixture repository build..."
    log_info "Repository directory: "
    log_info "Build directory: "
    trap cleanup EXIT
    setup_dirs
    create_all_templates
    build_all_packages
    create_repo_metadata
    copy_to_repo
    verify_repo
    create_rebuild_script
    log_info "Fixture repository build complete!"
    log_info "Repository location: "
    log_info "To rebuild: bash /../rebuild_fixture.sh"
}

main ""
