#!/bin/bash
# Locale Generation Script for rustOS
# Generates glibc locales using localedef

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() {
    echo -e "${BLUE}[locale-gen]${NC} $*"
}

success() {
    echo -e "${GREEN}[locale-gen]${NC} $*"
}

warn() {
    echo -e "${YELLOW}[locale-gen]${NC} $*"
}

error() {
    echo -e "${RED}[locale-gen]${NC} $*" >&2
}

# Configuration
LOCALE_GEN_FILE="/etc/locale.gen"
LOCALE_CONF_FILE="/etc/locale.conf"
LOCALE_ARCHIVE="/usr/lib/locale/locale-archive"
SOURCE_DIR="/usr/share/i18n/locales"
CHARMAP_DIR="/usr/share/i18n/charmaps"
OUTPUT_DIR="/usr/lib/locale"

# Default locales (matching locale-gen.toml)
DEFAULT_LOCALES=(
    "en_US.UTF-8"
    "en_GB.UTF-8"
    "en_CA.UTF-8"
    "en_AU.UTF-8"
    "en_NZ.UTF-8"
    "en_IE.UTF-8"
    "en_ZA.UTF-8"
    "en_IN.UTF-8"
    "en_SG.UTF-8"
    "en_HK.UTF-8"
    "ar_SA.UTF-8"
    "ar_AE.UTF-8"
    "ar_EG.UTF-8"
    "ar_DZ.UTF-8"
    "ar_MA.UTF-8"
    "ar_TN.UTF-8"
    "ar_LY.UTF-8"
    "ar_JO.UTF-8"
    "ar_LB.UTF-8"
    "ar_SY.UTF-8"
    "ar_IQ.UTF-8"
    "ar_KW.UTF-8"
    "ar_QA.UTF-8"
    "ar_BH.UTF-8"
    "ar_OM.UTF-8"
    "ar_YE.UTF-8"
    "ar_PS.UTF-8"
    "zh_CN.UTF-8"
    "zh_TW.UTF-8"
    "zh_HK.UTF-8"
    "zh_SG.UTF-8"
    "zh_MO.UTF-8"
    "cs_CZ.UTF-8"
    "da_DK.UTF-8"
    "nl_NL.UTF-8"
    "nl_BE.UTF-8"
    "fi_FI.UTF-8"
    "fr_FR.UTF-8"
    "fr_CA.UTF-8"
    "fr_BE.UTF-8"
    "fr_CH.UTF-8"
    "fr_LU.UTF-8"
    "de_DE.UTF-8"
    "de_AT.UTF-8"
    "de_CH.UTF-8"
    "de_BE.UTF-8"
    "de_LU.UTF-8"
    "de_LI.UTF-8"
    "el_GR.UTF-8"
    "he_IL.UTF-8"
    "hi_IN.UTF-8"
    "hu_HU.UTF-8"
    "id_ID.UTF-8"
    "it_IT.UTF-8"
    "it_CH.UTF-8"
    "ja_JP.UTF-8"
    "ko_KR.UTF-8"
    "nb_NO.UTF-8"
    "nn_NO.UTF-8"
    "pl_PL.UTF-8"
    "pt_PT.UTF-8"
    "pt_BR.UTF-8"
    "ro_RO.UTF-8"
    "ru_RU.UTF-8"
    "ru_UA.UTF-8"
    "sk_SK.UTF-8"
    "sl_SI.UTF-8"
    "es_ES.UTF-8"
    "es_MX.UTF-8"
    "es_AR.UTF-8"
    "es_CO.UTF-8"
    "es_PE.UTF-8"
    "es_VE.UTF-8"
    "es_CL.UTF-8"
    "es_EC.UTF-8"
    "es_GT.UTF-8"
    "es_CU.UTF-8"
    "es_BO.UTF-8"
    "es_DO.UTF-8"
    "es_HN.UTF-8"
    "es_PY.UTF-8"
    "es_SV.UTF-8"
    "es_NI.UTF-8"
    "es_CR.UTF-8"
    "es_PA.UTF-8"
    "es_UY.UTF-8"
    "es_PR.UTF-8"
    "es_US.UTF-8"
    "sv_SE.UTF-8"
    "sv_FI.UTF-8"
    "th_TH.UTF-8"
    "tr_TR.UTF-8"
    "tr_CY.UTF-8"
    "uk_UA.UTF-8"
    "vi_VN.UTF-8"
)

