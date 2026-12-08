#!/bin/bash
# Common functions for Linux package build scripts

set -euo pipefail

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# Build configuration
export JOBS=$(nproc)
export MAKEJOBS="-j${JOBS}"
export CHROOT_DIR="/tmp/rustos-chroot"
export REPO_DIR="${REPO_DIR:-/host/repo}"
export DISTDIR="${DISTDIR:-/host/distfiles}"
export XBPS_SRC="${XBPS_SRC:-/host/xbps-src}"

log_info() {
    echo -e "${GREEN}[INFO]${NC} $*"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $*"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $*"
}

# Download and verify source
download_source() {
    local url="$1"
    local checksum="$2"
    local filename=$(basename "$url")
    local filepath="${DISTDIR}/${filename}"

    mkdir -p "${DISTDIR}"

    if [[ -f "${filepath}" ]]; then
        log_info "Source ${filename} already exists, verifying..."
        if verify_checksum "${filepath}" "${checksum}"; then
            log_info "Checksum verified for ${filename}"
            echo "${filepath}"
            return 0
        else
            log_warn "Checksum mismatch for ${filename}, re-downloading..."
            rm -f "${filepath}"
        fi
    fi

    log_info "Downloading ${filename} from ${url}..."
    if ! wget -q --show-progress -O "${filepath}" "${url}"; then
        log_error "Failed to download ${url}"
        return 1
    fi

    if ! verify_checksum "${filepath}" "${checksum}"; then
        log_error "Checksum verification failed for ${filename}"
        rm -f "${filepath}"
        return 1
    fi

    log_info "Downloaded and verified ${filename}"
    echo "${filepath}"
}

verify_checksum() {
    local file="$1"
    local expected="$2"

    if [[ "${expected}" == "SKIP" ]]; then
        return 0
    fi

    local algo="${expected%%:*}"
    local hash="${expected#*:}"

    case "${algo}" in
        sha256)
            local actual=$(sha256sum "${file}" | cut -d' ' -f1)
            ;;
        sha512)
            local actual=$(sha512sum "${file}" | cut -d' ' -f1)
            ;;
        *)
            log_error "Unsupported checksum algorithm: ${algo}"
            return 1
            ;;
    esac

    if [[ "${actual}" == "${hash}" ]]; then
        return 0
    else
        log_error "Checksum mismatch: expected ${hash}, got ${actual}"
        return 1
    fi
}

# Extract source
extract_source() {
    local file="$1"
    local destdir="$2"

    log_info "Extracting ${file} to ${destdir}..."
    mkdir -p "${destdir}"

    case "${file}" in
        *.tar.xz|*.txz)
            tar -xJf "${file}" -C "${destdir}" --strip-components=1
            ;;
        *.tar.gz|*.tgz)
            tar -xzf "${file}" -C "${destdir}" --strip-components=1
            ;;
        *.tar.bz2|*.tbz2)
            tar -xjf "${file}" -C "${destdir}" --strip-components=1
            ;;
        *.zip)
            unzip -q "${file}" -d "${destdir}"
            ;;
        *)
            log_error "Unknown archive format: ${file}"
            return 1
            ;;
    esac
}

# Setup clean chroot
setup_chroot() {
    local chroot="$1"

    log_info "Setting up clean chroot at ${chroot}..."
    rm -rf "${chroot}"
    mkdir -p "${chroot}"/{dev,proc,sys,run,tmp,host}

    # Bind mount necessary filesystems
    mount --bind /dev "${chroot}/dev"
    mount --bind /proc "${chroot}/proc"
    mount --bind /sys "${chroot}/sys"
    mount --bind /run "${chroot}/run"
    mount --bind /tmp "${chroot}/tmp"
    mount --bind "${REPO_DIR}" "${chroot}/host/repo"
    mount --bind "${DISTDIR}" "${chroot}/host/distfiles"
    mount --bind "${XBPS_SRC}" "${chroot}/host/xbps-src"

    # Copy resolv.conf for network access
    cp /etc/resolv.conf "${chroot}/etc/resolv.conf"

    log_info "Chroot setup complete"
}

# Cleanup chroot
cleanup_chroot() {
    local chroot="$1"

    log_info "Cleaning up chroot..."
    umount -R "${chroot}" 2>/dev/null || true
    rm -rf "${chroot}"
}

# Run command in chroot
run_in_chroot() {
    local chroot="$1"
    shift
    chroot "${chroot}" /bin/bash -c "$*"
}

