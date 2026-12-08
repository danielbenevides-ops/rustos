#!/bin/bash
# OCI Image Builder from xbps packages
# Creates OCI-compliant container images from Void Linux xbps packages

set -euo pipefail

XBPS_ARCH="${XBPS_ARCH:-x86_64-musl}"
XBPS_REPOSITORY="${XBPS_REPOSITORY:-https://repo-default.voidlinux.org/current}"
OUTPUT_DIR="${OUTPUT_DIR:-/var/lib/containers/storage/oci-images}"
WORK_DIR="${WORK_DIR:-/var/tmp/oci-build}"
ROOTFS_DIR="${WORK_DIR}/rootfs"
MANIFEST_DIR="${WORK_DIR}/manifest"

# Default packages for minimal base
DEFAULT_PACKAGES=(
    "base-files"
    "busybox"
    "musl"
    "ca-certificates"
    "tzdata"
)

usage() {
    cat <<EOF
Usage: $0 [OPTIONS] <image-name> [packages...]

Options:
  -a, --arch ARCH           Target architecture (default: x86_64-musl)
  -r, --repository URL      xbps repository URL
  -o, --output-dir DIR      Output directory for OCI image
  -w, --work-dir DIR        Working directory
  -b, --base-packages       Use default base packages only
  -h, --help                Show this help

Examples:
  $0 myapp nginx curl
  $0 --base-packages minimal-base
  $0 -a aarch64-musl myapp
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
    log "Cleaning up..."
    if [[ -d "${ROOTFS_DIR}" ]]; then
        umount -R "${ROOTFS_DIR}" 2>/dev/null || true
        rm -rf "${ROOTFS_DIR}"
    fi
    if [[ -d "${MANIFEST_DIR}" ]]; then
        rm -rf "${MANIFEST_DIR}"
    fi
}

create_rootfs() {
    local packages=("$@")
    log "Creating rootfs with packages: ${packages[*]}"
    
    mkdir -p "${ROOTFS_DIR}"
    
    # Initialize xbps database
    XBPS_ARCH="${XBPS_ARCH}" xbps-install -S -y -r "${ROOTFS_DIR}" \
        --repository="${XBPS_REPOSITORY}" "${packages[@]}" || error "Failed to install packages"
    
    # Clean up
    XBPS_ARCH="${XBPS_ARCH}" xbps-remove -y -r "${ROOTFS_DIR}" -O || true
    rm -rf "${ROOTFS_DIR}/var/cache/xbps"
    rm -rf "${ROOTFS_DIR}/var/db/xbps/keys"
    
    # Create essential directories
    mkdir -p "${ROOTFS_DIR}"/{proc,sys,dev,run,tmp}
    chmod 1777 "${ROOTFS_DIR}/tmp"
    
    # Create minimal /etc/passwd and /etc/group
    cat > "${ROOTFS_DIR}/etc/passwd" <<'PASSWD'
root:x:0:0:root:/root:/bin/sh
nobody:x:65534:65534:nobody:/:/bin/false
PASSWD
    
    cat > "${ROOTFS_DIR}/etc/group" <<'GROUP'
root:x:0:
nobody:x:65534:
GROUP
    
    # Create resolv.conf
    echo "nameserver 1.1.1.1" > "${ROOTFS_DIR}/etc/resolv.conf"
    echo "nameserver 8.8.8.8" >> "${ROOTFS_DIR}/etc/resolv.conf"
}

