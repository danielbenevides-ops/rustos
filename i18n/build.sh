#!/bin/bash
# rustOS i18n Build Script
# Builds and deploys all internationalization components

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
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

# Build Rust i18n crate
build_rust_i18n() {
    log "Building rust-i18n crate..."
    cd "$SCRIPT_DIR/rust-i18n"
    
    if command -v cargo &> /dev/null; then
        cargo build --release --workspace
        success "rust-i18n crate built"
    else
        warn "cargo not found, skipping Rust build"
    fi
}

# Build gettext translations
build_gettext() {
    log "Building gettext translations..."
    cd "$SCRIPT_DIR/gettext"
    
    if [[ -f "build.sh" ]]; then
        ./build.sh compile
        success "Gettext translations compiled"
    else
        warn "gettext build.sh not found"
    fi
}

# Install fonts
install_fonts() {
    log "Installing fonts..."
    cd "$SCRIPT_DIR/fonts"
    
    if [[ -f "install.sh" ]]; then
        ./install.sh install
        success "Fonts installed"
    else
        warn "fonts install.sh not found"
    fi
}

# Install input methods
install_input_methods() {
    log "Installing input methods..."
    cd "$SCRIPT_DIR/input-methods"
    
    if [[ -f "install.sh" ]]; then
        ./install.sh install
        success "Input methods installed"
    else
        warn "input-methods install.sh not found"
    fi
}

# Generate locales
generate_locales() {
    log "Generating locales..."
    cd "$SCRIPT_DIR/locale"
    
    if [[ -f "generate.sh" ]]; then
        ./generate.sh generate
        success "Locales generated"
    else
        warn "locale generate.sh not found"
    fi
}

# Setup timezone
setup_timezone() {
    log "Setting up timezone..."
    cd "$SCRIPT_DIR/timezone"
    
    if [[ -f "setup.sh" ]]; then
        ./setup.sh all
        success "Timezone configured"
    else
        warn "timezone setup.sh not found"
    fi
}

# Install keyboard
install_keyboard() {
    log "Installing keyboard configuration..."
    cd "$SCRIPT_DIR/keyboard"
    
    if [[ -f "install.sh" ]]; then
        ./install.sh install
        success "Keyboard configured"
    else
        warn "keyboard install.sh not found"
    fi
}

# Sync translations
sync_translations() {
    log "Syncing translations..."
    cd "$SCRIPT_DIR/translation-management"
    
    if [[ -f "sync.sh" ]]; then
        ./sync.sh all
        success "Translations synced"
    else
        warn "translation-management sync.sh not found"
    fi
}

