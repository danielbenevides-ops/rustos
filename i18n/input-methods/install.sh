#!/bin/bash
# Input Method Installation Script for rustOS
# Installs fcitx5, ibus, fcitx5-rime with full language support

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
    echo -e "${BLUE}[input-method-install]${NC} $*"
}

success() {
    echo -e "${GREEN}[input-method-install]${NC} $*"
}

warn() {
    echo -e "${YELLOW}[input-method-install]${NC} $*"
}

error() {
    echo -e "${RED}[input-method-install]${NC} $*" >&2
}

# Detect distribution
detect_distro() {
    if [[ -f /etc/os-release ]]; then
        . /etc/os-release
        echo "$ID"
    elif [[ -f /etc/void-release ]]; then
        echo "void"
    else
        echo "unknown"
    fi
}

# Install for Void Linux
install_void() {
    log "Installing input methods for Void Linux..."
    
    local packages=(
        "fcitx5"
        "fcitx5-rime"
        "fcitx5-chewing"
        "fcitx5-hangul"
        "fcitx5-mozc"
        "fcitx5-anthy"
        "fcitx5-kkc"
        "fcitx5-skk"
        "fcitx5-table"
        "fcitx5-pinyin"
        "fcitx5-bamboo"
        "fcitx5-cloudpinyin"
        "fcitx5-unikey"
        "fcitx5-gtk"
        "fcitx5-qt"
        "rime-data"
        "librime"
        "rime-prelude"
        "rime-essay"
        "rime-ipa"
        "ibus"
        "ibus-rime"
        "ibus-mozc"
        "ibus-anthy"
        "ibus-hangul"
        "ibus-chewing"
        "ibus-bamboo"
        "ibus-unikey"
        "ibus-table"
        "ibus-typing-booster"
    )
    
    xbps-install -Sy "${packages[@]}"
}

# Install for Arch Linux
install_arch() {
    log "Installing input methods for Arch Linux..."
    
    local packages=(
        "fcitx5-im"
        "fcitx5-rime"
        "fcitx5-chewing"
        "fcitx5-hangul"
        "fcitx5-mozc"
        "fcitx5-anthy"
        "fcitx5-kkc"
        "fcitx5-skk"
        "fcitx5-table-other"
        "fcitx5-pinyin-zhuyin"
        "fcitx5-bamboo"
        "fcitx5-cloudpinyin"
        "fcitx5-unikey"
        "fcitx5-gtk"
        "fcitx5-qt"
        "rime-data"
        "librime"
        "rime-prelude"
        "rime-essay"
        "ibus"
        "ibus-rime"
        "ibus-mozc"
        "ibus-anthy"
        "ibus-hangul"
        "ibus-chewing"
        "ibus-bamboo"
        "ibus-unikey"
        "ibus-table"
        "ibus-typing-booster"
    )
    
    pacman -Sy --noconfirm "${packages[@]}"
}

# Install for Debian/Ubuntu
install_debian() {
    log "Installing input methods for Debian/Ubuntu..."
    
    local packages=(
        "fcitx5"
        "fcitx5-rime"
        "fcitx5-chewing"
        "fcitx5-hangul"
        "fcitx5-mozc"
        "fcitx5-anthy"
        "fcitx5-kkc"
        "fcitx5-skk"
        "fcitx5-table"
        "fcitx5-pinyin"
        "fcitx5-bamboo"
        "fcitx5-cloudpinyin"
        "fcitx5-unikey"
        "fcitx5-gtk"
        "fcitx5-qt"
        "rime-data"
        "librime"
        "rime-prelude"
        "rime-essay"
        "ibus"
        "ibus-rime"
        "ibus-mozc"
        "ibus-anthy"
        "ibus-hangul"
        "ibus-chewing"
        "ibus-bamboo"
        "ibus-unikey"
        "ibus-table"
        "ibus-typing-booster"
    )
    
    apt-get update
    apt-get install -y "${packages[@]}"
}

# Install for Fedora
install_fedora() {
    log "Installing input methods for Fedora..."
    
    local packages=(
        "fcitx5"
        "fcitx5-rime"
        "fcitx5-chewing"
        "fcitx5-hangul"
        "fcitx5-mozc"
        "fcitx5-anthy"
        "fcitx5-kkc"
        "fcitx5-skk"
        "fcitx5-table"
        "fcitx5-pinyin"
        "fcitx5-bamboo"
        "fcitx5-cloudpinyin"
        "fcitx5-unikey"
        "fcitx5-gtk"
        "fcitx5-qt"
        "rime-data"
        "librime"
        "rime-prelude"
        "rime-essay"
        "ibus"
        "ibus-rime"
        "ibus-mozc"
        "ibus-anthy"
        "ibus-hangul"
        "ibus-chewing"
        "ibus-bamboo"
        "ibus-unikey"
        "ibus-table"
        "ibus-typing-booster"
    )
    
    dnf install -y "${packages[@]}"
}

