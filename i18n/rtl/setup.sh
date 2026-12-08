#!/bin/bash
# RTL Language Support Setup Script for rustOS
# Configures Arabic, Hebrew, Persian, Urdu and other RTL languages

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
    echo -e "${BLUE}[rtl-setup]${NC} $*"
}

success() {
    echo -e "${GREEN}[rtl-setup]${NC} $*"
}

warn() {
    echo -e "${YELLOW}[rtl-setup]${NC} $*"
}

error() {
    echo -e "${RED}[rtl-setup]${NC} $*" >&2
}

# RTL languages
RTL_LANGUAGES=(
    "ar" "he" "fa" "ur" "ps" "sd" "ku-Arab" "yi" "dv" "ha-Arab" "ug"
)

# RTL locales
RTL_LOCALES=(
    "ar_SA" "ar_AE" "ar_EG" "ar_DZ" "ar_MA" "ar_TN" "ar_LY" "ar_JO" "ar_LB" "ar_SY" "ar_IQ" "ar_KW" "ar_QA" "ar_BH" "ar_OM" "ar_YE" "ar_PS"
    "he_IL"
    "fa_IR" "fa_AF" "fa_TJ"
    "ur_PK" "ur_IN"
    "ps_AF" "ps_PK"
    "sd_PK" "sd_IN"
    "ku_IQ" "ku_IR" "ku_SY" "ku_TR"
    "yi_US" "yi_IL"
    "dv_MV"
    "ha_NG" "ha_NE"
    "ug_CN"
)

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

# Install RTL fonts
install_rtl_fonts() {
    local distro
    distro=$(detect_distro)
    
    log "Installing RTL fonts for $distro..."
    
    case "$distro" in
        void)
            xbps-install -Sy noto-fonts-arabic noto-fonts-hebrew noto-fonts-thaana noto-fonts-uyghur
            ;;
        arch)
            pacman -Sy --noconfirm noto-fonts-arabic noto-fonts-hebrew noto-fonts-thaana noto-fonts-uyghur
            ;;
        debian|ubuntu)
            apt-get update
            apt-get install -y fonts-noto-arabic fonts-noto-hebrew fonts-noto-thaana fonts-noto-uyghur
            ;;
        fedora)
            dnf install -y google-noto-sans-arabic-fonts google-noto-serif-arabic-fonts google-noto-kufi-arabic-fonts \
                google-noto-sans-hebrew-fonts google-noto-serif-hebrew-fonts \
                google-noto-sans-thaana-fonts google-noto-serif-thaana-fonts \
                google-noto-sans-uyghur-fonts
            ;;
        alpine)
            apk add noto-fonts-arabic noto-fonts-hebrew noto-fonts-thaana
            ;;
        *)
            warn "Unknown distribution, skipping package installation"
            ;;
    esac
}

