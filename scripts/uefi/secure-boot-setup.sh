#!/usr/bin/env bash
#
# Secure Boot setup: shim + MOK enrollment for RUSTOS
# Generates MOK keys, builds shim, signs bootloaders/kernels
#

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$(dirname "$(dirname "$SCRIPT_DIR")")")"
WORK_DIR="${WORK_DIR:-${PROJECT_ROOT}/target/bootloader/work}"
MOK_DIR="${MOK_DIR:-${WORK_DIR}/mok}"
SHIM_DIR="${SHIM_DIR:-${WORK_DIR}/shim}"
DIST_DIR="${DIST_DIR:-${PROJECT_ROOT}/dist/boot/grub/uefi}"

# Key parameters
KEY_SIZE="${KEY_SIZE:-4096}"
VALIDITY_DAYS="${VALIDITY_DAYS:-3650}"  # 10 years
CN="${CN:-RUSTOS Secure Boot}"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
die() { log_error "$*"; exit 1; }

require_cmd() {
    command -v "$1" >/dev/null 2>&1 || die "Required command '$1' not found"
}

check_uefi_secure_boot() {
    log_info "Checking UEFI Secure Boot status..."

    if [[ ! -d /sys/firmware/efi ]]; then
        log_warn "System not booted in UEFI mode"
        return 1
    fi

    if command -v mokutil >/dev/null 2>&1; then
        local sb_state=$(mokutil --sb-state 2>/dev/null | awk '{print $2}' || echo "unknown")
        log_info "Secure Boot state: ${sb_state}"
    else
        log_warn "mokutil not available"
    fi

    return 0
}

generate_mok_keys() {
    log_info "Generating MOK (Machine Owner Key) for Secure Boot..."

    mkdir -p "${MOK_DIR}"

    # Check if keys already exist
    if [[ -f "${MOK_DIR}/MOK.priv" && "${FORCE:-false}" != "true" ]]; then
        log_warn "MOK keys already exist in ${MOK_DIR}. Use FORCE=true to overwrite."
        return 0
    fi

    # Generate private key and self-signed certificate
    log_info "Generating RSA ${KEY_SIZE}-bit key and self-signed certificate (${VALIDITY_DAYS} days)..."
    openssl req -newkey "rsa:${KEY_SIZE}" -nodes \
        -keyout "${MOK_DIR}/MOK.priv" \
        -subj "/CN=${CN}" \
        -x509 -days "${VALIDITY_DAYS}" \
        -out "${MOK_DIR}/MOK.pem" \
        -addext "basicConstraints=critical,CA:FALSE" \
        -addext "keyUsage=digitalSignature" \
        -addext "extendedKeyUsage=codeSigning,1.3.6.1.4.1.311.10.3.1" 2>/dev/null || \
        die "Failed to generate MOK key"

    # Set restrictive permissions
    chmod 600 "${MOK_DIR}/MOK.priv"
    chmod 644 "${MOK_DIR}/MOK.pem"

    # Generate DER format for MOK enrollment
    log_info "Generating DER certificate for MOK enrollment..."
    openssl x509 -in "${MOK_DIR}/MOK.pem" -outform der -out "${MOK_DIR}/MOK.der" || \
        die "Failed to convert to DER"

    # Generate public key for kernel module signing
    log_info "Extracting public key..."
    openssl x509 -in "${MOK_DIR}/MOK.pem" -pubkey -noout > "${MOK_DIR}/MOK.pub" || \
        die "Failed to extract public key"

    # Generate .cer (alternative DER name)
    cp "${MOK_DIR}/MOK.der" "${MOK_DIR}/MOK.cer"

    # Generate EFI Signature List (.esl) if tools available
    if command -v cert-to-efi-sig-list >/dev/null 2>&1; then
        log_info "Generating EFI Signature List..."
        cert-to-efi-sig-list -g "$(uuidgen)" "${MOK_DIR}/MOK.pem" "${MOK_DIR}/MOK.esl" 2>/dev/null || \
            log_warn "Failed to generate EFI Signature List"

        # Generate authenticated variable (.auth) for KeyTool
        if command -v sign-efi-sig-list >/dev/null 2>&1 && [[ -f "${MOK_DIR}/MOK.esl" ]]; then
            log_info "Generating authenticated variable for KeyTool..."
            sign-efi-sig-list -t "$(date --date='1 second' +'%Y-%m-%d %H:%M:%S')" \
                -k "${MOK_DIR}/MOK.priv" -c "${MOK_DIR}/MOK.pem" \
                db "${MOK_DIR}/MOK.esl" "${MOK_DIR}/MOK.auth" 2>/dev/null || \
                log_warn "Failed to generate authenticated variable"
        fi
    fi

    # Generate PKCS#7 for kernel signing (alternative format)
    openssl crl2pkcs7 -nocrl -certfile "${MOK_DIR}/MOK.pem" -outform DER -out "${MOK_DIR}/MOK.p7b" 2>/dev/null || true

    log_success "MOK keys generated in ${MOK_DIR}"
    ls -la "${MOK_DIR}/"
}