# Configure fcitx5
configure_fcitx5() {
    log "Configuring fcitx5..."
    
    local config_dir="$HOME/.config/fcitx5"
    local global_config_dir="/etc/fcitx5"
    
    mkdir -p "$config_dir"/{conf,profile}
    mkdir -p "$global_config_dir"/{conf,profile}
    
    # Create main config
    cat > "$config_dir/profile" << 'EOF'
[Groups/0]
Name=Default
Default Layout=us
DefaultIM=rime

[Groups/0/Items/0]
Name=keyboard-us
Layout=
Variant=

[Groups/0/Items/1]
Name=rime
Layout=

[Groups/1]
Name=Chinese
Default Layout=us
DefaultIM=rime

[Groups/1/Items/0]
Name=keyboard-us
Layout=
Variant=

[Groups/1/Items/1]
Name=rime
Layout=

[GroupOrder]
0=Default
1=Chinese
EOF
    
    # Create fcitx5 config
    cat > "$config_dir/conf/fcitx5.classicui.config" << 'EOF'
[ClassicUI]
# Use vertical candidate window
VerticalCandidateList=true
# Font
Font="Noto Sans 10"
# Theme
Theme=default
# Per screen DPI
PerScreenDPI=true
# Candidate word count
CandidateWordCount=9
EOF
    
    # Create hotkey config
    cat > "$config_dir/conf/hotkey.config" << 'EOF'
[Hotkey]
# Trigger input method
TriggerKey=Control+space
# Switch input method
SwitchKey=Control+Shift
# Switch forward
SwitchForwardKey=Super+space
# Switch backward
SwitchBackwardKey=Super+Shift+space
# Toggle full/half width
FullHalfKey=Shift+space
# Toggle Chinese/English punctuation
PunctuationKey=Control+period
EOF
    
    # Create rime config
    cat > "$config_dir/conf/rime.config" << 'EOF'
[RIME]
# Default schema
DefaultSchema=luna_pinyin
# Schema list
SchemaList=luna_pinyin;luna_pinyin_simp;luna_pinyin_fluency;double_pinyin;double_pinyin_flypy;bopomofo;bopomofo_tw;cangjie5;cangjie5_tw;quick5;quick5_tw;wubi86;wubi86_tw;terra_pinyin;terra_pinyin_simp
# Ascii mode
AsciiMode=true
# Full width punctuation
FullWidthPunct=false
EOF
    
    success "fcitx5 configured"
}

# Configure IBus
configure_ibus() {
    log "Configuring IBus..."
    
    local config_dir="$HOME/.config/ibus"
    mkdir -p "$config_dir"
    
    # Create IBus config
    cat > "$config_dir/bus.conf" << 'EOF'
[bus]
# Panel position
panel-position=bottom
# Show language icon
show-icon=true
# Use system theme
use-system-theme=true
# Preload engines
preload-engines=rime;mozc;anthy;hangul;chewing;bamboo;unikey;table;typing-booster
EOF
    
    # Create engine configs
    mkdir -p "$config_dir/engine"
    
    # Rime engine config
    cat > "$config_dir/engine/rime.conf" << 'EOF'
[engine/rime]
# Default schema
default-schema=luna_pinyin
# Enable schemas
enabled-schemas=luna_pinyin;luna_pinyin_simp;luna_pinyin_fluency;double_pinyin;bopomofo;cangjie5;quick5;wubi86;terra_pinyin
EOF
    
    success "IBus configured"
}