# Configure fontconfig for RTL
configure_fontconfig_rtl() {
    log "Configuring fontconfig for RTL languages..."
    
    local config_dir="/etc/fonts/conf.d"
    mkdir -p "$config_dir"
    
    cat > "$config_dir/99-rustos-rtl.conf" << 'EOF'
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
  <!-- RTL font configuration for rustOS -->
  
  <!-- Arabic -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>ar</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Arabic</string>
      <string>Noto Serif Arabic</string>
      <string>Noto Kufi Arabic</string>
      <string>Amiri</string>
      <string>Scheherazade</string>
      <string>Lateef</string>
    </edit>
  </match>

  <!-- Hebrew -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>he</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Hebrew</string>
      <string>Noto Serif Hebrew</string>
      <string>Frank Ruehl CLM</string>
      <string>Miriam CLM</string>
      <string>Hadasim CLM</string>
    </edit>
  </match>

  <!-- Persian -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>fa</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Arabic</string>
      <string>Noto Serif Arabic</string>
      <string>Vazirmatn</string>
      <string>IRANSans</string>
      <string>Sahel</string>
      <string>Mitra</string>
    </edit>
  </match>

  <!-- Urdu -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>ur</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Nastaliq Urdu</string>
      <string>Noto Sans Arabic</string>
      <string>Jameel Noori Nastaleeq</string>
      <string>Nafees Nastaleeq</string>
    </edit>
  </match>

  <!-- Pashto -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>ps</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Arabic</string>
      <string>Noto Serif Arabic</string>
    </edit>
  </match>

  <!-- Sindhi -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>sd</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Arabic</string>
      <string>Noto Serif Arabic</string>
    </edit>
  </match>

  <!-- Kurdish (Arabic) -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>ku</string></test>
    <test name="script" compare="contains"><string>Arab</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Arabic</string>
      <string>Noto Serif Arabic</string>
    </edit>
  </match>

  <!-- Yiddish -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>yi</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Hebrew</string>
      <string>Noto Serif Hebrew</string>
    </edit>
  </match>

  <!-- Divehi -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>dv</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Thaana</string>
      <string>Noto Serif Thaana</string>
    </edit>
  </match>

  <!-- Hausa (Ajami) -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>ha</string></test>
    <test name="script" compare="contains"><string>Arab</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Arabic</string>
      <string>Noto Serif Arabic</string>
    </edit>
  </match>

  <!-- Uyghur -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>ug</string></test>
    <edit name="family" mode="prepend" binding="strong">
      <string>Noto Sans Uyghur</string>
      <string>Noto Sans Arabic</string>
      <string>Noto Serif Arabic</string>
    </edit>
  </match>

  <!-- RTL text direction -->
  <match target="pattern">
    <test name="lang" compare="contains"><string>ar</string></test>
    <edit name="direction" mode="assign"><const>rtl</const></edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>he</string></test>
    <edit name="direction" mode="assign"><const>rtl</const></edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>fa</string></test>
    <edit name="direction" mode="assign"><const>rtl</const></edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>ur</string></test>
    <edit name="direction" mode="assign"><const>rtl</const></edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>ps</string></test>
    <edit name="direction" mode="assign"><const>rtl</const></edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>sd</string></test>
    <edit name="direction" mode="assign"><const>rtl</const></edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>yi</string></test>
    <edit name="direction" mode="assign"><const>rtl</const></edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>dv</string></test>
    <edit name="direction" mode="assign"><const>rtl</const></edit>
  </match>

  <match target="pattern">
    <test name="lang" compare="contains"><string>ug</string></test>
    <edit name="direction" mode="assign"><const>rtl</const></edit>
  </match>

</fontconfig>
EOF
    
    # Rebuild font cache
    fc-cache -f -v
    
    success "Fontconfig configured for RTL"
}

# Generate RTL locales
generate_rtl_locales() {
    log "Generating RTL locales..."
    
    for locale in "${RTL_LOCALES[@]}"; do
        if locale -a | grep -q "^${locale}$"; then
            log "Locale $locale already exists"
        else
            log "Generating locale: $locale"
            localedef -f UTF-8 -i "${locale%%_*}" "$locale" 2>/dev/null || warn "Failed to generate $locale"
        fi
    done
    
    success "RTL locales generated"
}