# Parse locale.gen file
parse_locale_gen() {
    local file="${1:-$LOCALE_GEN_FILE}"
    local locales=()
    
    if [[ ! -f "$file" ]]; then
        warn "Locale gen file not found: $file, using defaults"
        printf '%s\n' "${DEFAULT_LOCALES[@]}"
        return
    fi
    
    while IFS= read -r line; do
        line="${line%%#*}"  # Remove comments
        line="${line// /}"  # Remove spaces
        line="${line//	/}" # Remove tabs
        if [[ -n "$line" ]]; then
            locales+=("$line")
        fi
    done < "$file"
    
    if [[ ${#locales[@]} -eq 0 ]]; then
        warn "No locales found in $file, using defaults"
        printf '%s\n' "${DEFAULT_LOCALES[@]}"
    else
        printf '%s\n' "${locales[@]}"
    fi
}

# Generate a single locale
generate_locale() {
    local locale="$1"
    local charmap="${2:-UTF-8}"
    local output_dir="${3:-$OUTPUT_DIR}"
    
    # Parse locale name (e.g., en_US.UTF-8 -> en_US, UTF-8)
    local lang="${locale%.*}"
    local encoding="${locale#*.}"
    
    if [[ "$lang" == "$locale" ]]; then
        encoding="UTF-8"
    fi
    
    local locale_dir="$output_dir/$locale"
    
    # Check if already generated
    if [[ -d "$locale_dir" && -f "$locale_dir/LC_CTYPE" ]]; then
        log "Locale $locale already exists, skipping"
        return 0
    fi
    
    log "Generating locale: $locale ($lang, $encoding)"
    
    # Find locale source file
    local source_file=""
    for ext in "" ".src"; do
        if [[ -f "$SOURCE_DIR/$lang$ext" ]]; then
            source_file="$SOURCE_DIR/$lang$ext"
            break
        fi
    done
    
    if [[ -z "$source_file" ]]; then
        # Try with just language code
        local lang_code="${lang%%_*}"
        for ext in "" ".src"; do
            if [[ -f "$SOURCE_DIR/$lang_code$ext" ]]; then
                source_file="$SOURCE_DIR/$lang_code$ext"
                break
            fi
        fi
    fi
    
    if [[ -z "$source_file" ]]; then
        warn "Source file not found for $lang, trying generic"
        source_file="$SOURCE_DIR/$lang"
    fi
    
    # Find charmap
    local charmap_file="$CHARMAP_DIR/$encoding.gz"
    if [[ ! -f "$charmap_file" ]]; then
        charmap_file="$CHARMAP_DIR/$encoding"
    fi
    
    if [[ ! -f "$charmap_file" ]]; then
        warn "Charmap not found for $encoding, using UTF-8"
        charmap_file="$CHARMAP_DIR/UTF-8.gz"
        encoding="UTF-8"
    fi
    
    # Generate locale
    mkdir -p "$locale_dir"
    
    if localedef --quiet --no-archive -f "$encoding" -i "$source_file" "$locale_dir"; then
        success "Generated $locale"
        return 0
    else
        error "Failed to generate $locale"
        rm -rf "$locale_dir"
        return 1
    fi
}

# Generate all locales
generate_all() {
    local locales=()
    while IFS= read -r line; do
        [[ -n "$line" ]] && locales+=("$line")
    done < <(parse_locale_gen)
    
    log "Generating ${#locales[@]} locales..."
    
    local success=0
    local failed=0
    
    for locale in "${locales[@]}"; do
        if generate_locale "$locale"; then
            ((success++))
        else
            ((failed++))
        fi
    done
    
    log "Generation complete: $success succeeded, $failed failed"
    
    if [[ $failed -gt 0 ]]; then
        return 1
    fi
}

# Build locale archive
build_archive() {
    log "Building locale archive..."
    
    if build-locale-archive --quiet 2>/dev/null; then
        success "Locale archive built at $LOCALE_ARCHIVE"
    elif localedef --quiet --archive-dir "$OUTPUT_DIR" --add-to-archive 2>/dev/null; then
        success "Locale archive built (fallback method)"
    else
        warn "Could not build locale archive, locales available individually"
    fi
}

# Create locale.conf
create_locale_conf() {
    local lang="${1:-en_US.UTF-8}"
    local file="${2:-$LOCALE_CONF_FILE}"
    
    log "Creating locale.conf with LANG=$lang"
    
    cat > "$file" << EOF
# rustOS system locale configuration
# Generated by locale-gen.sh on $(date)

LANG=$lang
LC_MESSAGES=$lang
LC_COLLATE=$lang
LC_CTYPE=$lang
LC_NUMERIC=$lang
LC_TIME=$lang
LC_MONETARY=$lang
LC_PAPER=$lang
LC_NAME=$lang
LC_ADDRESS=$lang
LC_TELEPHONE=$lang
LC_MEASUREMENT=$lang
LC_IDENTIFICATION=$lang
LC_ALL=
EOF
    
    success "Created $file"
}

# Create locale.gen
create_locale_gen() {
    local file="${1:-$LOCALE_GEN_FILE}"
    
    log "Creating locale.gen..."
    
    cat > "$file" << 'EOF'
# rustOS locale configuration
# Uncomment locales to generate
# Generated by locale-gen.sh

en_US.UTF-8 UTF-8
en_GB.UTF-8 UTF-8
en_CA.UTF-8 UTF-8
en_AU.UTF-8 UTF-8
en_NZ.UTF-8 UTF-8
en_IE.UTF-8 UTF-8
en_ZA.UTF-8 UTF-8
en_IN.UTF-8 UTF-8
en_SG.UTF-8 UTF-8
en_HK.UTF-8 UTF-8
ar_SA.UTF-8 UTF-8
ar_AE.UTF-8 UTF-8
ar_EG.UTF-8 UTF-8
ar_DZ.UTF-8 UTF-8
ar_MA.UTF-8 UTF-8
ar_TN.UTF-8 UTF-8
ar_LY.UTF-8 UTF-8
ar_JO.UTF-8 UTF-8
ar_LB.UTF-8 UTF-8
ar_SY.UTF-8 UTF-8
ar_IQ.UTF-8 UTF-8
ar_KW.UTF-8 UTF-8
ar_QA.UTF-8 UTF-8
ar_BH.UTF-8 UTF-8
ar_OM.UTF-8 UTF-8
ar_YE.UTF-8 UTF-8
ar_PS.UTF-8 UTF-8
zh_CN.UTF-8 UTF-8
zh_TW.UTF-8 UTF-8
zh_HK.UTF-8 UTF-8
zh_SG.UTF-8 UTF-8
zh_MO.UTF-8 UTF-8
cs_CZ.UTF-8 UTF-8
da_DK.UTF-8 UTF-8
nl_NL.UTF-8 UTF-8
nl_BE.UTF-8 UTF-8
fi_FI.UTF-8 UTF-8
fr_FR.UTF-8 UTF-8
fr_CA.UTF-8 UTF-8
fr_BE.UTF-8 UTF-8
fr_CH.UTF-8 UTF-8
fr_LU.UTF-8 UTF-8
de_DE.UTF-8 UTF-8
de_AT.UTF-8 UTF-8
de_CH.UTF-8 UTF-8
de_BE.UTF-8 UTF-8
de_LU.UTF-8 UTF-8
de_LI.UTF-8 UTF-8
el_GR.UTF-8 UTF-8
he_IL.UTF-8 UTF-8
hi_IN.UTF-8 UTF-8
hu_HU.UTF-8 UTF-8
id_ID.UTF-8 UTF-8
it_IT.UTF-8 UTF-8
it_CH.UTF-8 UTF-8
ja_JP.UTF-8 UTF-8
ko_KR.UTF-8 UTF-8
nb_NO.UTF-8 UTF-8
nn_NO.UTF-8 UTF-8
pl_PL.UTF-8 UTF-8
pt_PT.UTF-8 UTF-8
pt_BR.UTF-8 UTF-8
ro_RO.UTF-8 UTF-8
ru_RU.UTF-8 UTF-8
ru_UA.UTF-8 UTF-8
sk_SK.UTF-8 UTF-8
sl_SI.UTF-8 UTF-8
es_ES.UTF-8 UTF-8
es_MX.UTF-8 UTF-8
es_AR.UTF-8 UTF-8
es_CO.UTF-8 UTF-8
es_PE.UTF-8 UTF-8
es_VE.UTF-8 UTF-8
es_CL.UTF-8 UTF-8
es_EC.UTF-8 UTF-8
es_GT.UTF-8 UTF-8
es_CU.UTF-8 UTF-8
es_BO.UTF-8 UTF-8
es_DO.UTF-8 UTF-8
es_HN.UTF-8 UTF-8
es_PY.UTF-8 UTF-8
es_SV.UTF-8 UTF-8
es_NI.UTF-8 UTF-8
es_CR.UTF-8 UTF-8
es_PA.UTF-8 UTF-8
es_UY.UTF-8 UTF-8
es_PR.UTF-8 UTF-8
es_US.UTF-8 UTF-8
sv_SE.UTF-8 UTF-8
sv_FI.UTF-8 UTF-8
th_TH.UTF-8 UTF-8
tr_TR.UTF-8 UTF-8
tr_CY.UTF-8 UTF-8
uk_UA.UTF-8 UTF-8
vi_VN.UTF-8 UTF-8
EOF
    
    success "Created $file"
}

# Validate locales
validate_locales() {
    log "Validating generated locales..."
    
    local locales=()
    while IFS= read -r line; do
        [[ -n "$line" ]] && locales+=("$line")
    done < <(parse_locale_gen)
    
    local errors=0
    
    for locale in "${locales[@]}"; do
        local locale_dir="$OUTPUT_DIR/$locale"
        if [[ ! -d "$locale_dir" ]]; then
            error "Locale directory missing: $locale_dir"
            ((errors++))
            continue
        fi
        
        # Check essential categories
        for cat in LC_CTYPE LC_MESSAGES LC_COLLATE; do
            if [[ ! -f "$locale_dir/$cat" ]]; then
                error "Missing $cat for $locale"
                ((errors++))
            fi
        done
    done
    
    # Test locale command
    if locale -a | grep -q "en_US.utf8"; then
        success "locale -a works"
    else
        warn "locale -a may not show generated locales"
    fi
    
    if [[ $errors -eq 0 ]]; then
        success "All locales validated"
    else
        error "$errors validation errors"
        return 1
    fi
}

# Create profile.d script
create_profile_script() {
    local file="/etc/profile.d/locale.sh"
    
    log "Creating profile script: $file"
    
    cat > "$file" << 'EOF'
# rustOS locale environment
# Source this file to set locale environment variables

# Use system locale.conf if available
if [[ -f /etc/locale.conf ]]; then
    export $(grep -v '^#' /etc/locale.conf | xargs -d '\n' -I {} echo {}) 2>/dev/null || true
fi

# Fallback to default
export LANG="${LANG:-en_US.UTF-8}"
export LC_MESSAGES="${LC_MESSAGES:-$LANG}"
export LC_COLLATE="${LC_COLLATE:-$LANG}"
export LC_CTYPE="${LC_CTYPE:-$LANG}"
export LC_NUMERIC="${LC_NUMERIC:-$LANG}"
export LC_TIME="${LC_TIME:-$LANG}"
export LC_MONETARY="${LC_MONETARY:-$LANG}"
export LC_PAPER="${LC_PAPER:-$LANG}"
export LC_NAME="${LC_NAME:-$LANG}"
export LC_ADDRESS="${LC_ADDRESS:-$LANG}"
export LC_TELEPHONE="${LC_TELEPHONE:-$LANG}"
export LC_MEASUREMENT="${LC_MEASUREMENT:-$LANG}"
export LC_IDENTIFICATION="${LC_IDENTIFICATION:-$LANG}"
export LC_ALL="${LC_ALL:-}"
EOF
    
    success "Created $file"
}

# Create mkiso overlay
create_overlay() {
    log "Creating mkiso overlay for locales..."
    
    local overlay_dir="$PROJECT_ROOT/i18n/mkiso-overlay"
    local locale_overlay="$overlay_dir/usr/lib/locale"
    local etc_overlay="$overlay_dir/etc"
    
    mkdir -p "$locale_overlay"
    mkdir -p "$etc_overlay"
    
    # Copy locale archive
    if [[ -f "$LOCALE_ARCHIVE" ]]; then
        cp "$LOCALE_ARCHIVE" "$locale_overlay/"
        log "Copied locale archive"
    fi
    
    # Copy individual locale directories
    local locales=()
    while IFS= read -r line; do
        [[ -n "$line" ]] && locales+=("$line")
    done < <(parse_locale_gen)
    
    for locale in "${locales[@]}"; do
        local src="$OUTPUT_DIR/$locale"
        local dst="$locale_overlay/$locale"
        if [[ -d "$src" ]]; then
            cp -r "$src" "$dst"
        fi
    done
    
    # Copy config files
    cp "$LOCALE_GEN_FILE" "$etc_overlay/locale.gen"
    cp "$LOCALE_CONF_FILE" "$etc_overlay/locale.conf"
    cp "/etc/profile.d/locale.sh" "$overlay_dir/etc/profile.d/locale.sh"
    
    success "Locale overlay created at $overlay_dir"
}

# Install locale packages
install_packages() {
    local distro
    if [[ -f /etc/os-release ]]; then
        . /etc/os-release
        distro="$ID"
    elif [[ -f /etc/void-release ]]; then
        distro="void"
    else
        distro="unknown"
    fi
    
    log "Installing locale packages for $distro..."
    
    case "$distro" in
        void)
            xbps-install -Sy glibc-locales glibc-binary-locales
            ;;
        arch)
            pacman -Sy --noconfirm glibc
            ;;
        debian|ubuntu)
            apt-get update
            apt-get install -y locales glibc-locales
            ;;
        fedora)
            dnf install -y glibc-all-langpacks
            ;;
        alpine)
            apk add musl-locales musl-locales-lang
            ;;
        *)
            warn "Unknown distribution, skipping package installation"
            ;;
    esac
}

# Main
main() {
    local action="${1:-all}"
    local lang="${2:-en_US.UTF-8}"
    
    case "$action" in
        install)
            install_packages
            ;;
        generate)
            generate_all
            build_archive
            validate_locales
            ;;
        config)
            create_locale_gen
            create_locale_conf "$lang"
            create_profile_script
            ;;
        archive)
            build_archive
            ;;
        validate)
            validate_locales
            ;;
        overlay)
            create_overlay
            ;;
        all)
            install_packages
            create_locale_gen
            create_locale_conf "$lang"
            create_profile_script
            generate_all
            build_archive
            validate_locales
            create_overlay
            ;;
        *)
            echo "Usage: $0 {install|generate|config|archive|validate|overlay|all} [lang]"
            exit 1
            ;;
    esac
}

main "$@"