# Configure environment variables
configure_environment() {
    log "Configuring environment variables..."
    
    local profile_file="/etc/profile.d/rustos-im.sh"
    
    cat > "$profile_file" << 'EOF'
# rustOS Input Method Environment
export GTK_IM_MODULE=fcitx
export QT_IM_MODULE=fcitx
export XMODIFIERS=@im=fcitx
export SDL_IM_MODULE=fcitx
export GLFW_IM_MODULE=fcitx

# For Wayland
export QT_QPA_PLATFORMTHEME=qt5ct
export QT_WAYLAND_DISABLE_WINDOWDECORATION=1

# For X11 legacy apps
export XIM=fcitx
export XIM_PROGRAM=fcitx5
export XIM_ARGS="-d"
EOF
    
    # Also create for user
    local user_profile="$HOME/.profile"
    if ! grep -q "GTK_IM_MODULE=fcitx" "$user_profile" 2>/dev/null; then
        cat >> "$user_profile" << 'EOF'

# rustOS Input Method Environment
export GTK_IM_MODULE=fcitx
export QT_IM_MODULE=fcitx
export XMODIFIERS=@im=fcitx
export SDL_IM_MODULE=fcitx
export GLFW_IM_MODULE=fcitx
EOF
    fi
    
    success "Environment variables configured"
}

# Configure Rime
configure_rime() {
    log "Configuring Rime..."
    
    local user_data_dir="$HOME/.local/share/rime"
    local build_dir="$HOME/.cache/rime"
    
    mkdir -p "$user_data_dir"
    mkdir -p "$build_dir"
    
    # Create default.yaml
    cat > "$user_data_dir/default.yaml" << 'EOF'
# Rime default settings
patch:
  # Default schema
  schema_list:
    - schema: luna_pinyin
    - schema: luna_pinyin_simp
    - schema: luna_pinyin_fluency
    - schema: double_pinyin
    - schema: double_pinyin_flypy
    - schema: bopomofo
    - schema: bopomofo_tw
    - schema: cangjie5
    - schema: cangjie5_tw
    - schema: quick5
    - schema: quick5_tw
    - schema: wubi86
    - schema: wubi86_tw
    - schema: terra_pinyin
    - schema: terra_pinyin_simp
  
  # Key bindings
  key_binder:
    bindings:
      - {accept: "Control+p", send: Up, when: composing}
      - {accept: "Control+n", send: Down, when: composing}
      - {accept: "Control+b", send: Left, when: composing}
      - {accept: "Control+f", send: Right, when: composing}
      - {accept: "Control+a", send: Home, when: composing}
      - {accept: "Control+e", send: End, when: composing}
      - {accept: "Control+d", send: Delete, when: composing}
      - {accept: "Control+k", send: "Shift+Delete", when: composing}
      - {accept: "Control+h", send: BackSpace, when: composing}
      - {accept: "Control+g", send: Escape, when: composing}
      - {accept: "Control+bracketleft", send: Escape, when: composing}
      - {accept: "Shift+space", toggle: full_shape, when: always}
      - {accept: "Control+period", toggle: ascii_punct, when: always}
      - {accept: "Control+Shift+1", select: .next, when: always}
      - {accept: "Control+Shift+2", select: .prev, when: always}
      - {accept: "Control+grave", toggle: ascii_mode, when: always}
  
  # Style
  style:
    font_face: "Noto Sans"
    font_point: 10
    horizontal: false
    inline_preedit: true
    candidate_spacing: 5
    border: 2
    round_corner: 5
  
  # ASCII mode
  ascii_composer:
    good_old_caps_lock: true
    switch_key:
      Shift_L: commit_code
      Shift_R: commit_code
      Control_L: noop
      Control_R: noop
      Caps_Lock: clear
      Eisu_toggle: clear
  
  # Spelling
  speller:
    alphabet: "zyxwvutsrqponmlkjihgfedcba"
    initials: "zyxwvutsrqponmlkjihgfedcba"
    delimiter: " '"
    algebra:
      - erase/^xx$/
      - derive/^([jqxy])u$/$1v/
      - derive/^([aoe])([ioun])$/$1$1$2/
      - xform/^([aoe])(ng)?$/$1$2/
      - xform/iu$/iou/
      - xform/ui$/uei/
      - xform/iu$/iou/
      - xform/([dtngkhrzcs])o(u|ng)$/$1$2/
      - xform/([dtngkhrzcs])u(i|an|en|ang|eng)$/$1$2/
      - xform/^([jqxy])v$/$1u/
      - xform/([jqxy])u$/$1v/
EOF
    
    # Create custom dictionary
    cat > "$user_data_dir/custom.dict.yaml" << 'EOF'
---
name: custom
version: "1.0"
sort: by_weight
use_preset_vocabulary: true
max_phrase_length: 7
min_phrase_weight: 100
...

# Custom entries
rustOS		ru si tei o es	1000
rust		la si tei	1000
Cargo		ka a go	1000
crates.io	kureitsu dotto ai o	1000
EOF
    
    success "Rime configured"
}

