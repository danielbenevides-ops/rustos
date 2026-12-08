#!/bin/bash
# Font Installation Script for rustOS
# Installs Noto, DejaVu, Liberation fonts with full Unicode coverage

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
    echo -e "${BLUE}[font-install]${NC} $*"
}

success() {
    echo -e "${GREEN}[font-install]${NC} $*"
}

warn() {
    echo -e "${YELLOW}[font-install]${NC} $*"
}

error() {
    echo -e "${RED}[font-install]${NC} $*" >&2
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

# Install fonts for Void Linux
install_void() {
    log "Installing fonts for Void Linux..."
    
    local packages=(
        "noto-fonts"
        "noto-fonts-cjk"
        "noto-fonts-emoji"
        "noto-fonts-extra"
        "dejavu-fonts-ttf"
        "liberation-fonts-ttf"
        "fontconfig"
        "freetype"
        "harfbuzz"
    )
    
    xbps-install -Sy "${packages[@]}"
}

# Install fonts for Arch Linux
install_arch() {
    log "Installing fonts for Arch Linux..."
    
    local packages=(
        "noto-fonts"
        "noto-fonts-cjk"
        "noto-fonts-emoji"
        "noto-fonts-extra"
        "ttf-dejavu"
        "ttf-liberation"
        "fontconfig"
        "freetype2"
        "harfbuzz"
    )
    
    pacman -Sy --noconfirm "${packages[@]}"
}

# Install fonts for Debian/Ubuntu
install_debian() {
    log "Installing fonts for Debian/Ubuntu..."
    
    local packages=(
        "fonts-noto"
        "fonts-noto-cjk"
        "fonts-noto-color-emoji"
        "fonts-noto-extra"
        "fonts-dejavu"
        "fonts-liberation2"
        "fontconfig"
        "libfreetype6"
        "libharfbuzz0b"
    )
    
    apt-get update
    apt-get install -y "${packages[@]}"
}

# Install fonts for Fedora
install_fedora() {
    log "Installing fonts for Fedora..."
    
    local packages=(
        "google-noto-fonts"
        "google-noto-cjk-fonts"
        "google-noto-emoji-fonts"
        "google-noto-fonts-common"
        "dejavu-fonts-all"
        "liberation-fonts"
        "fontconfig"
        "freetype"
        "harfbuzz"
    )
    
    dnf install -y "${packages[@]}"
}

# Install fonts for openSUSE
install_opensuse() {
    log "Installing fonts for openSUSE..."
    
    local packages=(
        "google-noto-fonts"
        "google-noto-cjk-fonts"
        "google-noto-emoji-fonts"
        "google-noto-fonts-common"
        "dejavu-fonts"
        "liberation-fonts"
        "fontconfig"
        "freetype2"
        "harfbuzz"
    )
    
    zypper install -y "${packages[@]}"
}

# Install fonts for Alpine
install_alpine() {
    log "Installing fonts for Alpine..."
    
    local packages=(
        "noto-fonts"
        "noto-fonts-cjk"
        "noto-fonts-emoji"
        "ttf-dejavu"
        "ttf-liberation"
        "fontconfig"
        "freetype"
        "harfbuzz"
    )
    
    apk add "${packages[@]}"
}

# Install fonts for Gentoo
install_gentoo() {
    log "Installing fonts for Gentoo..."
    
    emerge --ask media-fonts/noto media-fonts/noto-cjk media-fonts/noto-emoji \
        media-fonts/dejavu media-fonts/liberation-fonts \
        media-libs/fontconfig media-libs/freetype media-libs/harfbuzz
}

# Configure fontconfig
configure_fontconfig() {
    log "Configuring fontconfig..."
    
    local config_dir="/etc/fonts"
    local conf_d="$config_dir/conf.d"
    
    mkdir -p "$conf_d"
    
    # Create rustOS font configuration
    cat > "$conf_d/99-rustos-fonts.conf" << 'EOF'
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
  <!-- rustOS font configuration -->
  
  <!-- Default font families -->
  <alias>
    <family>sans-serif</family>
    <prefer>
      <family>Noto Sans</family>
      <family>DejaVu Sans</family>
      <family>Liberation Sans</family>
      <family>Noto Sans CJK SC</family>
      <family>Noto Sans CJK TC</family>
      <family>Noto Sans Arabic</family>
      <family>Noto Sans Hebrew</family>
      <family>Noto Sans Devanagari</family>
      <family>Noto Sans Thai</family>
      <family>Noto Color Emoji</family>
    </prefer>
  </alias>

  <alias>
    <family>serif</family>
    <prefer>
      <family>Noto Serif</family>
      <family>DejaVu Serif</family>
      <family>Liberation Serif</family>
      <family>Noto Serif CJK SC</family>
      <family>Noto Serif CJK TC</family>
      <family>Noto Serif Arabic</family>
      <family>Noto Serif Hebrew</family>
      <family>Noto Serif Devanagari</family>
    </prefer>
  </alias>

  <alias>
    <family>monospace</family>
    <prefer>
      <family>Noto Sans Mono</family>
      <family>DejaVu Sans Mono</family>
      <family>Liberation Mono</family>
      <family>Noto Sans Mono CJK SC</family>
      <family>Noto Sans Mono CJK TC</family>
      <family>Noto Sans Mono Arabic</family>
      <family>Noto Sans Mono Hebrew</family>
    </prefer>
  </alias>

  <alias>
    <family>emoji</family>
    <prefer>
      <family>Noto Color Emoji</family>
      <family>Twemoji Mozilla</family>
      <family>Apple Color Emoji</family>
      <family>Segoe UI Emoji</family>
    </prefer>
  </alias>

  <!-- Font substitutions for common fonts -->
  <match target="pattern">
    <test name="family"><string>Helvetica</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Sans</string></edit>
  </match>

  <match target="pattern">
    <test name="family"><string>Arial</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Sans</string></edit>
  </match>

  <match target="pattern">
    <test name="family"><string>Times New Roman</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Serif</string></edit>
  </match>

  <match target="pattern">
    <test name="family"><string>Courier New</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Sans Mono</string></edit>
  </match>

  <!-- CJK substitutions -->
  <match target="pattern">
    <test name="family"><string>MS Gothic</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Sans CJK SC</string></edit>
  </match>

  <match target="pattern">
    <test name="family"><string>MS Mincho</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Serif CJK SC</string></edit>
  </match>

  <match target="pattern">
    <test name="family"><string>SimSun</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Serif CJK SC</string></edit>
  </match>

  <match target="pattern">
    <test name="family"><string>SimHei</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Sans CJK SC</string></edit>
  </match>

  <match target="pattern">
    <test name="family"><string>Microsoft YaHei</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Sans CJK SC</string></edit>
  </match>

  <match target="pattern">
    <test name="family"><string>PingFang SC</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Sans CJK SC</string></edit>
  </match>

  <match target="pattern">
    <test name="family"><string>Hiragino Sans GB</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Sans CJK SC</string></edit>
  </match>

  <match target="pattern">
    <test name="family"><string>Nanum Gothic</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Sans CJK KR</string></edit>
  </match>

  <match target="pattern">
    <test name="family"><string>Apple SD Gothic Neo</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Sans CJK KR</string></edit>
  </match>

  <match target="pattern">
    <test name="family"><string>Malgun Gothic</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Sans CJK KR</string></edit>
  </match>

  <!-- Rendering settings -->
  <match target="font">
    <edit name="hinting" mode="assign"><bool>true</bool></edit>
    <edit name="hintstyle" mode="assign"><const>hintslight</const></edit>
    <edit name="antialias" mode="assign"><bool>true</bool></edit>
    <edit name="rgba" mode="assign"><const>rgb</const></edit>
    <edit name="lcdfilter" mode="assign"><const>lcddefault</const></edit>
    <edit name="autohint" mode="assign"><bool>true</bool></edit>
  </match>

  <!-- Disable bitmap fonts -->
  <selectfont>
    <rejectfont>
      <pattern>
        <patelt name="scalable"><bool>false</bool></patelt>
      </pattern>
    </rejectfont>
  </selectfont>

  <!-- Language-specific font preferences -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>ar</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Arabic</string>
      <string>Noto Serif Arabic</string>
    </edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>he</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Hebrew</string>
      <string>Noto Serif Hebrew</string>
    </edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>zh</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans CJK SC</string>
      <string>Noto Serif CJK SC</string>
    </edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>ja</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans CJK JP</string>
      <string>Noto Serif CJK JP</string>
    </edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>ko</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans CJK KR</string>
      <string>Noto Serif CJK KR</string>
    </edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>hi</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Devanagari</string>
      <string>Noto Serif Devanagari</string>
    </edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>th</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Thai</string>
      <string>Noto Serif Thai</string>
    </edit>
  </match>

</fontconfig>
EOF
    
    # Rebuild font cache
    log "Rebuilding font cache..."
    fc-cache -f -v
    
    success "Fontconfig configured"
}

# Verify font installation
verify_fonts() {
    log "Verifying font installation..."
    
    local required_fonts=(
        "Noto Sans"
        "Noto Sans CJK SC"
        "Noto Sans Arabic"
        "Noto Sans Hebrew"
        "Noto Sans Devanagari"
        "Noto Sans Thai"
        "Noto Color Emoji"
        "DejaVu Sans"
        "Liberation Sans"
    )
    
    local missing=()
    
    for font in "${required_fonts[@]}"; do
        if ! fc-list | grep -q "$font"; then
            missing+=("$font")
        fi
    done
    
    if [[ ${#missing[@]} -gt 0 ]]; then
        warn "Some fonts may be missing: ${missing[*]}"
        return 1
    fi
    
    success "All required fonts verified"
}

# Create mkiso overlay for fonts
create_font_overlay() {
    log "Creating mkiso font overlay..."
    
    local overlay_dir="$PROJECT_ROOT/i18n/mkiso-overlay"
    local fonts_overlay="$overlay_dir/usr/share/fonts"
    local fontconfig_overlay="$overlay_dir/etc/fonts"
    
    mkdir -p "$fonts_overlay"/{noto,dejavu,liberation}
    mkdir -p "$fontconfig_overlay/conf.d"
    
    # Copy font files
    local font_dirs=(
        "/usr/share/fonts/noto"
        "/usr/share/fonts/dejavu"
        "/usr/share/fonts/liberation"
        "/usr/share/fonts/TTF"
        "/usr/share/fonts/OTF"
    )
    
    for dir in "${font_dirs[@]}"; do
        if [[ -d "$dir" ]]; then
            cp -r "$dir"/* "$fonts_overlay/" 2>/dev/null || true
        fi
    done
    
    # Copy fontconfig
    cp "/etc/fonts/conf.d/99-rustos-fonts.conf" "$fontconfig_overlay/conf.d/"
    
    # Copy fonts.conf if exists
    if [[ -f "/etc/fonts/fonts.conf" ]]; then
        cp "/etc/fonts/fonts.conf" "$fontconfig_overlay/"
    fi
    
    success "Font overlay created at $overlay_dir"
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
                opensuse*) install_opensuse ;;
                alpine) install_alpine ;;
                gentoo) install_gentoo ;;
                *) error "Unsupported distribution: $distro"; exit 1 ;;
            esac
            configure_fontconfig
            verify_fonts
            ;;
        configure)
            configure_fontconfig
            ;;
        verify)
            verify_fonts
            ;;
        overlay)
            create_font_overlay
            ;;
        all)
            case "$distro" in
                void) install_void ;;
                arch) install_arch ;;
                debian|ubuntu) install_debian ;;
                fedora) install_fedora ;;
                opensuse*) install_opensuse ;;
                alpine) install_alpine ;;
                gentoo) install_gentoo ;;
                *) error "Unsupported distribution: $distro"; exit 1 ;;
            esac
            configure_fontconfig
            verify_fonts
            create_font_overlay
            ;;
        *)
            echo "Usage: $0 {install|configure|verify|overlay|all}"
            exit 1
            ;;
    esac
}

main "$@"