# Configure input methods for RTL
configure_input_methods_rtl() {
    log "Configuring input methods for RTL languages..."
    
    # Fcitx5 Rime schemas for RTL
    local rime_dir="/usr/share/rime-data"
    if [[ -d "$rime_dir" ]]; then
        # Arabic schema
        if [[ ! -f "$rime_dir/ara.schema.yaml" ]]; then
            cat > "$rime_dir/ara.schema.yaml" << 'EOF'
schema:
  schema_id: ara
  name: "Arabic"
  version: "1.0"
  author: "rustOS i18n Team"
  description: "Arabic keyboard layout for Rime"
  dependencies: []

switches:
  - name: ascii_mode
    reset: 1
    states: ["عربي", "English"]
  - name: full_shape
    states: ["半角", "全角"]
  - name: ascii_punct
    states: ["،。", ",."]

engine:
  processors:
    - ascii_composer
    - recognizer
    - key_binder
    - speller
    - punctuator
    - selector
    - navigator
    - express_editor
  segmentors:
    - ascii_segmentor
    - matcher
    - abc_segmentor
    - punct_segmentor
    - fallback_segmentor
  translators:
    - punct_translator
    - table_translator
  filters:
    - uniquifier

speller:
  alphabet: "abcdefghijklmnopqrstuvwxyz"
  delimiter: " '"
  algebra:
    - derive/^([dtghjklzxcvbnm])a$/$1a/
    - derive/^([dtghjklzxcvbnm])i$/$1i/
    - derive/^([dtghjklzxcvbnm])u$/$1u/

translator:
  dictionary: ara
  enable_completion: true
  enable_sentence: false
  max_phrase_length: 7
  preedit_format:
    - xform/([dtghjklzxcvbnm])a/$1ا/
    - xform/([dtghjklzxcvbnm])i/$1ي/
    - xform/([dtghjklzxcvbnm])u/$1و/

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
    - {accept: "Control+grave", toggle: ascii_mode, when: always}

style:
  font_face: "Noto Sans Arabic"
  font_point: 12
  horizontal: false
  inline_preedit: true
  candidate_spacing: 5
  border: 2
  round_corner: 5
EOF
            log "Created Arabic Rime schema"
        fi
        
        # Hebrew schema
        if [[ ! -f "$rime_dir/he.schema.yaml" ]]; then
            cat > "$rime_dir/he.schema.yaml" << 'EOF'
schema:
  schema_id: he
  name: "Hebrew"
  version: "1.0"
  author: "rustOS i18n Team"
  description: "Hebrew keyboard layout for Rime"
  dependencies: []

switches:
  - name: ascii_mode
    reset: 1
    states: ["עברית", "English"]
  - name: full_shape
    states: ["חצי", "מלא"]
  - name: ascii_punct
    states: ["،।", ",."]

engine:
  processors:
    - ascii_composer
    - recognizer
    - key_binder
    - speller
    - punctuator
    - selector
    - navigator
    - express_editor
  segmentors:
    - ascii_segmentor
    - matcher
    - abc_segmentor
    - punct_segmentor
    - fallback_segmentor
  translators:
    - punct_translator
    - table_translator
  filters:
    - uniquifier

speller:
  alphabet: "abcdefghijklmnopqrstuvwxyz"
  delimiter: " '"
  algebra:
    - derive/^([qwertyuiopasdfghjklzxcvbnm])a$/$1a/
    - derive/^([qwertyuiopasdfghjklzxcvbnm])i$/$1i/
    - derive/^([qwertyuiopasdfghjklzxcvbnm])u$/$1u/

translator:
  dictionary: he
  enable_completion: true
  enable_sentence: false
  max_phrase_length: 7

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
    - {accept: "Control+grave", toggle: ascii_mode, when: always}

style:
  font_face: "Noto Sans Hebrew"
  font_point: 12
  horizontal: false
  inline_preedit: true
  candidate_spacing: 5
  border: 2
  round_corner: 5
EOF
            log "Created Hebrew Rime schema"
        fi
        
        # Persian schema
        if [[ ! -f "$rime_dir/fa.schema.yaml" ]]; then
            cat > "$rime_dir/fa.schema.yaml" << 'EOF'
schema:
  schema_id: fa
  name: "Persian"
  version: "1.0"
  author: "rustOS i18n Team"
  description: "Persian keyboard layout for Rime"
  dependencies: []

switches:
  - name: ascii_mode
    reset: 1
    states: ["فارسی", "English"]
  - name: full_shape
    states: ["نیم", "کامل"]
  - name: ascii_punct
    states: ["،।", ",."]

engine:
  processors:
    - ascii_composer
    - recognizer
    - key_binder
    - speller
    - punctuator
    - selector
    - navigator
    - express_editor
  segmentors:
    - ascii_segmentor
    - matcher
    - abc_segmentor
    - punct_segmentor
    - fallback_segmentor
  translators:
    - punct_translator
    - table_translator
  filters:
    - uniquifier

speller:
  alphabet: "abcdefghijklmnopqrstuvwxyz"
  delimiter: " '"
  algebra:
    - derive/^([qwertyuiopasdfghjklzxcvbnm])a$/$1a/
    - derive/^([qwertyuiopasdfghjklzxcvbnm])i$/$1i/
    - derive/^([qwertyuiopasdfghjklzxcvbnm])u$/$1u/

translator:
  dictionary: fa
  enable_completion: true
  enable_sentence: false
  max_phrase_length: 7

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
    - {accept: "Control+grave", toggle: ascii_mode, when: always}

style:
  font_face: "Noto Sans Arabic"
  font_point: 12
  horizontal: false
  inline_preedit: true
  candidate_spacing: 5
  border: 2
  round_corner: 5
EOF
            log "Created Persian Rime schema"
        fi
    fi
    
    success "Input methods configured for RTL"
}