# Create mkiso overlay
create_overlay() {
    log "Creating mkiso overlay..."
    
    local overlay_dir="$PROJECT_ROOT/i18n/mkiso-overlay"
    mkdir -p "$overlay_dir"
    
    # Run overlay creation for each component
    log "Creating font overlay..."
    cd "$SCRIPT_DIR/fonts"
    [[ -f "install.sh" ]] && ./install.sh overlay
    
    log "Creating input method overlay..."
    cd "$SCRIPT_DIR/input-methods"
    [[ -f "install.sh" ]] && ./install.sh overlay
    
    log "Creating locale overlay..."
    cd "$SCRIPT_DIR/locale"
    [[ -f "generate.sh" ]] && ./generate.sh overlay
    
    log "Creating timezone overlay..."
    cd "$SCRIPT_DIR/timezone"
    [[ -f "setup.sh" ]] && ./setup.sh overlay
    
    log "Creating keyboard overlay..."
    cd "$SCRIPT_DIR/keyboard"
    [[ -f "install.sh" ]] && ./install.sh overlay
    
    log "Creating gettext overlay..."
    cd "$SCRIPT_DIR/gettext"
    [[ -f "build.sh" ]] && ./build.sh overlay
    
    log "Creating translation management overlay..."
    cd "$SCRIPT_DIR/translation-management"
    [[ -f "sync.sh" ]] && ./sync.sh overlay
    
    # Create a manifest of what's in the overlay
    cat > "$overlay_dir/MANIFEST.md" << EOF
# rustOS i18n Overlay Manifest
Generated on: $(date -u +"%Y-%m-%d %H:%M:%S UTC")

## Contents

### Fonts
- Noto Sans, Noto Serif, Noto Sans Mono (all scripts)
- Noto Sans CJK SC/TC/JP/KR
- Noto Sans Arabic, Hebrew, Devanagari, Thai
- Noto Color Emoji
- DejaVu Sans, Serif, Sans Mono
- Liberation Sans, Serif, Mono
- Fontconfig configuration: /etc/fonts/conf.d/99-rustos-fonts.conf

### Input Methods
- fcitx5 with Rime, Chewing, Hangul, Mozc, Anthy, KKC, SKK, Table, Pinyin, Bamboo, CloudPinyin, Unikey
- IBus with Rime, Mozc, Anthy, Hangul, Chewing, Bamboo, Unikey, Table, Typing Booster
- Environment variables: /etc/profile.d/rustos-im.sh
- Autostart: /etc/xdg/autostart/fcitx5.desktop

### Locales
- 100+ locales generated with glibc localedef
- Locale archive: /usr/lib/locale/locale-archive
- Configuration: /etc/locale.conf, /etc/locale.gen
- Profile: /etc/profile.d/locale.sh

### Timezone
- Full tzdata: /usr/share/zoneinfo
- System timezone: /etc/localtime, /etc/timezone
- NTP configuration: /etc/systemd/timesyncd.conf, /etc/chrony.conf
- Profile: /etc/profile.d/timezone.sh

### Keyboard
- XKB: /etc/X11/xorg.conf.d/00-keyboard.conf
- Console: /etc/default/keyboard, /etc/default/console-setup, /etc/vconsole.conf
- 100+ layouts with variants and options

### Gettext
- Compiled MO files: /usr/share/locale/*/LC_MESSAGES/rustos.mo
- 30+ target languages

### Translation Management
- Weblate configuration: weblate.yml
- Crowdin configuration: crowdin.yml
- Sync script: sync.sh

## Deployment

Copy the contents of this directory to the target system root:

\`\`\`bash
cp -r i18n/mkiso-overlay/* /target/root/
\`\`\`

Or use with mkiso:

\`\`\`toml
[profiles.base.overlays]
source = "i18n/mkiso-overlay"
destination = "/"
preserve_permissions = true
preserve_ownership = true
\`\`\`
EOF
    
    success "mkiso overlay created at $overlay_dir"
}

# Verify all components
verify_all() {
    log "Verifying all i18n components..."
    
    local errors=0
    
    # Check Rust crate
    if [[ -f "$SCRIPT_DIR/rust-i18n/target/release/librustos_i18n.rlib" ]] || [[ -f "$SCRIPT_DIR/rust-i18n/target/release/librustos_i18n.so" ]] || [[ -f "$SCRIPT_DIR/rust-i18n/target/release/rustos_i18n.dll" ]]; then
        success "rust-i18n crate: OK"
    else
        warn "rust-i18n crate: Not built"
    fi
    
    # Check fonts
    if command -v fc-list &> /dev/null && fc-list | grep -q "Noto Sans"; then
        success "Fonts: OK"
    else
        warn "Fonts: Not verified"
    fi
    
    # Check input methods
    if command -v fcitx5 &> /dev/null; then
        success "Input methods: OK"
    else
        warn "Input methods: Not installed"
    fi
    
    # Check locales
    if locale -a 2>/dev/null | grep -q "en_US.utf8"; then
        success "Locales: OK"
    else
        warn "Locales: Not generated"
    fi
    
    # Check timezone
    if [[ -f /usr/share/zoneinfo/zone.tab ]]; then
        success "Timezone: OK"
    else
        warn "Timezone: Not configured"
    fi
    
    # Check keyboard
    if [[ -f /etc/X11/xorg.conf.d/00-keyboard.conf ]]; then
        success "Keyboard: OK"
    else
        warn "Keyboard: Not configured"
    fi
    
    # Check gettext
    if [[ -f /usr/share/locale/en_US/LC_MESSAGES/rustos.mo ]] || [[ -f /usr/share/locale/en/LC_MESSAGES/rustos.mo ]]; then
        success "Gettext: OK"
    else
        warn "Gettext: Not compiled"
    fi
}

# Main
main() {
    local action="${1:-all}"
    
    case "$action" in
        rust)
            build_rust_i18n
            ;;
        gettext)
            build_gettext
            ;;
        fonts)
            install_fonts
            ;;
        input-methods)
            install_input_methods
            ;;
        locale)
            generate_locales
            ;;
        timezone)
            setup_timezone
            ;;
        keyboard)
            install_keyboard
            ;;
        sync)
            sync_translations
            ;;
        overlay)
            create_overlay
            ;;
        verify)
            verify_all
            ;;
        all)
            build_rust_i18n
            build_gettext
            install_fonts
            install_input_methods
            generate_locales
            setup_timezone
            install_keyboard
            sync_translations
            create_overlay
            verify_all
            ;;
        *)
            echo "Usage: $0 {rust|gettext|fonts|input-methods|locale|timezone|keyboard|sync|overlay|verify|all}"
            echo ""
            echo "Actions:"
            echo "  rust           - Build rust-i18n crate"
            echo "  gettext        - Compile gettext PO/MO files"
            echo "  fonts          - Install Noto, DejaVu, Liberation fonts"
            echo "  input-methods  - Install fcitx5, IBus, Rime"
            echo "  locale         - Generate glibc locales"
            echo "  timezone       - Configure tzdata and NTP"
            echo "  keyboard       - Configure XKB and console-setup"
            echo "  sync           - Sync translations with Weblate/Crowdin"
            echo "  overlay        - Create mkiso overlay"
            echo "  verify         - Verify all components"
            echo "  all            - Run all actions (default)"
            exit 1
            ;;
    esac
}

main "$@"