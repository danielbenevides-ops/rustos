#!/bin/bash
# Buildah integration for xbps-src
# Builds container images using xbps-src package builder

set -euo pipefail

XBPS_SRC_DIR="${XBPS_SRC_DIR:-/home/user/void-packages}"
XBPS_ARCH="${XBPS_ARCH:-x86_64-musl}"
BUILDAH_FORMAT="${BUILDAH_FORMAT:-oci}"
OUTPUT_REGISTRY="${OUTPUT_REGISTRY:-localhost:5000}"
CONTAINERFILE_DIR="${CONTAINERFILE_DIR:-/home/user/containerfiles}"

usage() {
    cat <<EOF
Usage: $0 [OPTIONS] <package-name> [image-tag]

Options:
  -s, --src-dir DIR         xbps-src directory (default: ~/void-packages)
  -a, --arch ARCH           Target architecture (default: x86_64-musl)
  -f, --format FORMAT       Image format: oci, docker (default: oci)
  -r, --registry REGISTRY   Output registry (default: localhost:5000)
  -c, --containerfile-dir   Directory with Containerfiles (default: ~/containerfiles)
  -p, --push                Push to registry after build
  -h, --help                Show this help

Examples:
  $0 nginx myapp:latest
  $0 -a aarch64-musl -p nginx registry.example.com/nginx:1.24
  $0 --push --format docker python python:3.11
EOF
}

log() {
    echo "[$(date '+%Y-%m-%d %H:%M:%S')] $*"
}

error() {
    log "ERROR: $*" >&2
    exit 1
}

build_package() {
    local pkg_name="$1"
    log "Building package ${pkg_name} with xbps-src"
    
    cd "${XBPS_SRC_DIR}"
    ./xbps-src -a "${XBPS_ARCH}" pkg "${pkg_name}" || error "Failed to build package ${pkg_name}"
    
    # Find built package
    local pkg_file=$(find hostdir/binpkgs -name "${pkg_name}-*.xbps" | head -1)
    if [[ -z "${pkg_file}" ]]; then
        error "Package file not found for ${pkg_name}"
    fi
    
    echo "${pkg_file}"
}

create_containerfile() {
    local pkg_name="$1"
    local image_tag="$2"
    local pkg_file="$3"
    
    local containerfile="${CONTAINERFILE_DIR}/${pkg_name}.Containerfile"
    mkdir -p "${CONTAINERFILE_DIR}"
    
    cat > "${containerfile}" <<CONTAINERFILE
# Auto-generated Containerfile for ${pkg_name}
FROM rustos/distroless-musl-busybox:latest

# Copy package and install
COPY ${pkg_file} /tmp/
RUN xbps-install -y /tmp/${pkg_file##*/} \\
    && xbps-remove -O \\
    && rm -rf /var/cache/xbps/* /tmp/*.xbps

# Labels
LABEL org.opencontainers.image.title="${pkg_name}" \\
      org.opencontainers.image.description="Container image for ${pkg_name} built from xbps-src" \\
      org.opencontainers.image.vendor="rustos" \\
      org.opencontainers.image.source="https://github.com/rustos/containers"

# Default command (override as needed)
CMD ["/bin/sh"]
CONTAINERFILE
    
    echo "${containerfile}"
}

build_image() {
    local containerfile="$1"
    local image_tag="$2"
    local push="$3"
    
    log "Building image ${image_tag} with Buildah"
    
    buildah bud \
        --format "${BUILDAH_FORMAT}" \
        --arch "$(echo ${XBPS_ARCH} | cut -d'-' -f1)" \
        --os linux \
        -t "${image_tag}" \
        -f "${containerfile}" \
        "${CONTAINERFILE_DIR}" || error "Buildah build failed"
    
    if [[ "${push}" == "true" ]]; then
        log "Pushing image to registry"
        buildah push "${image_tag}" "docker://${OUTPUT_REGISTRY}/${image_tag}" || error "Push failed"
    fi
}

main() {
    local pkg_name=""
    local image_tag=""
    local push=false
    
    while [[ $# -gt 0 ]]; do
        case $1 in
            -s|--src-dir)
                XBPS_SRC_DIR="$2"
                shift 2
                ;;
            -a|--arch)
                XBPS_ARCH="$2"
                shift 2
                ;;
            -f|--format)
                BUILDAH_FORMAT="$2"
                shift 2
                ;;
            -r|--registry)
                OUTPUT_REGISTRY="$2"
                shift 2
                ;;
            -c|--containerfile-dir)
                CONTAINERFILE_DIR="$2"
                shift 2
                ;;
            -p|--push)
                push=true
                shift
                ;;
            -h|--help)
                usage
                exit 0
                ;;
            *)
                if [[ -z "${pkg_name}" ]]; then
                    pkg_name="$1"
                elif [[ -z "${image_tag}" ]]; then
                    image_tag="$1"
                else
                    error "Too many arguments"
                fi
                shift
                ;;
        esac
    done
    
    if [[ -z "${pkg_name}" ]]; then
        error "Package name is required"
    fi
    
    if [[ -z "${image_tag}" ]]; then
        image_tag="${OUTPUT_REGISTRY}/${pkg_name}:latest"
    fi
    
    log "Starting xbps-src + Buildah build for ${pkg_name}"
    
    pkg_file=$(build_package "${pkg_name}")
    containerfile=$(create_containerfile "${pkg_name}" "${image_tag}" "${pkg_file}")
    build_image "${containerfile}" "${image_tag}" "${push}"
    
    log "Build complete! Image: ${image_tag}"
}

main "$@"