build_shim() {
    log_info "Building shim for Secure Boot..."

    mkdir -p "${SHIM_DIR}"

    # Check for shim source or binary
    local shim_paths=(
        "/usr/share/shim"
        "/usr/lib/shim"
        "/boot/efi/EFI/BOOT"
        "/usr/libexec/shim"
    )

    local shim_src=""
    for path in "${shim_paths[@]}"; do
        if [[ -f "${path}/shimx64.efi" || -f "${path}/shimx64.efi.signed" ]]; then
            shim_src="${path}"
            break
        fi
    done

    if [[ -n "${shim_src}" ]]; then
        log_info "Found shim at ${shim_src}"

        local shim_efi="${shim_src}/shimx64.efi"
        local shim_efi_signed="${shim_src}/shimx64.efi.signed"
        local mm_efi="${shim_src}/mmx64.efi"
        local fb_efi="${shim_src}/fbx64.efi"

        if [[ -f "${shim_efi_signed}" ]]; then
            cp "${shim_efi_signed}" "${SHIM_DIR}/shimx64.efi"
            log_success "Using pre-signed shim"
        elif [[ -f "${shim_efi}" ]]; then
            # Sign shim with MOK key if we have it
            if [[ -f "${MOK_DIR}/MOK.priv" && -f "${MOK_DIR}/MOK.pem" ]]; then
                log_info "Signing shim with MOK key..."
                if command -v sbsign >/dev/null 2>&1; then
                    sbsign --key "${MOK_DIR}/MOK.priv" --cert "${MOK_DIR}/MOK.pem" \
                        --output "${SHIM_DIR}/shimx64.efi" "${shim_efi}" 2>/dev/null || \
                        log_warn "sbsign failed, using unsigned shim"
                else
                    log_warn "sbsign not available, using unsigned shim"
                fi
            else
                cp "${shim_efi}" "${SHIM_DIR}/shimx64.efi"
                log_warn "MOK keys not found, using unsigned shim"
            fi
        fi

        # Copy MokManager and fallback
        [[ -f "${mm_efi}" ]] && cp "${mm_efi}" "${SHIM_DIR}/mmx64.efi"
        [[ -f "${fb_efi}" ]] && cp "${fb_efi}" "${SHIM_DIR}/fbx64.efi"

    else
        log_warn "Shim not found in standard locations."
        log_info "Install shim package (e.g., 'sudo apt install shim-signed' or 'sudo dnf install shim-x64')"
        log_info "Or download from: https://github.com/rhboot/shim/releases"
    fi

    # Copy MOK certificate to shim directory
    if [[ -f "${MOK_DIR}/MOK.der" ]]; then
        cp "${MOK_DIR}/MOK.der" "${SHIM_DIR}/"
    fi

    # Create shim.cfg for chainloading GRUB
    cat > "${SHIM_DIR}/shim.cfg" << 'SHIMEOF'
# shim.cfg - Shim configuration for RUSTOS Secure Boot
# This file is embedded in shimx64.efi or placed alongside it

# Enable/Disable shim features (0=disabled, 1=enabled)
ALLOW_UNSIGNED=0
VERIFY_KERNEL=1
VERIFY_INITRD=1
VERIFY_MODULE=1
REQUIRE_TRUSTED_CHAIN=1
FALLBACK_TO_MOK=1

# Bootloader chainloading
LOADER_PATH_1=\EFI\BOOT\grubx64.efi
LOADER_PATH_2=\EFI\BOOT\systemd-bootx64.efi
LOADER_PATH_3=\EFI\Microsoft\Boot\bootmgfw.efi

# MOK Manager path
MOK_MANAGER_PATH=\EFI\BOOT\mmx64.efi

# RUSTOS specific
RUSTOS_CERT_PATH=\EFI\RUSTOS\kernel.cer
KERNEL_PATTERN=vmlinuz-rustos*
SHIMEOF

    log_success "Shim prepared in ${SHIM_DIR}"
}

