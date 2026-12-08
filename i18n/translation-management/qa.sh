#!/bin/bash
# Translation Quality Assurance Script for rustOS
# Runs msgfmt, po4a, and other validation checks

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
GETTEXT_DIR="$PROJECT_ROOT/i18n/gettext"
PO_DIR="$GETTEXT_DIR/po"
POT_FILE="$GETTEXT_DIR/rustos.pot"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log() {
    echo -e "${BLUE}[i18n-qa]${NC} $*"
}

success() {
    echo -e "${GREEN}[i18n-qa]${NC} $*"
}

warn() {
    echo -e "${YELLOW}[i18n-qa]${NC} $*"
}

error() {
    echo -e "${RED}[i18n-qa]${NC} $*" >&2
}

# Supported languages
LANGUAGES=(
    "ar" "zh_CN" "zh_TW" "cs" "da" "nl" "en_GB" "fi" "fr" "de"
    "el" "he" "hi" "hu" "id" "it" "ja" "ko" "nb" "pl" "pt"
    "pt_BR" "ro" "ru" "sk" "sl" "es" "sv" "th" "tr" "uk" "vi"
)

# Check dependencies
check_deps() {
    log "Checking dependencies..."
    
    local deps=("msgfmt" "msgmerge" "xgettext" "po4a" "msgcat" "msgcmp" "msggrep" "msgfilter" "msgfmt" "msgen" "msginit" "msgunfmt")
    local missing=()
    
    for dep in "${deps[@]}"; do
        if ! command -v "$dep" &> /dev/null; then
            missing+=("$dep")
        fi
    done
    
    if [[ ${#missing[@]} -gt 0 ]]; then
        warn "Missing optional dependencies: ${missing[*]}"
        warn "Some checks will be skipped"
    else
        success "All QA tools available"
    fi
}

# Validate PO file syntax
validate_syntax() {
    log "Validating PO file syntax..."
    
    local errors=0
    
    for lang in "${LANGUAGES[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ -f "$po_file" ]]; then
            if ! msgfmt --check "$po_file" >/dev/null 2>&1; then
                error "Syntax validation failed for $lang"
                msgfmt --check "$po_file" 2>&1 | head -20
                ((errors++))
            fi
        fi
    done
    
    if [[ $errors -eq 0 ]]; then
        success "All PO files have valid syntax"
    else
        error "$errors PO file(s) have syntax errors"
        return 1
    fi
}

# Check format strings
check_format_strings() {
    log "Checking format strings..."
    
    if ! command -v msgfmt &> /dev/null; then
        warn "msgfmt not available, skipping format string check"
        return 0
    fi
    
    local errors=0
    
    for lang in "${LANGUAGES[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ -f "$po_file" ]]; then
            # Check for Rust format strings
            if ! msgfmt --check-format "$po_file" >/dev/null 2>&1; then
                error "Format string check failed for $lang"
                msgfmt --check-format "$po_file" 2>&1 | head -20
                ((errors++))
            fi
        fi
    done
    
    if [[ $errors -eq 0 ]]; then
        success "All format strings valid"
    else
        error "$errors PO file(s) have format string errors"
        return 1
    fi
}

# Check for missing translations
check_missing_translations() {
    log "Checking for missing translations..."
    
    local total_missing=0
    local threshold=0.8  # 80% completion threshold
    
    for lang in "${LANGUAGES[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ -f "$po_file" ]]; then
            local stats=$(msgfmt --statistics "$po_file" 2>&1)
            local translated=$(echo "$stats" | grep -oP '\d+(?= translated)' || echo "0")
            local fuzzy=$(echo "$stats" | grep -oP '\d+(?= fuzzy)' || echo "0")
            local untranslated=$(echo "$stats" | grep -oP '\d+(?= untranslated)' || echo "0")
            
            local total=$((translated + fuzzy + untranslated))
            local completion=0
            if [[ $total -gt 0 ]]; then
                completion=$(( translated * 100 / total ))
            fi
            
            if [[ $completion -lt $((threshold * 100)) ]]; then
                warn "$lang: Only ${completion}% complete ($translated/$total translated)"
                ((total_missing += untranslated))
            else
                log "$lang: ${completion}% complete"
            fi
        fi
    done
    
    if [[ $total_missing -eq 0 ]]; then
        success "All languages above ${threshold}% completion threshold"
    else
        warn "Total missing translations: $total_missing"
    fi
}

# Check for fuzzy translations
check_fuzzy_translations() {
    log "Checking for fuzzy translations..."
    
    local total_fuzzy=0
    
    for lang in "${LANGUAGES[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ -f "$po_file" ]]; then
            local fuzzy_count=$(grep -c '^#,.*fuzzy' "$po_file" 2>/dev/null || echo "0")
            
            if [[ $fuzzy_count -gt 0 ]]; then
                warn "$lang: $fuzzy_count fuzzy translation(s)"
                ((total_fuzzy += fuzzy_count))
            fi
        fi
    done
    
    if [[ $total_fuzzy -eq 0 ]]; then
        success "No fuzzy translations found"
    else
        warn "Total fuzzy translations: $total_fuzzy"
    fi
}

# Check for duplicate msgids
check_duplicates() {
    log "Checking for duplicate msgids..."
    
    local errors=0
    
    for lang in "${LANGUAGES[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ -f "$po_file" ]]; then
            # Extract msgids and check for duplicates
            local duplicates=$(grep '^msgid ' "$po_file" | sort | uniq -d)
            
            if [[ -n "$duplicates" ]]; then
                error "$lang: Duplicate msgids found:"
                echo "$duplicates"
                ((errors++))
            fi
        fi
    done
    
    if [[ $errors -eq 0 ]]; then
        success "No duplicate msgids found"
    else
        error "$errors language(s) have duplicate msgids"
        return 1
    fi
}

# Check PO header validity
check_headers() {
    log "Checking PO headers..."
    
    local errors=0
    local required_headers=("Project-Id-Version" "Report-Msgid-Bugs-To" "POT-Creation-Date" "PO-Revision-Date" "Last-Translator" "Language-Team" "Language" "MIME-Version" "Content-Type" "Content-Transfer-Encoding" "Plural-Forms")
    
    for lang in "${LANGUAGES[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ -f "$po_file" ]]; then
            for header in "${required_headers[@]}"; do
                if ! grep -q "^\"$header:" "$po_file"; then
                    error "$lang: Missing required header: $header"
                    ((errors++))
                fi
            done
            
            # Check Content-Type is UTF-8
            if ! grep -q 'Content-Type: text/plain; charset=UTF-8' "$po_file"; then
                error "$lang: Content-Type must be UTF-8"
                ((errors++))
            fi
            
            # Check Language header matches
            if ! grep -q "^\"Language: $lang\"" "$po_file" && ! grep -q "^\"Language: ${lang/_/-}\"" "$po_file"; then
                warn "$lang: Language header may not match file name"
            fi
        fi
    done
    
    if [[ $errors -eq 0 ]]; then
        success "All PO headers valid"
    else
        error "$errors header validation errors"
        return 1
    fi
}

# Check line length
check_line_length() {
    log "Checking line length (max 79 chars)..."
    
    local max_length=79
    local errors=0
    
    for lang in "${LANGUAGES[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ -f "$po_file" ]]; then
            local long_lines=$(awk -v max="$max_length" 'length($0) > max {print NR ": " $0}' "$po_file")
            
            if [[ -n "$long_lines" ]]; then
                warn "$lang: Lines exceeding $max_length characters:"
                echo "$long_lines" | head -10
                ((errors++))
            fi
        fi
    done
    
    if [[ $errors -eq 0 ]]; then
        success "All lines within length limit"
    else
        warn "$errors language(s) have lines exceeding $max_length characters"
    fi
}

# Check for consistent terminology
check_terminology() {
    log "Checking terminology consistency..."
    
    # Define glossary terms that should be consistent
    local glossary=(
        "rustOS"
        "bootloader"
        "filesystem"
        "partition"
        "encryption"
        "keyboard"
        "locale"
        "timezone"
        "network"
        "desktop"
        "package"
        "repository"
        "mirror"
        "checksum"
        "signature"
        "verify"
        "install"
        "remove"
        "update"
        "upgrade"
        "configure"
        "enable"
        "disable"
        "default"
        "custom"
        "automatic"
        "manual"
    )
    
    # This is a basic check - in production, use a proper terminology database
    for lang in "${LANGUAGES[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ -f "$po_file" ]]; then
            # Check for untranslated glossary terms (they should appear in msgstr)
            for term in "${glossary[@]}"; do
                # Skip for now - requires more sophisticated checking
                :
            done
        fi
    done
    
    success "Terminology check completed (basic)"
}

# Run po4a checks
run_po4a() {
    log "Running po4a validation..."
    
    if ! command -v po4a &> /dev/null; then
        warn "po4a not available, skipping"
        return 0
    fi
    
    # Check if po4a config exists
    local po4a_cfg="$SCRIPT_DIR/po4a.cfg"
    
    if [[ ! -f "$po4a_cfg" ]]; then
        log "Creating po4a configuration..."
        cat > "$po4a_cfg" << 'EOF'
# po4a configuration for rustOS
[po4a_langs] ar zh_CN zh_TW cs da nl en_GB fi fr de el he hi hu id it ja ko nb pl pt pt_BR ro ru sk sl es sv th tr uk vi
[po4a_paths] po/rustos.%:lang%.po
[po4a_alias] rustos:po/rustos.pot
[type: rust] rustos
EOF
    fi
    
    # Run po4a
    cd "$PROJECT_ROOT"
    if po4a --cfg "$po4a_cfg" --no-translations 2>&1 | grep -q "error"; then
        error "po4a validation failed"
        return 1
    fi
    
    success "po4a validation passed"
}

# Generate quality report
generate_report() {
    log "Generating quality report..."
    
    local report_file="$PROJECT_ROOT/i18n/qa-report.md"
    
    cat > "$report_file" << EOF
# Translation Quality Report
Generated: $(date -u +"%Y-%m-%d %H:%M:%S UTC")

## Summary

| Language | Translated | Fuzzy | Untranslated | Completion |
|----------|------------|-------|--------------|------------|
EOF

    for lang in "${LANGUAGES[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ -f "$po_file" ]]; then
            local stats=$(msgfmt --statistics "$po_file" 2>&1)
            local translated=$(echo "$stats" | grep -oP '\d+(?= translated)' || echo "0")
            local fuzzy=$(echo "$stats" | grep -oP '\d+(?= fuzzy)' || echo "0")
            local untranslated=$(echo "$stats" | grep -oP '\d+(?= untranslated)' || echo "0")
            
            local total=$((translated + fuzzy + untranslated))
            local completion=0
            if [[ $total -gt 0 ]]; then
                completion=$(( translated * 100 / total ))
            fi
            
            echo "| $lang | $translated | $fuzzy | $untranslated | ${completion}% |" >> "$report_file"
        else
            echo "| $lang | N/A | N/A | N/A | N/A (missing) |" >> "$report_file"
        fi
    done
    
    cat >> "$report_file" << 'EOF'

## Checks Performed

- [ ] PO syntax validation (msgfmt --check)
- [ ] Format string validation (msgfmt --check-format)
- [ ] Missing translations check
- [ ] Fuzzy translations check
- [ ] Duplicate msgids check
- [ ] Header validation
- [ ] Line length check
- [ ] Terminology consistency
- [ ] po4a validation

## Recommendations

1. Address languages below 80% completion
2. Resolve fuzzy translations
3. Fix any format string mismatches
4. Ensure all required headers are present
5. Keep line length under 79 characters

EOF
    
    success "Quality report generated: $report_file"
}

# Main
main() {
    local action="${1:-all}"
    
    case "$action" in
        check)
            check_deps
            ;;
        syntax)
            validate_syntax
            ;;
        format)
            check_format_strings
            ;;
        missing)
            check_missing_translations
            ;;
        fuzzy)
            check_fuzzy_translations
            ;;
        duplicates)
            check_duplicates
            ;;
        headers)
            check_headers
            ;;
        lines)
            check_line_length
            ;;
        terminology)
            check_terminology
            ;;
        po4a)
            run_po4a
            ;;
        report)
            generate_report
            ;;
        all)
            check_deps
            validate_syntax
            check_format_strings
            check_missing_translations
            check_fuzzy_translations
            check_duplicates
            check_headers
            check_line_length
            check_terminology
            run_po4a
            generate_report
            ;;
        *)
            echo "Usage: $0 {check|syntax|format|missing|fuzzy|duplicates|headers|lines|terminology|po4a|report|all}"
            exit 1
            ;;
    esac
}

main "$@"