create_oci_manifest() {
    local image_name="$1"
    local packages=("${@:2}")
    local timestamp=$(date -u +"%Y-%m-%dT%H:%M:%SZ")
    local layer_digest=""
    local layer_size=0
    
    log "Creating OCI manifest for ${image_name}"
    
    mkdir -p "${MANIFEST_DIR}/blobs/sha256"
    mkdir -p "${MANIFEST_DIR}/oci-layout"
    
    # Create layer tarball
    local layer_tar="${WORK_DIR}/layer.tar"
    tar -C "${ROOTFS_DIR}" -cf "${layer_tar}" . || error "Failed to create layer tarball"
    
    # Calculate layer digest and size
    layer_digest=$(sha256sum "${layer_tar}" | cut -d' ' -f1)
    layer_size=$(stat -c%s "${layer_tar}")
    
    # Move layer to blobs
    mv "${layer_tar}" "${MANIFEST_DIR}/blobs/sha256/${layer_digest}"
    
    # Create config.json
    cat > "${MANIFEST_DIR}/blobs/sha256/config.json" <<CONFIG
{
  "created": "${timestamp}",
  "architecture": "$(echo ${XBPS_ARCH} | cut -d'-' -f1)",
  "os": "linux",
  "config": {
    "Env": [
      "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
      "TERM=xterm"
    ],
    "Entrypoint": ["/bin/sh"],
    "Cmd": ["-l"],
    "WorkingDir": "/",
    "User": "root"
  },
  "rootfs": {
    "type": "layers",
    "diff_ids": ["sha256:${layer_digest}"]
  },
  "history": [
    {
      "created": "${timestamp}",
      "created_by": "xbps-oci-builder",
      "comment": "Created from xbps packages: ${packages[*]}"
    }
  ]
}
CONFIG
    
    local config_digest=$(sha256sum "${MANIFEST_DIR}/blobs/sha256/config.json" | cut -d' ' -f1)
    local config_size=$(stat -c%s "${MANIFEST_DIR}/blobs/sha256/config.json")
    mv "${MANIFEST_DIR}/blobs/sha256/config.json" "${MANIFEST_DIR}/blobs/sha256/${config_digest}"
    
    # Create manifest.json
    cat > "${MANIFEST_DIR}/manifest.json" <<MANIFEST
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
    cat > "${MANIFEST_DIR}/oci-layout" <<LAYOUT
{
  "imageLayoutVersion": "1.0.0"
}
LAYOUT
    
    # Create index.json
    cat > "${MANIFEST_DIR}/index.json" <<INDEX
{
  "schemaVersion": 2,
  "manifests": [
    {
      "mediaType": "application/vnd.oci.image.manifest.v1+json",
      "size": $(stat -c%s "${MANIFEST_DIR}/manifest.json"),
      "digest": "sha256:$(sha256sum "${MANIFEST_DIR}/manifest.json" | cut -d' ' -f1)",
      "platform": {
        "architecture": "$(echo ${XBPS_ARCH} | cut -d'-' -f1)",
        "os": "linux"
      }
    }
  ]
}
INDEX
    
    log "OCI image created at ${MANIFEST_DIR}"
    echo "${MANIFEST_DIR}"
}

export_image() {
    local manifest_dir="$1"
    local image_name="$2"
    local tag="${3:-latest}"
    
    log "Exporting image ${image_name}:${tag} to ${OUTPUT_DIR}"
    
    mkdir -p "${OUTPUT_DIR}/${image_name}"
    cp -r "${manifest_dir}"/* "${OUTPUT_DIR}/${image_name}/"
    
    # Create tag reference
    mkdir -p "${OUTPUT_DIR}/refs/tags"
    ln -sf "${OUTPUT_DIR}/${image_name}" "${OUTPUT_DIR}/refs/tags/${tag}"
    
    log "Image exported successfully"
}

main() {
    local image_name=""
    local packages=()
    local use_base=false
    
    while [[ $# -gt 0 ]]; do
        case $1 in
            -a|--arch)
                XBPS_ARCH="$2"
                shift 2
                ;;
            -r|--repository)
                XBPS_REPOSITORY="$2"
                shift 2
                ;;
            -o|--output-dir)
                OUTPUT_DIR="$2"
                shift 2
                ;;
            -w|--work-dir)
                WORK_DIR="$2"
                ROOTFS_DIR="${WORK_DIR}/rootfs"
                MANIFEST_DIR="${WORK_DIR}/manifest"
                shift 2
                ;;
            -b|--base-packages)
                use_base=true
                shift
                ;;
            -h|--help)
                usage
                exit 0
                ;;
            *)
                if [[ -z "${image_name}" ]]; then
                    image_name="$1"
                else
                    packages+=("$1")
                fi
                shift
                ;;
        esac
    done
    
    if [[ -z "${image_name}" ]]; then
        error "Image name is required"
    fi
    
    if [[ ${#packages[@]} -eq 0 && "${use_base}" == "false" ]]; then
        packages=("${DEFAULT_PACKAGES[@]}")
    elif [[ "${use_base}" == "true" ]]; then
        packages=("${DEFAULT_PACKAGES[@]}")
    fi
    
    trap cleanup EXIT
    
    log "Building OCI image: ${image_name}"
    log "Architecture: ${XBPS_ARCH}"
    log "Repository: ${XBPS_REPOSITORY}"
    log "Packages: ${packages[*]}"
    
    create_rootfs "${packages[@]}"
    manifest_dir=$(create_oci_manifest "${image_name}" "${packages[@]}")
    export_image "${manifest_dir}" "${image_name}"
    
    log "Build complete! Image available at ${OUTPUT_DIR}/${image_name}"
}

main "$@"