sign_bootloader() {
    log_info "Signing GRUB UEFI bootloader..."

    local grub_efi="${DIST_DIR}/grubx64.efi"

    if [[ ! -f "${grub_efi}" ]]; then
        log_warn "GRUB EFI not found at ${grub_efi}. Run build-grub-efi.sh first."
        return 0
    fi

    if [[ ! -f "${MOK_DIR}/MOK.priv" || ! -f "${MOK_DIR}/MOK.pem" ]]; then
        log_warn "MOK keys not found. Run with --generate-keys first."
        return 0
    fi

    if ! command -v sbsign >/dev/null 2>&1; then
        log_warn "sbsign not available. Install sbsigntools package."
        return 0
    fi

    log_info "Signing ${grub_efi}..."
    sbsign --key "${MOK_DIR}/MOK.priv" --cert "${MOK_DIR}/MOK.pem" \
        --output "${grub_efi}.signed" "${grub_efi}" 2>/dev/null && \
        mv "${grub_efi}.signed" "${grub_efi}" && \
        log_success "GRUB UEFI signed" || \
        log_warn "GRUB UEFI signing failed"

    # Also sign modular grub.efi if present
    local modular_grub="${DIST_DIR}/modular/boot/grub/grub.efi"
    if [[ -f "${modular_grub}" ]]; then
        log_info "Signing modular GRUB..."
        sbsign --key "${MOK_DIR}/MOK.priv" --cert "${MOK_DIR}/MOK.pem" \
            --output "${modular_grub}.signed" "${modular_grub}" 2>/dev/null && \
            mv "${modular_grub}.signed" "${modular_grub}" && \
            log_success "Modular GRUB signed" || \
            log_warn "Modular GRUB signing failed"
    fi
}

sign_kernel_and_initrd() {
    log_info "Signing kernel and initramfs..."

    local kernel="${DIST_DIR}/../vmlinuz-rustos"
    local initrd="${DIST_DIR}/../initramfs-rustos.img"

    # Check common locations
    for k in "${PROJECT_ROOT}/target/kernel/vmlinuz-rustos" \
             "${PROJECT_ROOT}/dist/boot/vmlinuz-rustos" \
             "/boot/vmlinuz-rustos"; do
        if [[ -f "${k}" ]]; then
            kernel="${k}"
            break
        fi
    done

    for i in "${PROJECT_ROOT}/target/initramfs/initramfs-rustos.img" \
             "${PROJECT_ROOT}/dist/boot/initramfs-rustos.img" \
             "/boot/initramfs-rustos.img"; do
        if [[ -f "${i}" ]]; then
            initrd="${i}"
            break
        fi
    done

    if [[ ! -f "${kernel}" ]]; then
        log_warn "Kernel not found. Skipping kernel signing."
        return 0
    fi

    if [[ ! -f "${MOK_DIR}/MOK.priv" || ! -f "${MOK_DIR}/MOK.pem" ]]; then
        log_warn "MOK keys not found. Skipping signing."
        return 0
    fi

    if ! command -v sbsign >/dev/null 2>&1; then
        log_warn "sbsign not available. Skipping signing."
        return 0
    fi

    # Sign kernel
    log_info "Signing kernel: ${kernel}"
    sbsign --key "${MOK_DIR}/MOK.priv" --cert "${MOK_DIR}/MOK.pem" \
        --output "${kernel}.signed" "${kernel}" 2>/dev/null && \
        mv "${kernel}.signed" "${kernel}" && \
        log_success "Kernel signed" || \
        log_warn "Kernel signing failed"

    # Sign initramfs (if using unified kernel image approach)
    if [[ -f "${initrd}" ]]; then
        log_info "Signing initramfs: ${initrd}"
        sbsign --key "${MOK_DIR}/MOK.priv" --cert "${MOK_DIR}/MOK.pem" \
            --output "${initrd}.signed" "${initrd}" 2>/dev/null && \
            mv "${initrd}.signed" "${initrd}" && \
            log_success "Initramfs signed" || \
            log_warn "Initramfs signing failed"
    fi
}

