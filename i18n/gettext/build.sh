#!/bin/bash
# Gettext build script for rustOS
# Compiles PO files to MO files and installs them

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
CONFIG_FILE="$SCRIPT_DIR/config.toml"

# Default values (can be overridden by config.toml)
PO_DIR="${PO_DIR:-/usr/share/locale}"
MO_DIR="${MO_DIR:-/usr/share/locale}"
DEFAULT_DOMAIN="${DEFAULT_DOMAIN:-rustos}"
SOURCE_LANG="${SOURCE_LANG:-en_US}"

# Parse config.toml if exists
if [[ -f "$CONFIG_FILE" ]]; then
    # Simple TOML parsing for key values
    PO_DIR=$(grep '^po_dir' "$CONFIG_FILE" | cut -d'=' -f2 | tr -d ' "' | xargs || echo "$PO_DIR")
    MO_DIR=$(grep '^mo_dir' "$CONFIG_FILE" | cut -d'=' -f2 | tr -d ' "' | xargs || echo "$MO_DIR")
    DEFAULT_DOMAIN=$(grep '^default_domain' "$CONFIG_FILE" | cut -d'=' -f2 | tr -d ' "' | xargs || echo "$DEFAULT_DOMAIN")
    SOURCE_LANG=$(grep '^source_language' "$CONFIG_FILE" | cut -d'=' -f2 | tr -d ' "' | xargs || echo "$SOURCE_LANG")
fi

# Target languages
TARGET_LANGUAGES=(
    "ar" "zh_CN" "zh_TW" "cs" "da" "nl" "en_GB" "fi" "fr" "de"
    "el" "he" "hi" "hu" "id" "it" "ja" "ko" "nb" "pl" "pt"
    "pt_BR" "ro" "ru" "sk" "sl" "es" "sv" "th" "tr" "uk" "vi"
)

# msgfmt options
MSGFMT_OPTS=("--verbose" "--statistics" "--check")

log() {
    echo "[gettext-build] $*"
}

error() {
    echo "[gettext-build] ERROR: $*" >&2
}

