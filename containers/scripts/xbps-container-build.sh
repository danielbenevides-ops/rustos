#!/bin/bash
# xbps-src Container Image Builder
# Builds OCI container images from xbps-src packages with full integration

set -euo pipefail

XBPS_SRC_DIR="${XBPS_SRC_DIR:-/home/user/void-packages}"
XBPS_ARCH="${XBPS_ARCH:-x86_64-musl}"
OUTPUT_DIR="${OUTPUT_DIR:-/var/lib/containers/storage/oci-images}"
WORK_DIR="${WORK_DIR:-/var/tmp/xbps-container-build}"
REGISTRY="${REGISTRY:-registry.rustos.local:5000}"
PUSH="${PUSH:-false}"
SIGN="${SIGN:-false}"
COSIGN_KEY="${COSIGN_KEY:-/home/user/.sigstore/cosign.key}"

# Default base packages for distroless images
DISTROLESS_PACKAGES=(
    "base-files"
    "busybox"
    "musl"
    "ca-certificates"
    "tzdata"
)

usage() {
    cat <<EOF
Usage: $0 [OPTIONS] <command> [args...]

Commands:
  build-base [tag]              Build distroless base image
  build-package <pkg> [tag]     Build image from xbps package
  build-custom <pkg-list> [tag] Build image with custom package list
  push <image>                  Push image to registry
  sign <image>                  Sign image with cosign
  list                          List built images
  clean                         Clean build artifacts

Options:
  -s, --src-dir DIR         xbps-src directory (default: ~/void-packages)
  -a, --arch ARCH           Target architecture (default: x86_64-musl)
  -o, --output-dir DIR      Output directory (default: /var/lib/containers/storage/oci-images)
  -w, --work-dir DIR        Working directory (default: /var/tmp/xbps-container-build)
  -r, --registry REGISTRY   Registry to push to (default: registry.rustos.local:5000)
  -p, --push                Push to registry after build
  --sign                    Sign image after build
  -k, --key PATH            Cosign private key path
  -h, --help                Show this help

Examples:
  $0 build-base
  $0 build-package nginx
  $0 -p --sign build-package nginx registry.rustos.local/nginx:1.24
  $0 build-custom "nginx curl vim" myapp:latest
  $0 push registry.rustos.local/myapp:latest
  $0 sign registry.rustos.local/myapp:latest
EOF
}

log() {
    echo "[$(date '+%Y-%m-%d %H:%M:%S')] $*"
}

error() {
    log "ERROR: $*" >&2
    exit 1
}

cleanup() {
    log "Cleaning up build artifacts..."
    rm -rf "${WORK_DIR}"
}

prepare_xbps_src() {
    log "Preparing xbps-src environment..."
    
    cd "${XBPS_SRC_DIR}"
    
    # Update xbps-src if needed
    if [[ ! -f ".bootstrapped" ]]; then
        log "Bootstrapping xbps-src..."
        ./xbps-src binary-bootstrap || error "Bootstrap failed"
        touch .bootstrapped
    fi
    
    # Update package index
    ./xbps-src update-check || true
}

build_base_image() {
    local tag="${1:-rustos/distroless-musl-busybox:latest}"
    local full_tag="${REGISTRY}/${tag}"
    
    log "Building distroless base image: ${full_tag}"
    
    prepare_xbps_src
    
    mkdir -p "${WORK_DIR}/rootfs"
    
    # Install base packages
    log "Installing base packages: ${DISTROLESS_PACKAGES[*]}"
    XBPS_ARCH="${XBPS_ARCH}" ./xbps-src -a "${XBPS_ARCH}" pkg "${DISTROLESS_PACKAGES[@]}" || error "Package build failed"
    
    # Extract packages to rootfs
    for pkg in "${DISTROLESS_PACKAGES[@]}"; do
        local pkg_file=$(find hostdir/binpkgs -name "${pkg}-*.xbps" | head -1)
        if [[ -n "${pkg_file}" ]]; then
            log "Extracting ${pkg_file}..."
            xbps-extract -d "${WORK_DIR}/rootfs" "${pkg_file}" || error "Failed to extract ${pkg}"
        fi
    done
    
    # Create minimal rootfs structure
    create_minimal_rootfs "${WORK_DIR}/rootfs"
    
    # Create OCI image
    create_oci_image "${WORK_DIR}/rootfs" "${full_tag}" "Distroless base image (musl + busybox)" "${DISTROLESS_PACKAGES[@]}"
    
    if [[ "${PUSH}" == "true" ]]; then
        push_image "${full_tag}"
    fi
    
    if [[ "${SIGN}" == "true" ]]; then
        sign_image "${full_tag}"
    fi
    
    log "Base image built: ${full_tag}"
}

