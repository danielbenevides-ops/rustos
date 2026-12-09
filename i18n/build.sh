#!/bin/bash
# Main i18n Build Script for rustOS
# Coordinates all i18n components

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() {
    echo -e "${BLUE}[i18n-build]${NC} $*"
}

success() {
    echo -e "${GREEN}[i18n-build]${NC} $*"
}

warn() {
    echo -e "${YELLOW}[i18n-build]${NC} $*"
}

error() {
    echo -e "${RED}[i18n-build]${NC} $*" >&2
}

# Component scripts
GETTEXT_BUILD="$SCRIPT_DIR/gettext/build.sh"
FONTS_INSTALL="$SCRIPT_DIR/fonts/install.sh"
INPUT_METHODS_INSTALL="$SCRIPT_DIR/input-methods/install.sh"
LOCALE_GENERATE="$SCRIPT_DIR/locale/generate.sh"
TIMEZONE_SETUP="$SCRIPT_DIR/timezone/setup.sh"
KEYBOARD_SETUP="$SCRIPT_DIR/keyboard/setup.sh"
RTL_SETUP="$SCRIPT_DIR/rtl/setup.sh"
QA_CHECK="$SCRIPT_DIR/qa/check.sh"
TRANSLATION_SYNC="$SCRIPT_DIR/translation-management/sync.sh"

# Check if all component scripts exist
check_components() {
    local components=(
        "gettext: $GETTEXT_BUILD"
        "fonts: $FONTS_INSTALL"
        "input-methods: $INPUT_METHODS_INSTALL"
        "locale: $LOCALE_GENERATE"
        "timezone: $TIMEZONE_SETUP"
        "keyboard: $KEYBOARD_SETUP"
        "rtl: $RTL_SETUP"
        "qa: $QA_CHECK"
        "translation-management: $TRANSLATION_SYNC"
    )
    
    local missing=()
    
    for comp in "${components[@]}"; do
        local name="${comp%%:*}"
        local path="${comp#*: }"
        if [[ ! -f "$path" ]]; then
            missing+=("$name")
        fi
    done
    
    if [[ ${#missing[@]} -gt 0 ]]; then
        error "Missing component scripts: ${missing[*]}"
        return 1
    fi
    
    success "All component scripts found"
    return 0
}

# Build gettext translations
build_gettext() {
    log "Building gettext translations..."
    "$GETTEXT_BUILD" all
}

# Install fonts
install_fonts() {
    log "Installing fonts..."
    "$FONTS_INSTALL" all
}

# Install input methods
install_input_methods() {
    log "Installing input methods..."
    "$INPUT_METHODS_INSTALL" all
}

# Generate locales
generate_locales() {
    log "Generating locales..."
    "$LOCALE_GENERATE" all
}

# Setup timezone
setup_timezone() {
    log "Setting up timezone..."
    "$TIMEZONE_SETUP" all
}

# Setup keyboard
setup_keyboard() {
    log "Setting up keyboard..."
    "$KEYBOARD_SETUP" all
}

# Setup RTL
setup_rtl() {
    log "Setting up RTL support..."
    "$RTL_SETUP" all
}

# Run QA checks
run_qa() {
    log "Running QA checks..."
    "$QA_CHECK" all
}

# Sync translations
sync_translations() {
    log "Syncing translations..."
    "$TRANSLATION_SYNC" all
}

# Create all overlays
create_overlays() {
    log "Creating mkiso overlays..."
    
    # Each component creates its own overlay
    "$GETTEXT_BUILD" overlay
    "$FONTS_INSTALL" overlay
    "$INPUT_METHODS_INSTALL" overlay
    "$LOCALE_GENERATE" overlay
    "$TIMEZONE_SETUP" overlay
    "$KEYBOARD_SETUP" overlay
    "$RTL_SETUP" overlay
    
    success "All overlays created"
}

# Full build
full_build() {
    log "Starting full i18n build..."
    
    check_components || exit 1
    
    # Install system dependencies first
    install_fonts
    install_input_methods
    
    # Generate locales
    generate_locales
    
    # Setup system configuration
    setup_timezone
    setup_keyboard
    setup_rtl
    
    # Build translations
    build_gettext
    
    # Run QA
    run_qa
    
    # Create overlays
    create_overlays
    
    success "Full i18n build completed successfully!"
}

# Clean build artifacts
clean() {
    log "Cleaning build artifacts..."
    
    # Clean gettext
    rm -rf "$SCRIPT_DIR/gettext/po"
    
    # Clean locale
    rm -rf /usr/lib/locale/*
    
    # Clean font cache
    fc-cache -f -v 2>/dev/null || true
    
    # Clean QA reports
    rm -rf "$SCRIPT_DIR/qa/reports"
    
    # Clean overlays
    rm -rf "$SCRIPT_DIR/mkiso-overlay"
    
    success "Clean completed"
}

# Show help
show_help() {
    cat << EOF
rustOS i18n Build Script

Usage: $0 <command>

Commands:
    all              Full build (default)
    gettext          Build gettext translations only
    fonts            Install fonts only
    input-methods    Install input methods only
    locale           Generate locales only
    timezone         Setup timezone only
    keyboard         Setup keyboard only
    rtl              Setup RTL support only
    qa               Run QA checks only
    sync             Sync translations only
    overlay          Create all overlays only
    clean            Clean build artifacts
    help             Show this help

Examples:
    $0                    # Full build
    $0 gettext            # Only build translations
    $0 fonts              # Only install fonts
    $0 qa                 # Only run QA checks
    $0 clean              # Clean artifacts
EOF
}

# Main
main() {
    local action="${1:-all}"
    
    case "$action" in
        all)
            full_build
            ;;
        gettext)
            check_components && build_gettext
            ;;
        fonts)
            check_components && install_fonts
            ;;
        input-methods)
            check_components && install_input_methods
            ;;
        locale)
            check_components && generate_locales
            ;;
        timezone)
            check_components && setup_timezone
            ;;
        keyboard)
            check_components && setup_keyboard
            ;;
        rtl)
            check_components && setup_rtl
            ;;
        qa)
            check_components && run_qa
            ;;
        sync)
            check_components && sync_translations
            ;;
        overlay)
            check_components && create_overlays
            ;;
        clean)
            clean
            ;;
        help|--help|-h)
            show_help
            ;;
        *)
            error "Unknown command: $action"
            show_help
            exit 1
            ;;
    esac
}

main "$@"