enroll_mok() {
    log_info "Enrolling MOK in UEFI firmware..."

    if [[ ! -f "${MOK_DIR}/MOK.der" ]]; then
        die "MOK.der not found. Run with --generate-keys first."
    fi

    if ! command -v mokutil >/dev/null 2>&1; then
        die "mokutil not available. Install mokutil package."
    fi

    if [[ ! -d /sys/firmware/efi ]]; then
        die "System not booted in UEFI mode"
    fi

    log_info "Requesting MOK enrollment..."
    log_warn "You will be prompted for a one-time password."
    log_warn "After reboot, complete enrollment in MokManager (blue screen)."

    mokutil --import "${MOK_DIR}/MOK.der" || die "Failed to enroll MOK"

    log_success "MOK enrollment requested!"
    echo
    echo "=== NEXT STEPS ==="
    echo "1. Reboot the system"
    echo "2. MokManager (blue screen) will appear"
    echo "3. Select 'Enroll MOK' -> 'Continue' -> 'Yes'"
    echo "4. Enter the one-time password you just set"
    echo "5. Select 'Reboot'"
    echo
    echo "After reboot, verify with: $0 --verify-mok"
}

verify_mok() {
    log_info "Verifying MOK enrollment..."

    if [[ ! -f "${MOK_DIR}/MOK.der" ]]; then
        die "MOK.der not found"
    fi

    if ! command -v mokutil >/dev/null 2>&1; then
        die "mokutil not available"
    fi

    # Get hash of our MOK
    local our_hash=$(openssl x509 -in "${MOK_DIR}/MOK.der" -inform der -noout -fingerprint -sha256 2>/dev/null | cut -d= -f2 | tr -d ':' | tr '[:upper:]' '[:lower:]')

    if [[ -z "${our_hash}" ]]; then
        die "Could not compute hash of MOK.der"
    fi

    log_info "Our MOK SHA256: ${our_hash}"

    # Check enrolled MOKs
    local enrolled=$(mokutil --list-enrolled 2>/dev/null | grep -i "${our_hash}" || true)

    if [[ -n "${enrolled}" ]]; then
        log_success "MOK IS ENROLLED!"
        echo "${enrolled}"
        return 0
    else
        log_warn "MOK is NOT enrolled"
        echo "Run $0 --enroll-mok to enroll"
        return 1
    fi
}