build_package_image() {
    local pkg_name="$1"
    local tag="${2:-${REGISTRY}/${pkg_name}:latest}"
    
    log "Building image for package: ${pkg_name}"
    
    prepare_xbps_src
    
    # Build the package
    log "Building package ${pkg_name}..."
    XBPS_ARCH="${XBPS_ARCH}" ./xbps-src -a "${XBPS_ARCH}" pkg "${pkg_name}" || error "Package build failed"
    
    # Find built package
    local pkg_file=$(find hostdir/binpkgs -name "${pkg_name}-*.xbps" | head -1)
    if [[ -z "${pkg_file}" ]]; then
        error "Package file not found for ${pkg_name}"
    fi
    
    mkdir -p "${WORK_DIR}/rootfs"
    
    # Extract base packages first
    for base_pkg in "${DISTROLESS_PACKAGES[@]}"; do
        local base_pkg_file=$(find hostdir/binpkgs -name "${base_pkg}-*.xbps" | head -1)
        if [[ -n "${base_pkg_file}" ]]; then
            xbps-extract -d "${WORK_DIR}/rootfs" "${base_pkg_file}" || true
        fi
    done
    
    # Extract the target package
    log "Extracting ${pkg_file}..."
    xbps-extract -d "${WORK_DIR}/rootfs" "${pkg_file}" || error "Failed to extract ${pkg_name}"
    
    # Create minimal rootfs structure
    create_minimal_rootfs "${WORK_DIR}/rootfs"
    
    # Create OCI image
    create_oci_image "${WORK_DIR}/rootfs" "${tag}" "Container image for ${pkg_name}" "${pkg_name}" "${DISTROLESS_PACKAGES[@]}"
    
    if [[ "${PUSH}" == "true" ]]; then
        push_image "${tag}"
    fi
    
    if [[ "${SIGN}" == "true" ]]; then
        sign_image "${tag}"
    fi
    
    log "Package image built: ${tag}"
}

build_custom_image() {
    local pkg_list="$1"
    local tag="${2:-${REGISTRY}/custom:latest}"
    
    log "Building custom image with packages: ${pkg_list}"
    
    prepare_xbps_src
    
    # Parse package list
    local packages=(${pkg_list})
    
    # Build all packages
    log "Building packages: ${packages[*]}"
    XBPS_ARCH="${XBPS_ARCH}" ./xbps-src -a "${XBPS_ARCH}" pkg "${packages[@]}" || error "Package build failed"
    
    mkdir -p "${WORK_DIR}/rootfs"
    
    # Extract base packages
    for base_pkg in "${DISTROLESS_PACKAGES[@]}"; do
        local base_pkg_file=$(find hostdir/binpkgs -name "${base_pkg}-*.xbps" | head -1)
        if [[ -n "${base_pkg_file}" ]]; then
            xbps-extract -d "${WORK_DIR}/rootfs" "${base_pkg_file}" || true
        fi
    done
    
    # Extract custom packages
    for pkg in "${packages[@]}"; do
        local pkg_file=$(find hostdir/binpkgs -name "${pkg}-*.xbps" | head -1)
        if [[ -n "${pkg_file}" ]]; then
            log "Extracting ${pkg_file}..."
            xbps-extract -d "${WORK_DIR}/rootfs" "${pkg_file}" || error "Failed to extract ${pkg}"
        fi
    done
    
    # Create minimal rootfs structure
    create_minimal_rootfs "${WORK_DIR}/rootfs"
    
    # Create OCI image
    create_oci_image "${WORK_DIR}/rootfs" "${tag}" "Custom container image" "${packages[@]}" "${DISTROLESS_PACKAGES[@]}"
    
    if [[ "${PUSH}" == "true" ]]; then
        push_image "${tag}"
    fi
    
    if [[ "${SIGN}" == "true" ]]; then
        sign_image "${tag}"
    fi
    
    log "Custom image built: ${tag}"
}