extract_strings() {
    log "Extracting translatable strings from source..."
    
    local src_dirs=(
        "$PROJECT_ROOT/kernel"
        "$PROJECT_ROOT/userspace"
        "$PROJECT_ROOT/initramfs-rust"
        "$PROJECT_ROOT/mkiso-rust"
        "$PROJECT_ROOT/desktop-apps"
    )
    
    local xgettext_cmd=(
        xgettext
        --language=Rust
        --keyword=_
        --keyword=N_
        --keyword=Q_:1g,2
        --keyword=Q_N_:1g,2
        --keyword=dgettext:2
        --keyword=dcgettext:2
        --keyword=dcngettext:3
        --keyword=dpgettext:2c,3
        --keyword=dpcgettext:2c,3
        --keyword=npgettext:2c,3
        --keyword=npcgettext:2c,3
        --output-dir="$SCRIPT_DIR/po"
        --default-domain="$DEFAULT_DOMAIN"
        --copyright-holder="rustOS Project"
        --msgid-bugs-address="https://github.com/rustos/rustos/issues"
        --package-name="rustOS"
        --package-version="1.0.0"
        --add-comments=TRANSLATORS:
    )
    
    local source_files=()
    for dir in "${src_dirs[@]}"; do
        if [[ -d "$dir" ]]; then
            while IFS= read -r -d '' file; do
                source_files+=("$file")
            done < <(find "$dir" -type f \( -name "*.rs" -o -name "*.toml" \) -print0)
        fi
    done
    
    if [[ ${#source_files[@]} -gt 0 ]]; then
        "${xgettext_cmd[@]}" "${source_files[@]}"
        log "Extracted strings to $SCRIPT_DIR/po/$DEFAULT_DOMAIN.pot"
    else
        log "No source files found, using template"
        cp "$SCRIPT_DIR/rustos.pot" "$SCRIPT_DIR/po/$DEFAULT_DOMAIN.pot"
    fi
}

init_po_files() {
    log "Initializing PO files for target languages..."
    
    mkdir -p "$SCRIPT_DIR/po"
    
    for lang in "${TARGET_LANGUAGES[@]}"; do
        local po_file="$SCRIPT_DIR/po/${DEFAULT_DOMAIN}.${lang}.po"
        
        if [[ ! -f "$po_file" ]]; then
            log "Creating PO file for $lang"
            msginit --no-translator --locale="$lang" \
                --input="$SCRIPT_DIR/po/${DEFAULT_DOMAIN}.pot" \
                --output-file="$po_file"
        else
            log "PO file for $lang already exists"
        fi
    done
}

update_po_files() {
    log "Updating PO files with latest template..."
    
    for lang in "${TARGET_LANGUAGES[@]}"; do
        local po_file="$SCRIPT_DIR/po/${DEFAULT_DOMAIN}.${lang}.po"
        
        if [[ -f "$po_file" && -f "$SCRIPT_DIR/po/${DEFAULT_DOMAIN}.pot" ]]; then
            log "Updating $lang"
            msgmerge --update --backup=off --no-fuzzy-matching --previous \
                "$po_file" "$SCRIPT_DIR/po/${DEFAULT_DOMAIN}.pot"
        fi
    done
}

compile_mo_files() {
    log "Compiling PO files to MO files..."
    
    local install_dir="${DESTDIR:-}${MO_DIR}"
    mkdir -p "$install_dir"
    
    local success=0
    local failed=0
    
    for lang in "${TARGET_LANGUAGES[@]}"; do
        local po_file="$SCRIPT_DIR/po/${DEFAULT_DOMAIN}.${lang}.po"
        local mo_dir="$install_dir/${lang}/LC_MESSAGES"
        local mo_file="$mo_dir/${DEFAULT_DOMAIN}.mo"
        
        if [[ -f "$po_file" ]]; then
            mkdir -p "$mo_dir"
            
            if msgfmt "${MSGFMT_OPTS[@]}" --output-file="$mo_file" "$po_file"; then
                log "Compiled $lang -> $mo_file"
                ((success++))
            else
                error "Failed to compile $lang"
                ((failed++))
            fi
        else
            log "Skipping $lang (no PO file)"
        fi
    done
    
    log "Compilation complete: $success succeeded, $failed failed"
    
    if [[ $failed -gt 0 ]]; then
        return 1
    fi
}

install_mo_files() {
    log "Installing MO files to system..."
    
    local install_dir="${DESTDIR:-}${MO_DIR}"
    
    for lang in "${TARGET_LANGUAGES[@]}"; do
        local src_mo="$SCRIPT_DIR/po/${lang}/LC_MESSAGES/${DEFAULT_DOMAIN}.mo"
        local dst_dir="$install_dir/${lang}/LC_MESSAGES"
        local dst_mo="$dst_dir/${DEFAULT_DOMAIN}.mo"
        
        if [[ -f "$src_mo" ]]; then
            mkdir -p "$dst_dir"
            cp "$src_mo" "$dst_mo"
            log "Installed $lang to $dst_mo"
        fi
    done
}

validate_po_files() {
    log "Validating PO files..."
    
    local errors=0
    
    for lang in "${TARGET_LANGUAGES[@]}"; do
        local po_file="$SCRIPT_DIR/po/${DEFAULT_DOMAIN}.${lang}.po"
        
        if [[ -f "$po_file" ]]; then
            if ! msgfmt --check --verbose "$po_file" >/dev/null 2>&1; then
                error "Validation failed for $lang"
                ((errors++))
            fi
        fi
    done
    
    if [[ $errors -gt 0 ]]; then
        error "$errors PO file(s) failed validation"
        return 1
    fi
    
    log "All PO files validated successfully"
}

create_mkiso_overlay() {
    log "Creating mkiso overlay structure..."
    
    local overlay_dir="$SCRIPT_DIR/../mkiso-overlay"
    local locale_overlay="$overlay_dir/usr/share/locale"
    
    mkdir -p "$locale_overlay"
    
    for lang in "${TARGET_LANGUAGES[@]}"; do
        local src_mo="$SCRIPT_DIR/po/${lang}/LC_MESSAGES/${DEFAULT_DOMAIN}.mo"
        local dst_dir="$locale_overlay/${lang}/LC_MESSAGES"
        local dst_mo="$dst_dir/${DEFAULT_DOMAIN}.mo"
        
        if [[ -f "$src_mo" ]]; then
            mkdir -p "$dst_dir"
            cp "$src_mo" "$dst_mo"
            log "Overlay: $lang -> $dst_mo"
        fi
    done
    
    # Create locale.gen for mkiso
    cat > "$overlay_dir/etc/locale.gen" << 'EOF'
# rustOS locale configuration
# Generated by gettext build script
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
    
    log "Created mkiso overlay at $overlay_dir"
}

# Main execution
main() {
    local action="${1:-all}"
    
    case "$action" in
        extract)
            extract_strings
            ;;
        init)
            init_po_files
            ;;
        update)
            update_po_files
            ;;
        compile)
            compile_mo_files
            ;;
        install)
            install_mo_files
            ;;
        validate)
            validate_po_files
            ;;
        overlay)
            create_mkiso_overlay
            ;;
        all)
            extract_strings
            init_po_files
            update_po_files
            compile_mo_files
            validate_po_files
            create_mkiso_overlay
            ;;
        *)
            echo "Usage: $0 {extract|init|update|compile|install|validate|overlay|all}"
            exit 1
            ;;
    esac
}

main "$@"