deploy_secure_boot() {
    log_info "Deploying Secure Boot artifacts to distribution..."

    mkdir -p "${DIST_DIR}/EFI/BOOT"
    mkdir -p "${DIST_DIR}/EFI/RUSTOS"

    # Copy shim
    if [[ -f "${SHIM_DIR}/shimx64.efi" ]]; then
        cp "${SHIM_DIR}/shimx64.efi" "${DIST_DIR}/EFI/BOOT/"
        log_success "Deployed shimx64.efi"
    fi

    if [[ -f "${SHIM_DIR}/mmx64.efi" ]]; then
        cp "${SHIM_DIR}/mmx64.efi" "${DIST_DIR}/EFI/BOOT/"
        log_success "Deployed mmx64.efi (MokManager)"
    fi

    if [[ -f "${SHIM_DIR}/fbx64.efi" ]]; then
        cp "${SHIM_DIR}/fbx64.efi" "${DIST_DIR}/EFI/BOOT/"
        log_success "Deployed fbx64.efi (fallback)"
    fi

    if [[ -f "${SHIM_DIR}/shim.cfg" ]]; then
        cp "${SHIM_DIR}/shim.cfg" "${DIST_DIR}/EFI/BOOT/"
        log_success "Deployed shim.cfg"
    fi

    if [[ -f "${MOK_DIR}/MOK.der" ]]; then
        cp "${MOK_DIR}/MOK.der" "${DIST_DIR}/EFI/BOOT/"
        cp "${MOK_DIR}/MOK.der" "${DIST_DIR}/EFI/RUSTOS/"
        log_success "Deployed MOK.der"
    fi

    if [[ -f "${MOK_DIR}/MOK.pub" ]]; then
        cp "${MOK_DIR}/MOK.pub" "${DIST_DIR}/EFI/RUSTOS/kernel.pub"
        log_success "Deployed kernel.pub (for GRUB trust)"
    fi
}

main() {
    local action="${1:-all}"

    case "${action}" in
        --generate-keys|--gen-keys)
            require_cmd openssl
            generate_mok_keys
            ;;
        --build-shim)
            require_cmd cp
            build_shim
            ;;
        --sign-bootloader)
            require_cmd sbsign
            sign_bootloader
            ;;
        --sign-kernel)
            require_cmd sbsign
            sign_kernel_and_initrd
            ;;
        --enroll-mok)
            require_cmd mokutil
            enroll_mok
            ;;
        --verify-mok)
            require_cmd mokutil
            require_cmd openssl
            verify_mok
            ;;
        --deploy)
            deploy_secure_boot
            ;;
        --check)
            check_uefi_secure_boot
            ;;
        all)
            require_cmd openssl
            require_cmd cp
            check_uefi_secure_boot
            generate_mok_keys
            build_shim
            sign_bootloader
            sign_kernel_and_initrd
            deploy_secure_boot
            log_success "Secure Boot setup complete!"
            echo ""
            echo "Next steps:"
            echo "  1. Run '$0 --enroll-mok' to enroll MOK in firmware"
            echo "  2. Reboot and complete enrollment in MokManager"
            echo "  3. Run '$0 --verify-mok' to confirm enrollment"
            ;;
        *)
            cat << EOF
Usage: $0 [ACTION]

Secure Boot setup for RUSTOS (shim + MOK enrollment)

ACTIONS:
    all                    Generate keys, build shim, sign bootloader/kernel, deploy (default)
    --generate-keys        Generate MOK keys only
    --build-shim           Build/prepare shim only
    --sign-bootloader      Sign GRUB UEFI binary only
    --sign-kernel          Sign kernel and initramfs only
    --enroll-mok           Enroll MOK in UEFI firmware (requires reboot)
    --verify-mok           Verify MOK is enrolled
    --deploy               Deploy Secure Boot artifacts to dist
    --check                Check UEFI Secure Boot status

ENVIRONMENT:
    MOK_DIR                MOK keys directory (default: target/bootloader/work/mok)
    SHIM_DIR               Shim directory (default: target/bootloader/work/shim)
    DIST_DIR               Distribution directory (default: dist/boot/grub/uefi)
    KEY_SIZE               RSA key size (default: 4096)
    VALIDITY_DAYS          Certificate validity (default: 3650)
    CN                     Common Name (default: RUSTOS Secure Boot)
    FORCE                  Overwrite existing keys (default: false)

EXAMPLES:
    $0                                    # Full setup
    $0 --generate-keys                    # Just generate keys
    $0 --enroll-mok                       # Enroll in firmware
    $0 --verify-mok                       # Check enrollment
    FORCE=true $0 --generate-keys         # Regenerate keys
EOF
            exit 1
            ;;
    esac
}

main "$@"