# Build package using xbps-src
build_package() {
    local pkgname="$1"
    local template_dir="$2"

    log_info "Building package ${pkgname} using xbps-src..."

    # Copy template to xbps-src
    local xbps_template_dir="${XBPS_SRC}/srcpkgs/${pkgname}"
    rm -rf "${xbps_template_dir}"
    cp -r "${template_dir}" "${xbps_template_dir}"

    # Run xbps-src build
    cd "${XBPS_SRC}"
    ./xbps-src -j${JOBS} pkg "${pkgname}"

    log_info "Package ${pkgname} built successfully"
}

# Create props.plist for package
create_props_plist() {
    local pkgname="$1"
    local version="$2"
    local revision="$3"
    local arch="${4:-x86_64}"
    local outdir="$5"

    local pkgver="${pkgname}-${version}_${revision}"
    local plist_file="${outdir}/${pkgver}.${arch}.props.plist"

    cat > "${plist_file}" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>architecture</key>
    <string>${arch}</string>
    <key>build-date</key>
    <string>$(date -u +%Y-%m-%dT%H:%M:%SZ)</string>
    <key>build-options</key>
    <array/>
    <key>conflicts</key>
    <array/>
    <key>depends</key>
    <array/>
    <key>description</key>
    <string></string>
    <key>filename</key>
    <string>${pkgver}.${arch}.xbps</string>
    <key>homepage</key>
    <string></string>
    <key>installed-size</key>
    <integer>0</integer>
    <key>license</key>
    <string></string>
    <key>maintainer</key>
    <string>RUSTOS Team &lt;team@rustos.org&gt;</string>
    <key>package</key>
    <string>${pkgname}</string>
    <key>pkgver</key>
    <string>${pkgver}</string>
    <key>provides</key>
    <array/>
    <key>replaces</key>
    <array/>
    <key>revision</key>
    <string>${revision}</string>
    <key>shared-binary</key>
    <string>${pkgname}</string>
    <key>short-desc</key>
    <string></string>
    <key>version</key>
    <string>${version}</string>
</dict>
</plist>
EOF

    log_info "Created props.plist at ${plist_file}"
}

# Update repository index
update_repo_index() {
    local repo_dir="$1"

    log_info "Updating repository index at ${repo_dir}..."
    xbps-rindex -a "${repo_dir}"/*.xbps 2>/dev/null || true
    log_info "Repository index updated"
}

# Main build function template
# Usage: build_package_main <pkgname> <version> <revision> <distfiles> <checksums> <build_func> <install_func>
build_package_main() {
    local pkgname="$1"
    local version="$2"
    local revision="$3"
    local distfiles="$4"
    local checksums="$5"
    local build_func="$6"
    local install_func="$7"
    local arch="${8:-x86_64}"

    local pkgver="${pkgname}-${version}_${revision}"
    local workdir="${CHROOT_DIR}/build/${pkgname}"
    local destdir="${workdir}/destdir"
    local pkgdir="${workdir}/pkg"

    log_info "Starting build for ${pkgname}-${version}-${revision}"

    # Setup chroot
    setup_chroot "${CHROOT_DIR}"

    # Download and extract sources
    local srcdir="${workdir}/src"
    mkdir -p "${srcdir}"

    # Parse distfiles and checksums (space-separated arrays)
    IFS=' ' read -ra URLS <<< "${distfiles}"
    IFS=' ' read -ra CHECKSUMS <<< "${checksums}"

    for i in "${!URLS[@]}"; do
        local url="${URLS[i]}"
        local checksum="${CHECKSUMS[i]}"
        local filepath=$(download_source "${url}" "${checksum}")
        extract_source "${filepath}" "${srcdir}"
    done

    # Build in chroot
    run_in_chroot "${CHROOT_DIR}" "cd ${srcdir} && ${build_func}"

    # Install to destdir
    mkdir -p "${destdir}"
    run_in_chroot "${CHROOT_DIR}" "cd ${srcdir} && DESTDIR=${destdir} ${install_func}"

    # Create package
    mkdir -p "${pkgdir}"
    # This is a simplified package creation - real xbps packages need more metadata
    log_info "Package build complete for ${pkgname}"

    # Cleanup
    cleanup_chroot "${CHROOT_DIR}"

    log_info "Build completed for ${pkgname}-${version}-${revision}"
}