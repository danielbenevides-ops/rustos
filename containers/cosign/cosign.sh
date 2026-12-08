#!/bin/bash
# Cosign image signing and verification for rustos containers
# Integrates with xbps-src built images

set -euo pipefail

COSIGN_VERSION="${COSIGN_VERSION:-v2.2.3}"
REKOR_URL="${REKOR_URL:-https://rekor.sigstore.dev}"
FULCIO_URL="${FULCIO_URL:-https://fulcio.sigstore.dev}"
CTLOG_URL="${CTLOG_URL:-https://ctlog.sigstore.dev}"
KEY_DIR="${KEY_DIR:-/home/user/.sigstore}"
PASSWORD_FILE="${PASSWORD_FILE:-/home/user/.cosign-password}"

usage() {
    cat <<EOF
Usage: $0 <command> [OPTIONS]

Commands:
  generate-key          Generate cosign keypair
  sign                  Sign container image
  verify                Verify container image signature
  verify-attestation    Verify SLSA attestation
  triangulate           Triangulate signatures

Options:
  -i, --image IMAGE        Image reference (e.g., registry.rustos.local/app:tag)
  -k, --key PATH           Path to private key (default: \$KEY_DIR/cosign.key)
  -p, --password-file FILE Path to password file
  -r, --rekor-url URL      Rekor transparency log URL
  -y, --yes                Auto-confirm prompts
  -h, --help               Show this help

Examples:
  $0 generate-key
  $0 sign -i registry.rustos.local/nginx:latest
  $0 verify -i registry.rustos.local/nginx:latest
EOF
}

log() {
    echo "[$(date '+%Y-%m-%d %H:%M:%S')] $*"
}

error() {
    log "ERROR: $*" >&2
    exit 1
}

install_cosign() {
    if command -v cosign &> /dev/null; then
        log "cosign already installed"
        return
    fi
    
    log "Installing cosign ${COSIGN_VERSION}"
    local arch=$(uname -m)
    case ${arch} in
        x86_64) arch="amd64" ;;
        aarch64) arch="arm64" ;;
        *) error "Unsupported architecture: ${arch}" ;;
    esac
    
    curl -sSL "https://github.com/sigstore/cosign/releases/download/${COSIGN_VERSION}/cosign-linux-${arch}" \
        -o /usr/local/bin/cosign
    chmod +x /usr/local/bin/cosign
}

generate_key() {
    log "Generating cosign keypair"
    mkdir -p "${KEY_DIR}"
    
    if [[ -f "${KEY_DIR}/cosign.key" ]]; then
        log "Key already exists at ${KEY_DIR}/cosign.key"
        return
    fi
    
    cosign generate-key-pair \
        --output-key-prefix "${KEY_DIR}/cosign" \
        || error "Failed to generate keypair"
    
    log "Keypair generated:"
    log "  Private: ${KEY_DIR}/cosign.key"
    log "  Public:  ${KEY_DIR}/cosign.pub"
}

sign_image() {
    local image="$1"
    local key="${2:-${KEY_DIR}/cosign.key}"
    local password_file="${3:-${PASSWORD_FILE}}"
    local yes_flag="${4:-false}"
    
    log "Signing image: ${image}"
    
    local cosign_args=(
        sign
        --key "${key}"
        --rekor-url "${REKOR_URL}"
        --fulcio-url "${FULCIO_URL}"
        --ctlog-url "${CTLOG_URL}"
    )
    
    if [[ -f "${password_file}" ]]; then
        cosign_args+=(--password-file "${password_file}")
    fi
    
    if [[ "${yes_flag}" == "true" ]]; then
        cosign_args+=(--yes)
    fi
    
    cosign_args+=("${image}")
    
    cosign "${cosign_args[@]}" || error "Failed to sign image"
    
    log "Image signed successfully"
}

verify_image() {
    local image="$1"
    local key="${2:-${KEY_DIR}/cosign.pub}"
    local yes_flag="${3:-false}"
    
    log "Verifying image: ${image}"
    
    local cosign_args=(
        verify
        --key "${key}"
        --rekor-url "${REKOR_URL}"
        --fulcio-url "${FULCIO_URL}"
        --ctlog-url "${CTLOG_URL}"
    )
    
    if [[ "${yes_flag}" == "true" ]]; then
        cosign_args+=(--yes)
    fi
    
    cosign_args+=("${image}")
    
    cosign "${cosign_args[@]}" || error "Verification failed"
    
    log "Image verified successfully"
}

verify_attestation() {
    local image="$1"
    local key="${2:-${KEY_DIR}/cosign.pub}"
    local predicate_type="${3:-https://slsa.dev/provenance/v1}"
    
    log "Verifying SLSA attestation for: ${image}"
    
    cosign verify-attestation \
        --key "${key}" \
        --type "${predicate_type}" \
        --rekor-url "${REKOR_URL}" \
        "${image}" || error "Attestation verification failed"
    
    log "Attestation verified successfully"
}

triangulate_signatures() {
    local image="$1"
    
    log "Triangulating signatures for: ${image}"
    
    cosign triangulate "${image}" || error "Triangulation failed"
    
    log "Triangulation complete"
}

main() {
    if [[ $# -lt 1 ]]; then
        usage
        exit 1
    fi
    
    local command="$1"
    shift
    
    local image=""
    local key=""
    local password_file="${PASSWORD_FILE}"
    local rekor_url="${REKOR_URL}"
    local yes_flag=false
    
    while [[ $# -gt 0 ]]; do
        case $1 in
            -i|--image)
                image="$2"
                shift 2
                ;;
            -k|--key)
                key="$2"
                shift 2
                ;;
            -p|--password-file)
                password_file="$2"
                shift 2
                ;;
            -r|--rekor-url)
                rekor_url="$2"
                REKOR_URL="$2"
                shift 2
                ;;
            -y|--yes)
                yes_flag=true
                shift
                ;;
            -h|--help)
                usage
                exit 0
                ;;
            *)
                error "Unknown option: $1"
                ;;
        esac
    done
    
    install_cosign
    
    case "${command}" in
        generate-key)
            generate_key
            ;;
        sign)
            if [[ -z "${image}" ]]; then
                error "Image is required for sign command"
            fi
            sign_image "${image}" "${key}" "${password_file}" "${yes_flag}"
            ;;
        verify)
            if [[ -z "${image}" ]]; then
                error "Image is required for verify command"
            fi
            verify_image "${image}" "${key}" "${yes_flag}"
            ;;
        verify-attestation)
            if [[ -z "${image}" ]]; then
                error "Image is required for verify-attestation command"
            fi
            verify_attestation "${image}" "${key}"
            ;;
        triangulate)
            if [[ -z "${image}" ]]; then
                error "Image is required for triangulate command"
            fi
            triangulate_signatures "${image}"
            ;;
        *)
            error "Unknown command: ${command}"
            ;;
    esac
}

main "$@"