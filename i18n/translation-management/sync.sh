#!/bin/bash
# Translation Synchronization Script for rustOS
# Syncs translations between Weblate, Crowdin, and local repository

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
CONFIG_DIR="$SCRIPT_DIR"

# Configuration
WEBATE_CONFIG="$CONFIG_DIR/weblate.yml"
CROWDIN_CONFIG="$CONFIG_DIR/crowdin.yml"
GETTEXT_DIR="$PROJECT_ROOT/i18n/gettext"
PO_DIR="$GETTEXT_DIR/po"
POT_FILE="$GETTEXT_DIR/rustos.pot"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() {
    echo -e "${BLUE}[i18n-sync]${NC} $*"
}

success() {
    echo -e "${GREEN}[i18n-sync]${NC} $*"
}

warn() {
    echo -e "${YELLOW}[i18n-sync]${NC} $*"
}

error() {
    echo -e "${RED}[i18n-sync]${NC} $*" >&2
}

# Check dependencies
check_deps() {
    local deps=("curl" "jq" "git" "msgfmt" "msgmerge" "xgettext")
    local missing=()
    
    for dep in "${deps[@]}"; do
        if ! command -v "$dep" &> /dev/null; then
            missing+=("$dep")
        fi
    done
    
    if [[ ${#missing[@]} -gt 0 ]]; then
        error "Missing dependencies: ${missing[*]}"
        return 1
    fi
    
    # Check for Crowdin CLI
    if ! command -v crowdin &> /dev/null; then
        warn "Crowdin CLI not found, installing..."
        npm install -g @crowdin/cli || {
            error "Failed to install Crowdin CLI"
            return 1
        }
    fi
    
    # Check for Weblate CLI
    if ! command -v wlc &> /dev/null; then
        warn "Weblate CLI not found, installing..."
        pip3 install wlc || {
            error "Failed to install Weblate CLI"
            return 1
        }
    fi
}

# Extract strings from source code
extract_strings() {
    log "Extracting translatable strings..."
    
    cd "$PROJECT_ROOT"
    
    local src_dirs=(
        "kernel"
        "userspace"
        "initramfs-rust"
        "mkiso-rust"
        "desktop-apps"
    )
    
    local source_files=()
    for dir in "${src_dirs[@]}"; do
        if [[ -d "$dir" ]]; then
            while IFS= read -r -d '' file; do
                source_files+=("$file")
            done < <(find "$dir" -type f \( -name "*.rs" -o -name "*.toml" \) -print0)
        fi
    done
    
    if [[ ${#source_files[@]} -eq 0 ]]; then
        warn "No source files found"
        return 1
    fi
    
    mkdir -p "$PO_DIR"
    
    xgettext \
        --language=Rust \
        --keyword=_ \
        --keyword=N_ \
        --keyword=Q_:1g,2 \
        --keyword=Q_N_:1g,2 \
        --keyword=dgettext:2 \
        --keyword=dcgettext:2 \
        --keyword=dcngettext:3 \
        --keyword=dpgettext:2c,3 \
        --keyword=dpcgettext:2c,3 \
        --keyword=npgettext:2c,3 \
        --keyword=npcgettext:2c,3 \
        --output-dir="$PO_DIR" \
        --default-domain=rustos \
        --copyright-holder="rustOS Project" \
        --msgid-bugs-address="https://github.com/rustos/rustos/issues" \
        --package-name=rustOS \
        --package-version="1.0.0" \
        --add-comments=TRANSLATORS: \
        "${source_files[@]}"
    
    if [[ -f "$PO_DIR/rustos.pot" ]]; then
        cp "$PO_DIR/rustos.pot" "$POT_FILE"
        success "Extracted strings to $POT_FILE"
    else
        error "Failed to extract strings"
        return 1
    fi
}

# Update PO files from POT
update_po_files() {
    log "Updating PO files from template..."
    
    local languages=(
        "ar" "zh_CN" "zh_TW" "cs" "da" "nl" "en_GB" "fi" "fr" "de"
        "el" "he" "hi" "hu" "id" "it" "ja" "ko" "nb" "pl" "pt"
        "pt_BR" "ro" "ru" "sk" "sl" "es" "sv" "th" "tr" "uk" "vi"
    )
    
    for lang in "${languages[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ -f "$po_file" ]]; then
            log "Updating $lang..."
            msgmerge --update --backup=off --no-fuzzy-matching --previous \
                "$po_file" "$POT_FILE"
        else
            log "Creating new PO file for $lang..."
            msginit --no-translator --locale="$lang" \
                --input="$POT_FILE" \
                --output-file="$po_file"
        fi
    done
    
    success "PO files updated"
}

# Compile PO to MO
compile_mo_files() {
    log "Compiling PO files to MO..."
    
    local languages=(
        "ar" "zh_CN" "zh_TW" "cs" "da" "nl" "en_GB" "fi" "fr" "de"
        "el" "he" "hi" "hu" "id" "it" "ja" "ko" "nb" "pl" "pt"
        "pt_BR" "ro" "ru" "sk" "sl" "es" "sv" "th" "tr" "uk" "vi"
    )
    
    local success=0
    local failed=0
    
    for lang in "${languages[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        local mo_dir="/usr/share/locale/$lang/LC_MESSAGES"
        local mo_file="$mo_dir/rustos.mo"
        
        if [[ -f "$po_file" ]]; then
            mkdir -p "$mo_dir"
            if msgfmt --verbose --statistics --check --output-file="$mo_file" "$po_file"; then
                success=$((success + 1))
            else
                error "Failed to compile $lang"
                failed=$((failed + 1))
            fi
        fi
    done
    
    log "Compiled: $success succeeded, $failed failed"
    
    if [[ $failed -gt 0 ]]; then
        return 1
    fi
}

# Sync with Weblate
sync_weblate() {
    log "Syncing with Weblate..."
    
    if [[ -z "${WEBLATE_URL:-}" || -z "${WEBLATE_TOKEN:-}" ]]; then
        warn "Weblate credentials not set, skipping..."
        return 0
    fi
    
    export WEBLATE_URL
    export WEBLATE_TOKEN
    
    # Pull translations
    log "Pulling translations from Weblate..."
    wlc pull --all || warn "Weblate pull failed"
    
    # Push source changes
    log "Pushing source changes to Weblate..."
    wlc push --all || warn "Weblate push failed"
    
    success "Weblate sync complete"
}

# Sync with Crowdin
sync_crowdin() {
    log "Syncing with Crowdin..."
    
    if [[ -z "${CROWDIN_API_TOKEN:-}" ]]; then
        warn "Crowdin token not set, skipping..."
        return 0
    fi
    
    cd "$PROJECT_ROOT"
    
    # Upload sources
    log "Uploading source files to Crowdin..."
    crowdin upload sources --config "$CROWDIN_CONFIG" || warn "Crowdin upload failed"
    
    # Download translations
    log "Downloading translations from Crowdin..."
    crowdin download --config "$CROWDIN_CONFIG" || warn "Crowdin download failed"
    
    success "Crowdin sync complete"
}

# Validate translations
validate_translations() {
    log "Validating translations..."
    
    local languages=(
        "ar" "zh_CN" "zh_TW" "cs" "da" "nl" "en_GB" "fi" "fr" "de"
        "el" "he" "hi" "hu" "id" "it" "ja" "ko" "nb" "pl" "pt"
        "pt_BR" "ro" "ru" "sk" "sl" "es" "sv" "th" "tr" "uk" "vi"
    )
    
    local errors=0
    
    for lang in "${languages[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ -f "$po_file" ]]; then
            if ! msgfmt --check "$po_file" >/dev/null 2>&1; then
                error "Validation failed for $lang"
                errors=$((errors + 1))
            fi
        fi
    done
    
    if [[ $errors -gt 0 ]]; then
        error "$errors language(s) failed validation"
        return 1
    fi
    
    success "All translations validated"
}

# Generate translation statistics
generate_stats() {
    log "Generating translation statistics..."
    
    local languages=(
        "ar" "zh_CN" "zh_TW" "cs" "da" "nl" "en_GB" "fi" "fr" "de"
        "el" "he" "hi" "hu" "id" "it" "ja" "ko" "nb" "pl" "pt"
        "pt_BR" "ro" "ru" "sk" "sl" "es" "sv" "th" "tr" "uk" "vi"
    )
    
    local stats_file="$PROJECT_ROOT/i18n/translation-stats.json"
    
    echo "{" > "$stats_file"
    echo '  "generated": "'$(date -u +%Y-%m-%dT%H:%M:%SZ)'",' >> "$stats_file"
    echo '  "languages": {' >> "$stats_file"
    
    local first=true
    for lang in "${languages[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ -f "$po_file" ]]; then
            local stats=$(msgfmt --statistics "$po_file" 2>&1)
            local translated=$(echo "$stats" | grep -oP '\d+(?= translated)' || echo "0")
            local fuzzy=$(echo "$stats" | grep -oP '\d+(?= fuzzy)' || echo "0")
            local untranslated=$(echo "$stats" | grep -oP '\d+(?= untranslated)' || echo "0")
            
            if [[ "$first" == true ]]; then
                first=false
            else
                echo "," >> "$stats_file"
            fi
            
            cat >> "$stats_file" << EOF
    "$lang": {
      "translated": $translated,
      "fuzzy": $fuzzy,
      "untranslated": $untranslated,
      "completion": $(( translated * 100 / (translated + fuzzy + untranslated) ))
    }
EOF
        fi
    done
    
    echo "" >> "$stats_file"
    echo "  }" >> "$stats_file"
    echo "}" >> "$stats_file"
    
    success "Statistics saved to $stats_file"
}

# Create mkiso overlay
create_overlay() {
    log "Creating mkiso overlay..."
    
    local overlay_dir="$PROJECT_ROOT/i18n/mkiso-overlay"
    local locale_overlay="$overlay_dir/usr/share/locale"
    
    mkdir -p "$locale_overlay"
    
    local languages=(
        "ar" "zh_CN" "zh_TW" "cs" "da" "nl" "en_GB" "fi" "fr" "de"
        "el" "he" "hi" "hu" "id" "it" "ja" "ko" "nb" "pl" "pt"
        "pt_BR" "ro" "ru" "sk" "sl" "es" "sv" "th" "tr" "uk" "vi"
    )
    
    for lang in "${languages[@]}"; do
        local mo_file="/usr/share/locale/$lang/LC_MESSAGES/rustos.mo"
        local dst_dir="$locale_overlay/$lang/LC_MESSAGES"
        local dst_mo="$dst_dir/rustos.mo"
        
        if [[ -f "$mo_file" ]]; then
            mkdir -p "$dst_dir"
            cp "$mo_file" "$dst_mo"
        fi
    done
    
    # Create locale.gen
    cat > "$overlay_dir/etc/locale.gen" << 'EOF'
# rustOS locale configuration
en_US.UTF-8 UTF-8
ar_SA.UTF-8 UTF-8
zh_CN.UTF-8 UTF-8
zh_TW.UTF-8 UTF-8
cs_CZ.UTF-8 UTF-8
da_DK.UTF-8 UTF-8
nl_NL.UTF-8 UTF-8
en_GB.UTF-8 UTF-8
fi_FI.UTF-8 UTF-8
fr_FR.UTF-8 UTF-8
de_DE.UTF-8 UTF-8
el_GR.UTF-8 UTF-8
he_IL.UTF-8 UTF-8
hi_IN.UTF-8 UTF-8
hu_HU.UTF-8 UTF-8
id_ID.UTF-8 UTF-8
it_IT.UTF-8 UTF-8
ja_JP.UTF-8 UTF-8
ko_KR.UTF-8 UTF-8
nb_NO.UTF-8 UTF-8
pl_PL.UTF-8 UTF-8
pt_PT.UTF-8 UTF-8
pt_BR.UTF-8 UTF-8
ro_RO.UTF-8 UTF-8
ru_RU.UTF-8 UTF-8
sk_SK.UTF-8 UTF-8
sl_SI.UTF-8 UTF-8
es_ES.UTF-8 UTF-8
sv_SE.UTF-8 UTF-8
th_TH.UTF-8 UTF-8
tr_TR.UTF-8 UTF-8
uk_UA.UTF-8 UTF-8
vi_VN.UTF-8 UTF-8
EOF
    
    # Create locale.conf
    cat > "$overlay_dir/etc/locale.conf" << 'EOF'
LANG=en_US.UTF-8
LC_MESSAGES=en_US.UTF-8
LC_COLLATE=en_US.UTF-8
LC_CTYPE=en_US.UTF-8
LC_NUMERIC=en_US.UTF-8
LC_TIME=en_US.UTF-8
LC_MONETARY=en_US.UTF-8
LC_PAPER=en_US.UTF-8
LC_NAME=en_US.UTF-8
LC_ADDRESS=en_US.UTF-8
LC_TELEPHONE=en_US.UTF-8
LC_MEASUREMENT=en_US.UTF-8
LC_IDENTIFICATION=en_US.UTF-8
EOF
    
    success "mkiso overlay created at $overlay_dir"
}

# Main function
main() {
    local action="${1:-all}"
    
    case "$action" in
        check)
            check_deps
            ;;
        extract)
            extract_strings
            ;;
        update)
            update_po_files
            ;;
        compile)
            compile_mo_files
            ;;
        validate)
            validate_translations
            ;;
        stats)
            generate_stats
            ;;
        weblate)
            sync_weblate
            ;;
        crowdin)
            sync_crowdin
            ;;
        overlay)
            create_overlay
            ;;
        all)
            check_deps
            extract_strings
            update_po_files
            compile_mo_files
            validate_translations
            generate_stats
            create_overlay
            ;;
        *)
            echo "Usage: $0 {check|extract|update|compile|validate|stats|weblate|crowdin|overlay|all}"
            exit 1
            ;;
    esac
}

main "$@"