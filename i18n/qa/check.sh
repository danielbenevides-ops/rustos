#!/bin/bash
# Translation QA Check Script for rustOS
# Runs msgfmt, po4a, and other validation checks

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
PO_DIR="$PROJECT_ROOT/i18n/gettext/po"
POT_FILE="$PROJECT_ROOT/i18n/gettext/rustos.pot"
GLOSSARY_FILE="$PROJECT_ROOT/i18n/glossary/rustos.tbx"
REPORT_DIR="$PROJECT_ROOT/i18n/qa/reports"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() {
    echo -e "${BLUE}[qa-check]${NC} $*"
}

success() {
    echo -e "${GREEN}[qa-check]${NC} $*"
}

warn() {
    echo -e "${YELLOW}[qa-check]${NC} $*"
}

error() {
    echo -e "${RED}[qa-check]${NC} $*" >&2
}

# Check dependencies
check_deps() {
    local deps=("msgfmt" "msgmerge" "xgettext" "po4a" "check-language" "python3")
    local missing=()
    
    for dep in "${deps[@]}"; do
        if ! command -v "$dep" &> /dev/null; then
            missing+=("$dep")
        fi
    done
    
    if [[ ${#missing[@]} -gt 0 ]]; then
        warn "Missing optional dependencies: ${missing[*]}"
        # Don't fail, just warn
    fi
}

# Check PO file syntax
check_po_syntax() {
    local po_file="$1"
    local lang="${2:-unknown}"
    
    log "Checking syntax for $lang..."
    
    if ! msgfmt --check "$po_file" >/dev/null 2>&1; then
        error "Syntax check failed for $lang"
        msgfmt --check "$po_file" 2>&1 | head -20
        return 1
    fi
    
    success "Syntax OK for $lang"
    return 0
}

# Check PO header
check_po_header() {
    local po_file="$1"
    local lang="${2:-unknown}"
    
    log "Checking header for $lang..."
    
    # Check required headers
    local required_headers=(
        "Project-Id-Version"
        "Report-Msgid-Bugs-To"
        "POT-Creation-Date"
        "PO-Revision-Date"
        "Last-Translator"
        "Language-Team"
        "Language"
        "MIME-Version"
        "Content-Type"
        "Content-Transfer-Encoding"
        "Plural-Forms"
    )
    
    local missing=()
    for header in "${required_headers[@]}"; do
        if ! grep -q "^\"$header:" "$po_file"; then
            missing+=("$header")
        fi
    done
    
    if [[ ${#missing[@]} -gt 0 ]]; then
        warn "Missing headers for $lang: ${missing[*]}"
        return 1
    fi
    
    # Check Content-Type is UTF-8
    if ! grep -q 'Content-Type: text/plain; charset=UTF-8' "$po_file"; then
        warn "Content-Type not UTF-8 for $lang"
        return 1
    fi
    
    # Check Plural-Forms
    if ! grep -q 'Plural-Forms:' "$po_file"; then
        warn "Missing Plural-Forms for $lang"
        return 1
    fi
    
    success "Header OK for $lang"
    return 0
}

# Check format strings
check_format_strings() {
    local po_file="$1"
    local lang="${2:-unknown}"
    
    log "Checking format strings for $lang..."
    
    # Use msgfmt's format string check
    if msgfmt --check-format "$po_file" 2>&1 | grep -q "format"; then
        warn "Format string issues found for $lang"
        msgfmt --check-format "$po_file" 2>&1
        return 1
    fi
    
    success "Format strings OK for $lang"
    return 0
}

# Check placeholders
check_placeholders() {
    local po_file="$1"
    local lang="${2:-unknown}"
    
    log "Checking placeholders for $lang..."
    
    local errors=0
    
    # Extract all msgid and msgstr
    while IFS= read -r line; do
        if [[ "$line" =~ ^msgid[[:space:]]*\"(.*)\"$ ]]; then
            local msgid="${BASH_REMATCH[1]}"
            # Read msgstr
            read -r next_line
            if [[ "$next_line" =~ ^msgstr[[:space:]]*\"(.*)\"$ ]]; then
                local msgstr="${BASH_REMATCH[1]}"
                
                # Check for Rust format placeholders in msgid
                local rust_placeholders=()
                while [[ "$msgid" =~ \{([a-zA-Z_][a-zA-Z0-9_]*)\} ]]; do
                    rust_placeholders+=("${BASH_REMATCH[1]}")
                    msgid="${msgid/${BASH_REMATCH[0]}/}"
                done
                
                # Check if all placeholders are preserved
                for ph in "${rust_placeholders[@]}"; do
                    if [[ ! "$msgstr" =~ \{${ph}\} ]]; then
                        warn "Missing placeholder {$ph} in translation for $lang"
                        ((errors++))
                    fi
                done
                
                # Check for C-style format strings
                local c_placeholders=()
                while [[ "$msgid" =~ %[0-9]*[sdifxpc] ]]; do
                    c_placeholders+=("${BASH_REMATCH[0]}")
                    msgid="${msgid/${BASH_REMATCH[0]}/}"
                done
                
                for ph in "${c_placeholders[@]}"; do
                    if [[ ! "$msgstr" =~ $ph ]]; then
                        warn "Missing C format string $ph in translation for $lang"
                        ((errors++))
                    fi
                done
            fi
        fi
    done < "$po_file"
    
    if [[ $errors -gt 0 ]]; then
        return 1
    fi
    
    success "Placeholders OK for $lang"
    return 0
}

# Check plural forms
check_plural_forms() {
    local po_file="$1"
    local lang="${2:-unknown}"
    
    log "Checking plural forms for $lang..."
    
    # Check Plural-Forms header
    local plural_forms=$(grep '^"Plural-Forms:' "$po_file" | head -1)
    
    if [[ -z "$plural_forms" ]]; then
        warn "No Plural-Forms header for $lang"
        return 1
    fi
    
    # Check for nplurals and plural expression
    if [[ ! "$plural_forms" =~ nplurals=([0-9]+) ]]; then
        warn "Invalid nplurals in Plural-Forms for $lang"
        return 1
    fi
    
    local nplurals="${BASH_REMATCH[1]}"
    
    if [[ ! "$plural_forms" =~ plural=([^;]+) ]]; then
        warn "Missing plural expression for $lang"
        return 1
    fi
    
    local plural_expr="${BASH_REMATCH[1]}"
    
    log "  nplurals=$nplurals, plural=$plural_expr"
    
    # Count plural forms in file
    local plural_count=0
    while IFS= read -r line; do
        if [[ "$line" =~ ^msgstr\[([0-9]+)\] ]]; then
            local idx="${BASH_REMATCH[1]}"
            if [[ $idx -ge $plural_count ]]; then
                plural_count=$((idx + 1))
            fi
        fi
    done < "$po_file"
    
    if [[ $plural_count -ne $nplurals ]]; then
        warn "Plural form count mismatch for $lang: expected $nplurals, found $plural_count"
        return 1
    fi
    
    success "Plural forms OK for $lang (nplurals=$nplurals)"
    return 0
}

# Check encoding
check_encoding() {
    local po_file="$1"
    local lang="${2:-unknown}"
    
    log "Checking encoding for $lang..."
    
    # Check for UTF-8
    if ! file "$po_file" | grep -q "UTF-8"; then
        warn "File is not UTF-8 for $lang"
        file "$po_file"
        return 1
    fi
    
    # Check for BOM
    if head -c3 "$po_file" | grep -q $'\xef\xbb\xbf'; then
        warn "UTF-8 BOM found for $lang (not recommended)"
    fi
    
    success "Encoding OK for $lang"
    return 0
}

# Check line length
check_line_length() {
    local po_file="$1"
    local lang="${2:-unknown}"
    local max_length=79
    
    log "Checking line length for $lang (max $max_length)..."
    
    local long_lines=0
    while IFS= read -r line; do
        if [[ ${#line} -gt $max_length ]]; then
            # Allow long lines in msgid/msgstr and comments
            if [[ ! "$line" =~ ^(msgid|msgstr|#:) ]]; then
                warn "Line $long_lines exceeds $max_length chars: ${line:0:50}..."
                ((long_lines++))
            fi
        fi
    done < "$po_file"
    
    if [[ $long_lines -gt 0 ]]; then
        warn "$long_lines long lines for $lang"
        return 1
    fi
    
    success "Line length OK for $lang"
    return 0
}

# Check accelerators
check_accelerators() {
    local po_file="$1"
    local lang="${2:-unknown}"
    
    log "Checking accelerators for $lang..."
    
    # Check for accelerator markers
    local accelerator_count=0
    local msgid_accel=0
    local msgstr_accel=0
    
    while IFS= read -r line; do
        if [[ "$line" =~ ^msgid[[:space:]]*\"(.*)\"$ ]]; then
            local msgid="${BASH_REMATCH[1]}"
            if [[ "$msgid" =~ _[a-zA-Z] ]]; then
                ((msgid_accel++))
            fi
        elif [[ "$line" =~ ^msgstr[[:space:]]*\"(.*)\"$ ]]; then
            local msgstr="${BASH_REMATCH[1]}"
            if [[ "$msgstr" =~ _[a-zA-Z] ]]; then
                ((msgstr_accel++))
            fi
        fi
    done < "$po_file"
    
    if [[ $msgid_accel -gt 0 && $msgstr_accel -eq 0 ]]; then
        warn "Accelerators in msgid but not in msgstr for $lang"
        return 1
    fi
    
    success "Accelerators OK for $lang (msgid: $msgid_accel, msgstr: $msgstr_accel)"
    return 0
}

# Check consistency
check_consistency() {
    local po_file="$1"
    local lang="${2:-unknown}"
    
    log "Checking consistency for $lang..."
    
    # Check for duplicate translations
    local translations=()
    local duplicates=0
    
    while IFS= read -r line; do
        if [[ "$line" =~ ^msgstr[[:space:]]*\"(.*)\"$ ]]; then
            local msgstr="${BASH_REMATCH[1]}"
            if [[ -n "$msgstr" && "${translations[$msgstr]+_}" ]]; then
                warn "Duplicate translation found for $lang: $msgstr"
                ((duplicates++))
            fi
            translations["$msgstr"]=1
        fi
    done < "$po_file"
    
    if [[ $duplicates -gt 0 ]]; then
        warn "$duplicates duplicate translations for $lang"
    fi
    
    success "Consistency check complete for $lang"
    return 0
}

# Run po4a checks
run_po4a() {
    log "Running po4a checks..."
    
    local po4a_cfg="$SCRIPT_DIR/po4a.cfg"
    
    if [[ ! -f "$po4a_cfg" ]]; then
        warn "po4a.cfg not found, skipping po4a checks"
        return 0
    fi
    
    if command -v po4a &> /dev/null; then
        if po4a --config "$po4a_cfg" --verbose 2>&1 | tail -20; then
            success "po4a checks passed"
            return 0
        else
            error "po4a checks failed"
            return 1
        fi
    else
        warn "po4a not installed, skipping"
        return 0
    fi
}

# Generate statistics
generate_stats() {
    local po_file="$1"
    local lang="${2:-unknown}"
    
    local stats=$(msgfmt --statistics "$po_file" 2>&1)
    local translated=$(echo "$stats" | grep -oP '\d+(?= translated)' || echo "0")
    local fuzzy=$(echo "$stats" | grep -oP '\d+(?= fuzzy)' || echo "0")
    local untranslated=$(echo "$stats" | grep -oP '\d+(?= untranslated)' || echo "0")
    local total=$((translated + fuzzy + untranslated))
    local percent=0
    
    if [[ $total -gt 0 ]]; then
        percent=$(( translated * 100 / total ))
    fi
    
    echo "{\"language\":\"$lang\",\"translated\":$translated,\"fuzzy\":$fuzzy,\"untranslated\":$untranslated,\"total\":$total,\"percent\":$percent}"
}

# Generate report
generate_report() {
    local results=("$@")
    local report_file="$REPORT_DIR/qa-report-$(date +%Y%m%d-%H%M%S).json"
    
    mkdir -p "$REPORT_DIR"
    
    echo "{" > "$report_file"
    echo '  "timestamp": "'$(date -u +%Y-%m-%dT%H:%M:%SZ)'",' >> "$report_file"
    echo '  "results": [' >> "$report_file"
    
    local first=true
    for result in "${results[@]}"; do
        if [[ "$first" == true ]]; then
            first=false
        else
            echo "," >> "$report_file"
        fi
        echo "    $result" >> "$report_file"
    done
    
    echo "" >> "$report_file"
    echo "  ]" >> "$report_file"
    echo "}" >> "$report_file"
    
    success "Report generated: $report_file"
}

# Check all languages
check_all() {
    local languages=(
        "ar" "zh_CN" "zh_TW" "cs" "da" "nl" "en_GB" "fi" "fr" "de"
        "el" "he" "hi" "hu" "id" "it" "ja" "ko" "nb" "pl" "pt"
        "pt_BR" "ro" "ru" "sk" "sl" "es" "sv" "th" "tr" "uk" "vi"
    )
    
    local results=()
    local total_errors=0
    local total_warnings=0
    
    for lang in "${languages[@]}"; do
        local po_file="$PO_DIR/rustos.$lang.po"
        
        if [[ ! -f "$po_file" ]]; then
            warn "PO file not found for $lang"
            continue
        fi
        
        log "=== Checking $lang ==="
        
        local lang_errors=0
        local lang_warnings=0
        
        # Run checks
        check_po_syntax "$po_file" "$lang" || ((lang_errors++))
        check_po_header "$po_file" "$lang" || ((lang_warnings++))
        check_format_strings "$po_file" "$lang" || ((lang_errors++))
        check_placeholders "$po_file" "$lang" || ((lang_errors++))
        check_plural_forms "$po_file" "$lang" || ((lang_warnings++))
        check_encoding "$po_file" "$lang" || ((lang_errors++))
        check_line_length "$po_file" "$lang" || ((lang_warnings++))
        check_accelerators "$po_file" "$lang" || ((lang_warnings++))
        check_consistency "$po_file" "$lang" || ((lang_warnings++))
        
        # Generate stats
        local stats=$(generate_stats "$po_file" "$lang")
        results+=("$stats")
        
        total_errors=$((total_errors + lang_errors))
        total_warnings=$((total_warnings + lang_warnings))
        
        if [[ $lang_errors -eq 0 && $lang_warnings -eq 0 ]]; then
            success "All checks passed for $lang"
        else
            warn "Checks for $lang: $lang_errors errors, $lang_warnings warnings"
        fi
    done
    
    # Run po4a
    run_po4a || ((total_errors++))
    
    # Generate report
    generate_report "${results[@]}"
    
    log "=== Summary ==="
    log "Total errors: $total_errors"
    log "Total warnings: $total_warnings"
    
    if [[ $total_errors -gt 0 ]]; then
        error "QA checks failed with $total_errors errors"
        return 1
    fi
    
    success "All QA checks passed"
    return 0
}

# Main
main() {
    local action="${1:-all}"
    local lang="${2:-}"
    
    check_deps
    
    case "$action" in
        syntax)
            if [[ -z "$lang" ]]; then
                error "Language required for syntax check"
                exit 1
            fi
            check_po_syntax "$PO_DIR/rustos.$lang.po" "$lang"
            ;;
        header)
            if [[ -z "$lang" ]]; then
                error "Language required for header check"
                exit 1
            fi
            check_po_header "$PO_DIR/rustos.$lang.po" "$lang"
            ;;
        format)
            if [[ -z "$lang" ]]; then
                error "Language required for format check"
                exit 1
            fi
            check_format_strings "$PO_DIR/rustos.$lang.po" "$lang"
            ;;
        placeholders)
            if [[ -z "$lang" ]]; then
                error "Language required for placeholder check"
                exit 1
            fi
            check_placeholders "$PO_DIR/rustos.$lang.po" "$lang"
            ;;
        plural)
            if [[ -z "$lang" ]]; then
                error "Language required for plural check"
                exit 1
            fi
            check_plural_forms "$PO_DIR/rustos.$lang.po" "$lang"
            ;;
        encoding)
            if [[ -z "$lang" ]]; then
                error "Language required for encoding check"
                exit 1
            fi
            check_encoding "$PO_DIR/rustos.$lang.po" "$lang"
            ;;
        line-length)
            if [[ -z "$lang" ]]; then
                error "Language required for line length check"
                exit 1
            fi
            check_line_length "$PO_DIR/rustos.$lang.po" "$lang"
            ;;
        accelerators)
            if [[ -z "$lang" ]]; then
                error "Language required for accelerator check"
                exit 1
            fi
            check_accelerators "$PO_DIR/rustos.$lang.po" "$lang"
            ;;
        consistency)
            if [[ -z "$lang" ]]; then
                error "Language required for consistency check"
                exit 1
            fi
            check_consistency "$PO_DIR/rustos.$lang.po" "$lang"
            ;;
        po4a)
            run_po4a
            ;;
        stats)
            if [[ -z "$lang" ]]; then
                error "Language required for stats"
                exit 1
            fi
            generate_stats "$PO_DIR/rustos.$lang.po" "$lang"
            ;;
        all)
            check_all
            ;;
        *)
            echo "Usage: $0 {syntax|header|format|placeholders|plural|encoding|line-length|accelerators|consistency|po4a|stats|all} [lang]"
            exit 1
            ;;
    esac
}

main "$@"