create_minimal_rootfs() {
    local rootfs="$1"
    
    log "Creating minimal rootfs structure..."
    
    # Essential directories
    mkdir -p "${rootfs}"/{proc,sys,dev,run,tmp,home,root}
    chmod 1777 "${rootfs}/tmp"
    
    # Minimal passwd/group
    cat > "${rootfs}/etc/passwd" <<'PASSWD'
root:x:0:0:root:/root:/bin/sh
nobody:x:65534:65534:nobody:/:/bin/false
PASSWD
    
    cat > "${rootfs}/etc/group" <<'GROUP'
root:x:0:
nobody:x:65534:
GROUP
    
    # Resolv.conf
    cat > "${rootfs}/etc/resolv.conf" <<'RESOLV'
nameserver 1.1.1.1
nameserver 8.8.8.8
options ndots:2
RESOLV
    
    # Clean up
    rm -rf "${rootfs}/var/cache/xbps"
    rm -rf "${rootfs}/var/db/xbps/keys"
    
    # Remove documentation and locales to save space
    rm -rf "${rootfs}/usr/share/doc" "${rootfs}/usr/share/man" "${rootfs}/usr/share/locale" 2>/dev/null || true
}

create_oci_image() {
    local rootfs="$1"
    local image_tag="$2"
    local description="$3"
    shift 3
    local packages=("$@")
    
    log "Creating OCI image: ${image_tag}"
    
    local manifest_dir="${WORK_DIR}/manifest"
    mkdir -p "${manifest_dir}/blobs/sha256"
    
    # Create layer tarball
    local layer_tar="${WORK_DIR}/layer.tar"
    tar -C "${rootfs}" -cf "${layer_tar}" . || error "Failed to create layer tarball"
    
    # Calculate layer digest and size
    local layer_digest=$(sha256sum "${layer_tar}" | cut -d' ' -f1)
    local layer_size=$(stat -c%s "${layer_tar}")
    
    # Move layer to blobs
    mv "${layer_tar}" "${manifest_dir}/blobs/sha256/${layer_digest}"
    
    # Create config.json
    local timestamp=$(date -u +"%Y-%m-%dT%H:%M:%SZ")
    local arch=$(echo "${XBPS_ARCH}" | cut -d'-' -f1)
    
    cat > "${manifest_dir}/blobs/sha256/config.json" <<CONFIG
{
  "created": "${timestamp}",
  "architecture": "${arch}",
  "os": "linux",
  "config": {
    "Env": [
      "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
      "TERM=xterm"
    ],
    "Entrypoint": ["/bin/sh"],
    "Cmd": ["-l"],
    "WorkingDir": "/",
    "User": "root",
    "Labels": {
      "org.opencontainers.image.title": "$(basename ${image_tag})",
      "org.opencontainers.image.description": "${description}",
      "org.opencontainers.image.vendor": "rustos",
      "org.opencontainers.image.source": "https://github.com/rustos/containers",
      "org.opencontainers.image.base.name": "rustos/distroless-musl-busybox",
      "org.opencontainers.image.packages": "$(IFS=,; echo "${packages[*]}")"
    }
  },
  "rootfs": {
    "type": "layers",
    "diff_ids": ["sha256:${layer_digest}"]
  },
  "history": [
    {
      "created": "${timestamp}",
      "created_by": "xbps-container-builder",
      "comment": "${description}: ${packages[*]}"
    }
  ]
}
CONFIG
    
    local config_digest=$(sha256sum "${manifest_dir}/blobs/sha256/config.json" | cut -d' ' -f1)
    local config_size=$(stat -c%s "${manifest_dir}/blobs/sha256/config.json")
    mv "${manifest_dir}/blobs/sha256/config.json" "${manifest_dir}/blobs/sha256/${config_digest}"
    
    # Create manifest.json
    cat > "${manifest_dir}/manifest.json" <<MANIFEST
[
  {
    "schemaVersion": 2,
    "mediaType": "application/vnd.oci.image.manifest.v1+json",
    "config": {
      "mediaType": "application/vnd.oci.image.config.v1+json",
      "size": ${config_size},
      "digest": "sha256:${config_digest}"
    },
    "layers": [
      {
        "mediaType": "application/vnd.oci.image.layer.v1.tar",
        "size": ${layer_size},
        "digest": "sha256:${layer_digest}"
      }
    ]
  }
]
MANIFEST
    
    # Create oci-layout
    cat > "${manifest_dir}/oci-layout" <<LAYOUT
{
  "imageLayoutVersion": "1.0.0"
}
LAYOUT
    
    # Create index.json
    local manifest_digest=$(sha256sum "${manifest_dir}/manifest.json" | cut -d' ' -f1)
    cat > "${manifest_dir}/index.json" <<INDEX
{
  "schemaVersion": 2,
  "manifests": [
    {
      "mediaType": "application/vnd.oci.image.manifest.v1+json",
      "size": $(stat -c%s "${manifest_dir}/manifest.json"),
      "digest": "sha256:${manifest_digest}",
      "platform": {
        "architecture": "${arch}",
        "os": "linux"
      }
    }
  ]
}
INDEX
    
    # Export to output directory
    local image_name=$(echo "${image_tag}" | cut -d':' -f1 | sed 's|.*/||')
    local image_tag_only=$(echo "${image_tag}" | cut -d':' -f2)
    
    mkdir -p "${OUTPUT_DIR}/${image_name}"
    cp -r "${manifest_dir}"/* "${OUTPUT_DIR}/${image_name}/"
    
    # Also save as tarball for easy transport
    local tarball="${OUTPUT_DIR}/${image_name}-${image_tag_only}.tar"
    tar -C "${manifest_dir}" -cf "${tarball}" . || error "Failed to create image tarball"
    
    log "OCI image created at ${OUTPUT_DIR}/${image_name}"
    log "Image tarball: ${tarball}"
}

push_image() {
    local image_tag="$1"
    
    log "Pushing image to registry: ${image_tag}"
    
    # Use buildah to push (requires buildah service running)
    buildah push "oci:${OUTPUT_DIR}/$(basename ${image_tag}):$(echo ${image_tag} | cut -d':' -f2)" "docker://${image_tag}" || error "Push failed"
    
    log "Image pushed successfully"
}

sign_image() {
    local image_tag="$1"
    
    log "Signing image: ${image_tag}"
    
    if [[ ! -f "${COSIGN_KEY}" ]]; then
        error "Cosign key not found: ${COSIGN_KEY}"
    fi
    
    cosign sign --key "${COSIGN_KEY}" --yes "${image_tag}" || error "Signing failed"
    
    log "Image signed successfully"
}

list_images() {
    log "Built images in ${OUTPUT_DIR}:"
    
    if [[ -d "${OUTPUT_DIR}" ]]; then
        find "${OUTPUT_DIR}" -maxdepth 1 -type d | tail -n +2 | while read -r dir; do
            local name=$(basename "${dir}")
            if [[ -f "${dir}/index.json" ]]; then
                echo "  ${name}"
            fi
        done
    else
        log "No images found"
    fi
}

clean_build() {
    log "Cleaning build artifacts..."
    rm -rf "${WORK_DIR}"
    log "Clean complete"
}

main() {
    if [[ $# -lt 1 ]]; then
        usage
        exit 1
    fi
    
    local command="$1"
    shift
    
    local tag=""
    local packages=""
    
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
            -o|--output-dir)
                OUTPUT_DIR="$2"
                shift 2
                ;;
            -w|--work-dir)
                WORK_DIR="$2"
                shift 2
                ;;
            -r|--registry)
                REGISTRY="$2"
                shift 2
                ;;
            -p|--push)
                PUSH=true
                shift
                ;;
            --sign)
                SIGN=true
                shift
                ;;
            -k|--key)
                COSIGN_KEY="$2"
                shift 2
                ;;
            -h|--help)
                usage
                exit 0
                ;;
            *)
                if [[ -z "${packages}" && "${command}" != "push" && "${command}" != "sign" ]]; then
                    packages="$1"
                elif [[ -z "${tag}" && "${command}" != "push" && "${command}" != "sign" ]]; then
                    tag="$1"
                elif [[ -z "${tag}" && ( "${command}" == "push" || "${command}" == "sign" ) ]]; then
                    tag="$1"
                else
                    error "Too many arguments"
                fi
                shift
                ;;
        esac
    done
    
    trap cleanup EXIT
    
    case "${command}" in
        build-base)
            build_base_image "${tag}"
            ;;
        build-package)
            if [[ -z "${packages}" ]]; then
                error "Package name required"
            fi
            build_package_image "${packages}" "${tag}"
            ;;
        build-custom)
            if [[ -z "${packages}" ]]; then
                error "Package list required"
            fi
            build_custom_image "${packages}" "${tag}"
            ;;
        push)
            if [[ -z "${tag}" ]]; then
                error "Image tag required"
            fi
            push_image "${tag}"
            ;;
        sign)
            if [[ -z "${tag}" ]]; then
                error "Image tag required"
            fi
            sign_image "${tag}"
            ;;
        list)
            list_images
            ;;
        clean)
            clean_build
            ;;
        *)
            error "Unknown command: ${command}"
            ;;
    esac
}

main "$@"