# Create autostart entries
create_autostart() {
    log "Creating autostart entries..."
    
    local autostart_dir="$HOME/.config/autostart"
    mkdir -p "$autostart_dir"
    
    # fcitx5 autostart
    cat > "$autostart_dir/fcitx5.desktop" << 'EOF'
[Desktop Entry]
Type=Application
Name=Fcitx5
Comment=Fcitx5 Input Method Framework
Exec=fcitx5 -d
OnlyShowIn=GNOME;KDE;XFCE;MATE;LXDE;LXQt;Wayland;
X-GNOME-Autostart-Phase=Applications
EOF
    
    # IBus autostart (disabled by default)
    cat > "$autostart_dir/ibus.desktop" << 'EOF'
[Desktop Entry]
Type=Application
Name=IBus
Comment=IBus Input Method Framework
Exec=ibus-daemon -drx
OnlyShowIn=GNOME;KDE;XFCE;MATE;LXDE;LXQt;Wayland;
X-GNOME-Autostart-Phase=Applications
Hidden=true
EOF
    
    success "Autostart entries created"
}

# Create mkiso overlay
create_overlay() {
    log "Creating mkiso overlay for input methods..."
    
    local overlay_dir="$PROJECT_ROOT/i18n/mkiso-overlay"
    local fcitx5_overlay="$overlay_dir/etc/fcitx5"
    local ibus_overlay="$overlay_dir/etc/ibus"
    local profile_overlay="$overlay_dir/etc/profile.d"
    local autostart_overlay="$overlay_dir/etc/xdg/autostart"
    
    mkdir -p "$fcitx5_overlay"/{conf,profile}
    mkdir -p "$ibus_overlay"
    mkdir -p "$profile_overlay"
    mkdir -p "$autostart_overlay"
    
    # Copy configs
    cp -r "/etc/fcitx5/"* "$fcitx5_overlay/" 2>/dev/null || true
    cp -r "/etc/ibus/"* "$ibus_overlay/" 2>/dev/null || true
    cp "/etc/profile.d/rustos-im.sh" "$profile_overlay/" 2>/dev/null || true
    cp "/etc/xdg/autostart/fcitx5.desktop" "$autostart_overlay/" 2>/dev/null || true
    
    success "Input method overlay created at $overlay_dir"
}

# Verify installation
verify_installation() {
    log "Verifying input method installation..."
    
    local commands=("fcitx5" "rime_deployer" "ibus-daemon")
    local missing=()
    
    for cmd in "${commands[@]}"; do
        if ! command -v "$cmd" &> /dev/null; then
            missing+=("$cmd")
        fi
    done
    
    if [[ ${#missing[@]} -gt 0 ]]; then
        warn "Some commands not found: ${missing[*]}"
        return 1
    fi
    
    # Check rime schemas
    local schema_dir="/usr/share/rime-data"
    if [[ -d "$schema_dir" ]]; then
        local schemas=$(ls "$schema_dir"/*.schema.yaml 2>/dev/null | wc -l)
        log "Found $schemas Rime schemas"
    fi
    
    success "Input method installation verified"
}

# Main
main() {
    local action="${1:-all}"
    local distro
    distro=$(detect_distro)
    
    log "Detected distribution: $distro"
    
    case "$action" in
        install)
            case "$distro" in
                void) install_void ;;
                arch) install_arch ;;
                debian|ubuntu) install_debian ;;
                fedora) install_fedora ;;
                *) error "Unsupported distribution: $distro"; exit 1 ;;
            esac
            configure_fcitx5
            configure_ibus
            configure_environment
            configure_rime
            create_autostart
            verify_installation
            ;;
        configure)
            configure_fcitx5
            configure_ibus
            configure_environment
            configure_rime
            create_autostart
            ;;
        verify)
            verify_installation
            ;;
        overlay)
            create_overlay
            ;;
        all)
            case "$distro" in
                void) install_void ;;
                arch) install_arch ;;
                debian|ubuntu) install_debian ;;
                fedora) install_fedora ;;
                *) error "Unsupported distribution: $distro"; exit 1 ;;
            esac
            configure_fcitx5
            configure_ibus
            configure_environment
            configure_rime
            create_autostart
            verify_installation
            create_overlay
            ;;
        *)
            echo "Usage: $0 {install|configure|verify|overlay|all}"
            exit 1
            ;;
    esac
}

main "$@"