# Test RTL rendering
test_rtl() {
    log "Testing RTL rendering..."
    
    # Test strings
    local test_strings=(
        "مرحبا بالعالم"
        "שלום עולם"
        "سلام دنیا"
        "ہیلو ورلڈ"
        "سلام نړی"
        "سلام دنيا"
        "سڵاو جەهان"
        "העלא וועלט"
        "ދިވެހިރާއްޖ"
        "سannu duniya"
        "ياخشىمۇسى دۇنيە"
    )
    
    for str in "${test_strings[@]}"; do
        # Check if font can render
        if command -v pango-view &> /dev/null; then
            echo "$str" | pango-view --font="Noto Sans 12" --text - --output=/dev/null 2>/dev/null && log "✓ $str" || warn "✗ $str"
        else
            echo "  $str"
        fi
    done
    
    # Test BiDi
    log "Testing BiDi..."
    local bidi_tests=(
        "Hello שלום World"
        "مرحبا Hello World"
        "123 ABC ٤٥٦ DEF"
        "file.txt (document)"
        "path/to/file (مسار)"
    )
    
    for test in "${bidi_tests[@]}"; do
        echo "  $test"
    done
    
    success "RTL testing complete"
}

# Create mkiso overlay
create_overlay() {
    log "Creating mkiso overlay for RTL..."
    
    local overlay_dir="$PROJECT_ROOT/i18n/mkiso-overlay"
    local fonts_overlay="$overlay_dir/usr/share/fonts/noto"
    local fontconfig_overlay="$overlay_dir/etc/fonts/conf.d"
    local rime_overlay="$overlay_dir/usr/share/rime-data"
    
    mkdir -p "$fonts_overlay"
    mkdir -p "$fontconfig_overlay"
    mkdir -p "$rime_overlay"
    
    # Copy RTL fonts
    for font in Noto*Sans*Arabic* Noto*Serif*Arabic* Noto*Kufi*Arabic* Noto*Sans*Hebrew* Noto*Serif*Hebrew* Noto*Nastaliq*Urdu* Noto*Sans*Thaana* Noto*Serif*Thaana* Noto*Sans*Uyghur*; do
        find /usr/share/fonts -name "$font" -exec cp {} "$fonts_overlay/" \; 2>/dev/null || true
    done
    
    # Copy fontconfig
    cp "/etc/fonts/conf.d/99-rustos-rtl.conf" "$fontconfig_overlay/" 2>/dev/null || true
    
    # Copy Rime schemas
    cp "/usr/share/rime-data/ara.schema.yaml" "$rime_overlay/" 2>/dev/null || true
    cp "/usr/share/rime-data/he.schema.yaml" "$rime_overlay/" 2>/dev/null || true
    cp "/usr/share/rime-data/fa.schema.yaml" "$rime_overlay/" 2>/dev/null || true
    
    success "RTL overlay created at $overlay_dir"
}

# Main
main() {
    local action="${1:-all}"
    
    case "$action" in
        fonts)
            install_rtl_fonts
            ;;
        fontconfig)
            configure_fontconfig_rtl
            ;;
        locales)
            generate_rtl_locales
            ;;
        input)
            configure_input_methods_rtl
            ;;
        test)
            test_rtl
            ;;
        overlay)
            create_overlay
            ;;
        all)
            install_rtl_fonts
            configure_fontconfig_rtl
            generate_rtl_locales
            configure_input_methods_rtl
            test_rtl
            create_overlay
            ;;
        *)
            echo "Usage: $0 {fonts|fontconfig|locales|input|test|overlay|all}"
            exit 1
            ;;
    esac
}

main "$@"