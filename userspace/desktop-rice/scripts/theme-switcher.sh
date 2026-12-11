#!/bin/bash
# Theme Switcher for nulaos desktop-rice
# Supports: Catppuccin (Mocha, Latte, Frappe, Macchiato), Dracula, Nord
# Applies theme to: niri, waybar, foot, alacritty, kitty, fuzzel, wofi, rofi,
# mako, swaync, swaylock, nvim, helix, vscode, gtk, qt, cursor

set -euo pipefail

# =============================================================================
# CONFIGURATION
# =============================================================================
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}"
RICE_DIR="$CONFIG_DIR/desktop-rice"
THEMES_DIR="$RICE_DIR/themes"
CURRENT_THEME_FILE="$RICE_DIR/.current-theme"

# Available themes
THEMES=("catppuccin-mocha" "catppuccin-latte" "catppuccin-frappe" "catppuccin-macchiato" "dracula" "nord")

# =============================================================================
# COLORS FOR OUTPUT
# =============================================================================
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
MAGENTA='\033[0;35m'
CYAN='\033[0;36m'
NC='\033[0m' # No Color

# =============================================================================
# HELPER FUNCTIONS
# =============================================================================
log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[OK]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

usage() {
    cat <<EOF
Usage: $(basename "$0") [THEME] [OPTIONS]

Available themes:
  catppuccin-mocha      Catppuccin Mocha (dark, default)
  catppuccin-latte      Catppuccin Latte (light)
  catppuccin-frappe     Catppuccin Frappé (dark)
  catppuccin-macchiato  Catppuccin Macchiato (dark)
  dracula               Dracula (dark)
  nord                  Nord (dark)

Options:
  -l, --list            List available themes
  -c, --current         Show current theme
  -h, --help            Show this help
  --dry-run             Show what would be changed without applying
  --only COMPONENT      Apply only to specific component (waybar, niri, foot, etc.)

Components:
  niri, waybar, foot, alacritty, kitty, fuzzel, wofi, rofi,
  mako, swaync, swaylock, nvim, helix, vscode, gtk, qt, cursor, wallpaper

Examples:
  $(basename "$0") catppuccin-mocha
  $(basename "$0") --list
  $(basename "$0") --only waybar dracula
  $(basename "$0") --dry-run nord
EOF
}

# =============================================================================
# THEME DEFINITIONS
# =============================================================================
get_theme_colors() {
    local theme="$1"

    case "$theme" in
        catppuccin-mocha)
            cat <<'EOF'
# Catppuccin Mocha
base=#1e1e2e
mantle=#181825
crust=#11111b
surface0=#313244
surface1=#45475a
surface2=#585b70
overlay0=#6c7086
overlay1=#7f849c
overlay2=#9399b2
subtext0=#a6adc8
subtext1=#bac2de
text=#cdd6f4
rosewater=#f5e0dc
flamingo=#f2cdcd
pink=#f5c2e7
mauve=#cba6f7
red=#f38ba8
maroon=#eba0ac
peach=#fab387
yellow=#f9e2af
green=#a6e3a1
teal=#94e2d5
sky=#89dceb
sapphire=#74c7ec
blue=#89b4fa
lavender=#b4befe
EOF
            ;;
        catppuccin-latte)
            cat <<'EOF'
# Catppuccin Latte
base=#eff1f5
mantle=#e6e9ef
crust=#dce0e8
surface0=#ccd0da
surface1=#bcc0cc
surface2=#acb0be
overlay0=#9ca0b0
overlay1=#8c8fa1
overlay2=#7c7f93
subtext0=#6c6f85
subtext1=#5c5f77
text=#4c4f69
rosewater=#dc8a78
flamingo=#dd7878
pink=#ea76cb
mauve=#8839ef
red=#d20f39
maroon=#e64553
peach=#fe640b
yellow=#df8e1d
green=#40a02b
teal=#179299
sky=#04a5e5
sapphire=#209fb5
blue=#1e66f5
lavender=#7287fd
EOF
            ;;
        catppuccin-frappe)
            cat <<'EOF'
# Catppuccin Frappé
base=#303446
mantle=#292c3c
crust=#232634
surface0=#414559
surface1=#51576d
surface2=#626880
overlay0=#737994
overlay1=#838ba7
overlay2=#949cbb
subtext0=#a5adce
subtext1=#b5bfe2
text=#c6d0f5
rosewater=#f2d5cf
flamingo=#eebebe
pink=#f4b8e4
mauve=#ca9ee6
red=#e78284
maroon=#ea999c
peach=#e78284
yellow=#e5c890
green=#a6d189
teal=#81c8be
sky=#99d1db
sapphire=#85c1dc
blue=#8caaee
lavender=#babbf1
EOF
            ;;
        catppuccin-macchiato)
            cat <<'EOF'
# Catppuccin Macchiato
base=#24273a
mantle=#1e2030
crust=#181926
surface0=#363a4f
surface1=#494d64
surface2=#5b6078
overlay0=#6e738d
overlay1=#8087a2
overlay2=#939ab7
subtext0=#a5adcb
subtext1=#b8c0e0
text=#cad3f5
rosewater=#f4dbd6
flamingo=#f0c6c6
pink=#f5bde6
mauve=#c6a0f6
red=#ed8796
maroon=#ee99a0
peach=#f5a97f
yellow=#eed49f
green=#a6da95
teal=#8bd5ca
sky=#91d7e3
sapphire=#7dc4e4
blue=#8aadf4
lavender=#b7bdf8
EOF
            ;;
        dracula)
            cat <<'EOF'
# Dracula
base=#282a36
mantle=#21222c
crust=#191a21
surface0=#44475a
surface1=#4c4f69
surface2=#6272a4
overlay0=#6272a4
overlay1=#6272a4
overlay2=#6272a4
subtext0=#f8f8f2
subtext1=#f8f8f2
text=#f8f8f2
rosewater=#f8f8f2
flamingo=#f8f8f2
pink=#ff79c6
mauve=#bd93f9
red=#ff5555
maroon=#ff5555
peach=#ffb86c
yellow=#f1fa8c
green=#50fa7b
teal=#8be9fd
sky=#8be9fd
sapphire=#8be9fd
blue=#bd93f9
lavender=#bd93f9
EOF
            ;;
        nord)
            cat <<'EOF'
# Nord
base=#2e3440
mantle=#2e3440
crust=#242933
surface0=#3b4252
surface1=#434c5e
surface2=#4c566a
overlay0=#4c566a
overlay1=#5e81ac
overlay2=#81a1c1
subtext0=#d8dee9
subtext1=#e5e9f0
text=#d8dee9
rosewater=#d8dee9
flamingo=#d8dee9
pink=#b48ead
mauve=#b48ead
red=#bf616a
maroon=#bf616a
peach=#d08770
yellow=#ebcb8b
green=#a3be8c
teal=#88c0d0
sky=#88c0d0
sapphire=#81a1c1
blue=#81a1c1
lavender=#b48ead
EOF
            ;;
        *)
            log_error "Unknown theme: $theme"
            return 1
            ;;
    esac
}

# =============================================================================
# APPLY FUNCTIONS
# =============================================================================
apply_niri() {
    local colors="$1"
    local config="$CONFIG_DIR/niri/config.kdl"

    if [[ ! -f "$config" ]]; then
        log_warn "niri config not found: $config"
        return
    fi

    eval "$colors"

    # Create backup
    cp "$config" "$config.bak"

    # Update colors in niri config
    sed -i "s/color \"#[0-9a-fA-F]\{6\}\"/color \"$base\"/g" "$config"
    sed -i "s/active-border-color \"#[0-9a-fA-F]\{6\}\"/active-border-color \"$mauve\"/g" "$config"
    sed -i "s/inactive-border-color \"#[0-9a-fA-F]\{6\}\"/inactive-border-color \"$surface0\"/g" "$config"
    sed -i "s/urgent-border-color \"#[0-9a-fA-F]\{6\}\"/urgent-border-color \"$red\"/g" "$config"
    sed -i "s/active-background \"#[0-9a-fA-F]\{6\}\"/active-background \"$base\"/g" "$config"
    sed -i "s/active-foreground \"#[0-9a-fA-F]\{6\}\"/active-foreground \"$text\"/g" "$config"
    sed -i "s/inactive-background \"#[0-9a-fA-F]\{6\}\"/inactive-background \"$mantle\"/g" "$config"
    sed -i "s/inactive-foreground \"#[0-9a-fA-F]\{6\}\"/inactive-foreground \"$overlay0\"/g" "$config"

    log_success "Applied theme to niri"
}

apply_waybar() {
    local colors="$1"
    local config="$CONFIG_DIR/waybar/style.css"

    if [[ ! -f "$config" ]]; then
        log_warn "waybar config not found: $config"
        return
    fi

    eval "$colors"

    cp "$config" "$config.bak"

    # Replace CSS variables
    sed -i "s/--rosewater: #[0-9a-fA-F]\{6\};/--rosewater: $rosewater;/g" "$config"
    sed -i "s/--flamingo: #[0-9a-fA-F]\{6\};/--flamingo: $flamingo;/g" "$config"
    sed -i "s/--pink: #[0-9a-fA-F]\{6\};/--pink: $pink;/g" "$config"
    sed -i "s/--mauve: #[0-9a-fA-F]\{6\};/--mauve: $mauve;/g" "$config"
    sed -i "s/--red: #[0-9a-fA-F]\{6\};/--red: $red;/g" "$config"
    sed -i "s/--maroon: #[0-9a-fA-F]\{6\};/--maroon: $maroon;/g" "$config"
    sed -i "s/--peach: #[0-9a-fA-F]\{6\};/--peach: $peach;/g" "$config"
    sed -i "s/--yellow: #[0-9a-fA-F]\{6\};/--yellow: $yellow;/g" "$config"
    sed -i "s/--green: #[0-9a-fA-F]\{6\};/--green: $green;/g" "$config"
    sed -i "s/--teal: #[0-9a-fA-F]\{6\};/--teal: $teal;/g" "$config"
    sed -i "s/--sky: #[0-9a-fA-F]\{6\};/--sky: $sky;/g" "$config"
    sed -i "s/--sapphire: #[0-9a-fA-F]\{6\};/--sapphire: $sapphire;/g" "$config"
    sed -i "s/--blue: #[0-9a-fA-F]\{6\};/--blue: $blue;/g" "$config"
    sed -i "s/--lavender: #[0-9a-fA-F]\{6\};/--lavender: $lavender;/g" "$config"
    sed -i "s/--text: #[0-9a-fA-F]\{6\};/--text: $text;/g" "$config"
    sed -i "s/--subtext1: #[0-9a-fA-F]\{6\};/--subtext1: $subtext1;/g" "$config"
    sed -i "s/--subtext0: #[0-9a-fA-F]\{6\};/--subtext0: $subtext0;/g" "$config"
    sed -i "s/--overlay2: #[0-9a-fA-F]\{6\};/--overlay2: $overlay2;/g" "$config"
    sed -i "s/--overlay1: #[0-9a-fA-F]\{6\};/--overlay1: $overlay1;/g" "$config"
    sed -i "s/--overlay0: #[0-9a-fA-F]\{6\};/--overlay0: $overlay0;/g" "$config"
    sed -i "s/--surface2: #[0-9a-fA-F]\{6\};/--surface2: $surface2;/g" "$config"
    sed -i "s/--surface1: #[0-9a-fA-F]\{6\};/--surface1: $surface1;/g" "$config"
    sed -i "s/--surface0: #[0-9a-fA-F]\{6\};/--surface0: $surface0;/g" "$config"
    sed -i "s/--base: #[0-9a-fA-F]\{6\};/--base: $base;/g" "$config"
    sed -i "s/--mantle: #[0-9a-fA-F]\{6\};/--mantle: $mantle;/g" "$config"
    sed -i "s/--crust: #[0-9a-fA-F]\{6\};/--crust: $crust;/g" "$config"
    sed -i "s/--glass-bg: rgba([0-9, ]*);/--glass-bg: ${base}e6;/g" "$config"
    sed -i "s/--glass-border: rgba([0-9, ]*);/--glass-border: ${mauve}4d;/g" "$config"

    log_success "Applied theme to waybar"
}

apply_foot() {
    local colors="$1"
    local config="$CONFIG_DIR/foot/foot.ini"

    if [[ ! -f "$config" ]]; then
        log_warn "foot config not found: $config"
        return
    fi

    eval "$colors"

    cp "$config" "$config.bak"

    # Update foot colors section
    sed -i "/^\[colors\]/,/^\[/ { /^[^#]/ s/=#[0-9a-fA-F]\{6\}/=$text/ }" "$config"
    sed -i "s/foreground=#[0-9a-fA-F]\{6\}/foreground=$text/" "$config"
    sed -i "s/background=#[0-9a-fA-F]\{6\}/background=$base/" "$config"
    sed -i "s/cursor=#[0-9a-fA-F]\{6\}/cursor=$rosewater/" "$config"
    sed -i "s/regular0=#[0-9a-fA-F]\{6\}/regular0=$base/" "$config"
    sed -i "s/bright0=#[0-9a-fA-F]\{6\}/bright0=$surface2/" "$config"
    sed -i "s/regular1=#[0-9a-fA-F]\{6\}/regular1=$red/" "$config"
    sed -i "s/bright1=#[0-9a-fA-F]\{6\}/bright1=$red/" "$config"
    sed -i "s/regular2=#[0-9a-fA-F]\{6\}/regular2=$green/" "$config"
    sed -i "s/bright2=#[0-9a-fA-F]\{6\}/bright2=$green/" "$config"
    sed -i "s/regular3=#[0-9a-fA-F]\{6\}/regular3=$yellow/" "$config"
    sed -i "s/bright3=#[0-9a-fA-F]\{6\}/bright3=$yellow/" "$config"
    sed -i "s/regular4=#[0-9a-fA-F]\{6\}/regular4=$blue/" "$config"
    sed -i "s/bright4=#[0-9a-fA-F]\{6\}/bright4=$blue/" "$config"
    sed -i "s/regular5=#[0-9a-fA-F]\{6\}/regular5=$mauve/" "$config"
    sed -i "s/bright5=#[0-9a-fA-F]\{6\}/bright5=$mauve/" "$config"
    sed -i "s/regular6=#[0-9a-fA-F]\{6\}/regular6=$teal/" "$config"
    sed -i "s/bright6=#[0-9a-fA-F]\{6\}/bright6=$teal/" "$config"
    sed -i "s/regular7=#[0-9a-fA-F]\{6\}/regular7=$subtext1/" "$config"
    sed -i "s/bright7=#[0-9a-fA-F]\{6\}/bright7=$text/" "$config"
    sed -i "s/dim0=#[0-9a-fA-F]\{6\}/dim0=$mantle/" "$config"
    sed -i "s/dim1=#[0-9a-fA-F]\{6\}/dim1=$red/" "$config"
    sed -i "s/dim2=#[0-9a-fA-F]\{6\}/dim2=$green/" "$config"
    sed -i "s/dim3=#[0-9a-fA-F]\{6\}/dim3=$yellow/" "$config"
    sed -i "s/dim4=#[0-9a-fA-F]\{6\}/dim4=$blue/" "$config"
    sed -i "s/dim5=#[0-9a-fA-F]\{6\}/dim5=$mauve/" "$config"
    sed -i "s/dim6=#[0-9a-fA-F]\{6\}/dim6=$teal/" "$config"
    sed -i "s/dim7=#[0-9a-fA-F]\{6\}/dim7=$subtext0/" "$config"
    sed -i "s/cursor-text=#[0-9a-fA-F]\{6\}/cursor-text=$base/" "$config"
    sed -i "s/cursor-outline=#[0-9a-fA-F]\{6\}/cursor-outline=$rosewater/" "$config"
    sed -i "s/selection-foreground=#[0-9a-fA-F]\{6\}/selection-foreground=$base/" "$config"
    sed -i "s/selection-background=#[0-9a-fA-F]\{6\}/selection-background=$rosewater/" "$config"
    sed -i "s/url=#[0-9a-fA-F]\{6\}/url=$sky/" "$config"
    sed -i "s/border-color=#[0-9a-fA-F]\{6\}/border-color=$surface0/" "$config"

    log_success "Applied theme to foot"
}

apply_alacritty() {
    local colors="$1"
    local config="$CONFIG_DIR/alacritty/alacritty.toml"

    if [[ ! -f "$config" ]]; then
        log_warn "alacritty config not found: $config"
        return
    fi

    eval "$colors"

    cp "$config" "$config.bak"

    # Replace primary colors
    sed -i "s/primary\.background = \"#[0-9a-fA-F]\{6\}\"/primary.background = \"$base\"/" "$config"
    sed -i "s/primary\.foreground = \"#[0-9a-fA-F]\{6\}\"/primary.foreground = \"$text\"/" "$config"
    sed -i "s/primary\.dim_background = \"#[0-9a-fA-F]\{6\}\"/primary.dim_background = \"$mantle\"/" "$config"
    sed -i "s/primary\.dim_foreground = \"#[0-9a-fA-F]\{6\}\"/primary.dim_foreground = \"$subtext1\"/" "$config"
    sed -i "s/primary\.bright_background = \"#[0-9a-fA-F]\{6\}\"/primary.bright_background = \"$surface0\"/" "$config"
    sed -i "s/primary\.bright_foreground = \"#[0-9a-fA-F]\{6\}\"/primary.bright_foreground = \"$text\"/" "$config"

    # Cursor
    sed -i "s/cursor\.text = \"#[0-9a-fA-F]\{6\}\"/cursor.text = \"$base\"/" "$config"
    sed -i "s/cursor\.cursor = \"#[0-9a-fA-F]\{6\}\"/cursor.cursor = \"$rosewater\"/" "$config"

    # Vi mode cursor
    sed -i "s/vi_mode_cursor\.text = \"#[0-9a-fA-F]\{6\}\"/vi_mode_cursor.text = \"$base\"/" "$config"
    sed -i "s/vi_mode_cursor\.cursor = \"#[0-9a-fA-F]\{6\}\"/vi_mode_cursor.cursor = \"$pink\"/" "$config"

    # Search
    sed -i "s/search\.matches\.foreground = \"#[0-9a-fA-F]\{6\}\"/search.matches.foreground = \"$base\"/" "$config"
    sed -i "s/search\.matches\.background = \"#[0-9a-fA-F]\{6\}\"/search.matches.background = \"$yellow\"/" "$config"
    sed -i "s/search\.focused_match\.foreground = \"#[0-9a-fA-F]\{6\}\"/search.focused_match.foreground = \"$base\"/" "$config"
    sed -i "s/search\.focused_match\.background = \"#[0-9a-fA-F]\{6\}\"/search.focused_match.background = \"$peach\"/" "$config"

    # Footer bar
    sed -i "s/footer_bar\.background = \"#[0-9a-fA-F]\{6\}\"/footer_bar.background = \"$base\"/" "$config"
    sed -i "s/footer_bar\.foreground = \"#[0-9a-fA-F]\{6\}\"/footer_bar.foreground = \"$text\"/" "$config"

    # Keyboard regex hints
    sed -i "s/keyboard_regex_hints\.foreground = \"#[0-9a-fA-F]\{6\}\"/keyboard_regex_hints.foreground = \"$base\"/" "$config"
    sed -i "s/keyboard_regex_hints\.background = \"#[0-9a-fA-F]\{6\}\"/keyboard_regex_hints.background = \"$pink\"/" "$config"

    # Selection
    sed -i "s/selection\.text = \"#[0-9a-fA-F]\{6\}\"/selection.text = \"$base\"/" "$config"
    sed -i "s/selection\.background = \"#[0-9a-fA-F]\{6\}\"/selection.background = \"$rosewater\"/" "$config"

    # Normal colors
    sed -i "s/normal\.black = \"#[0-9a-fA-F]\{6\}\"/normal.black = \"$base\"/" "$config"
    sed -i "s/normal\.red = \"#[0-9a-fA-F]\{6\}\"/normal.red = \"$red\"/" "$config"
    sed -i "s/normal\.green = \"#[0-9a-fA-F]\{6\}\"/normal.green = \"$green\"/" "$config"
    sed -i "s/normal\.yellow = \"#[0-9a-fA-F]\{6\}\"/normal.yellow = \"$yellow\"/" "$config"
    sed -i "s/normal\.blue = \"#[0-9a-fA-F]\{6\}\"/normal.blue = \"$blue\"/" "$config"
    sed -i "s/normal\.magenta = \"#[0-9a-fA-F]\{6\}\"/normal.magenta = \"$mauve\"/" "$config"
    sed -i "s/normal\.cyan = \"#[0-9a-fA-F]\{6\}\"/normal.cyan = \"$teal\"/" "$config"
    sed -i "s/normal\.white = \"#[0-9a-fA-F]\{6\}\"/normal.white = \"$subtext1\"/" "$config"

    # Bright colors
    sed -i "s/bright\.black = \"#[0-9a-fA-F]\{6\}\"/bright.black = \"$surface2\"/" "$config"
    sed -i "s/bright\.red = \"#[0-9a-fA-F]\{6\}\"/bright.red = \"$red\"/" "$config"
    sed -i "s/bright\.green = \"#[0-9a-fA-F]\{6\}\"/bright.green = \"$green\"/" "$config"
    sed -i "s/bright\.yellow = \"#[0-9a-fA-F]\{6\}\"/bright.yellow = \"$yellow\"/" "$config"
    sed -i "s/bright\.blue = \"#[0-9a-fA-F]\{6\}\"/bright.blue = \"$blue\"/" "$config"
    sed -i "s/bright\.magenta = \"#[0-9a-fA-F]\{6\}\"/bright.magenta = \"$mauve\"/" "$config"
    sed -i "s/bright\.cyan = \"#[0-9a-fA-F]\{6\}\"/bright.cyan = \"$teal\"/" "$config"
    sed -i "s/bright\.white = \"#[0-9a-fA-F]\{6\}\"/bright.white = \"$text\"/" "$config"

    # Dim colors
    sed -i "s/dim\.black = \"#[0-9a-fA-F]\{6\}\"/dim.black = \"$base\"/" "$config"
    sed -i "s/dim\.red = \"#[0-9a-fA-F]\{6\}\"/dim.red = \"$red\"/" "$config"
    sed -i "s/dim\.green = \"#[0-9a-fA-F]\{6\}\"/dim.green = \"$green\"/" "$config"
    sed -i "s/dim\.yellow = \"#[0-9a-fA-F]\{6\}\"/dim.yellow = \"$yellow\"/" "$config"
    sed -i "s/dim\.blue = \"#[0-9a-fA-F]\{6\}\"/dim.blue = \"$blue\"/" "$config"
    sed -i "s/dim\.magenta = \"#[0-9a-fA-F]\{6\}\"/dim.magenta = \"$mauve\"/" "$config"
    sed -i "s/dim\.cyan = \"#[0-9a-fA-F]\{6\}\"/dim.cyan = \"$teal\"/" "$config"
    sed -i "s/dim\.white = \"#[0-9a-fA-F]\{6\}\"/dim.white = \"$subtext0\"/" "$config"

    log_success "Applied theme to alacritty"
}

apply_kitty() {
    local colors="$1"
    local config="$CONFIG_DIR/kitty/kitty.conf"

    if [[ ! -f "$config" ]]; then
        log_warn "kitty config not found: $config"
        return
    fi

    eval "$colors"

    cp "$config" "$config.bak"

    sed -i "s/foreground\s\+#[0-9a-fA-F]\{6\}/foreground $text/" "$config"
    sed -i "s/background\s\+#[0-9a-fA-F]\{6\}/background $base/" "$config"
    sed -i "s/selection_foreground\s\+#[0-9a-fA-F]\{6\}/selection_foreground $base/" "$config"
    sed -i "s/selection_background\s\+#[0-9a-fA-F]\{6\}/selection_background $rosewater/" "$config"
    sed -i "s/cursor\s\+#[0-9a-fA-F]\{6\}/cursor $rosewater/" "$config"
    sed -i "s/cursor_text_color\s\+#[0-9a-fA-F]\{6\}/cursor_text_color $base/" "$config"
    sed -i "s/url_color\s\+#[0-9a-fA-F]\{6\}/url_color $sky/" "$config"
    sed -i "s/active_border_color\s\+#[0-9a-fA-F]\{6\}/active_border_color $mauve/" "$config"
    sed -i "s/inactive_border_color\s\+#[0-9a-fA-F]\{6\}/inactive_border_color $surface0/" "$config"
    sed -i "s/bell_border_color\s\+#[0-9a-fA-F]\{6\}/bell_border_color $yellow/" "$config"
    sed -i "s/active_tab_foreground\s\+#[0-9a-fA-F]\{6\}/active_tab_foreground $base/" "$config"
    sed -i "s/active_tab_background\s\+#[0-9a-fA-F]\{6\}/active_tab_background $mauve/" "$config"
    sed -i "s/inactive_tab_foreground\s\+#[0-9a-fA-F]\{6\}/inactive_tab_foreground $text/" "$config"
    sed -i "s/inactive_tab_background\s\+#[0-9a-fA-F]\{6\}/inactive_tab_background $surface0/" "$config"
    sed -i "s/tab_bar_background\s\+#[0-9a-fA-F]\{6\}/tab_bar_background $mantle/" "$config"

    # ANSI colors
    sed -i "s/color0\s\+#[0-9a-fA-F]\{6\}/color0 $base/" "$config"
    sed -i "s/color8\s\+#[0-9a-fA-F]\{6\}/color8 $surface2/" "$config"
    sed -i "s/color1\s\+#[0-9a-fA-F]\{6\}/color1 $red/" "$config"
    sed -i "s/color9\s\+#[0-9a-fA-F]\{6\}/color9 $red/" "$config"
    sed -i "s/color2\s\+#[0-9a-fA-F]\{6\}/color2 $green/" "$config"
    sed -i "s/color10\s\+#[0-9a-fA-F]\{6\}/color10 $green/" "$config"
    sed -i "s/color3\s\+#[0-9a-fA-F]\{6\}/color3 $yellow/" "$config"
    sed -i "s/color11\s\+#[0-9a-fA-F]\{6\}/color11 $yellow/" "$config"
    sed -i "s/color4\s\+#[0-9a-fA-F]\{6\}/color4 $blue/" "$config"
    sed -i "s/color12\s\+#[0-9a-fA-F]\{6\}/color12 $blue/" "$config"
    sed -i "s/color5\s\+#[0-9a-fA-F]\{6\}/color5 $mauve/" "$config"
    sed -i "s/color13\s\+#[0-9a-fA-F]\{6\}/color13 $mauve/" "$config"
    sed -i "s/color6\s\+#[0-9a-fA-F]\{6\}/color6 $teal/" "$config"
    sed -i "s/color14\s\+#[0-9a-fA-F]\{6\}/color14 $teal/" "$config"
    sed -i "s/color7\s\+#[0-9a-fA-F]\{6\}/color7 $subtext1/" "$config"
    sed -i "s/color15\s\+#[0-9a-fA-F]\{6\}/color15 $text/" "$config"

    log_success "Applied theme to kitty"
}

apply_fuzzel() {
    local colors="$1"
    local config="$CONFIG_DIR/fuzzel/fuzzel.ini"

    if [[ ! -f "$config" ]]; then
        log_warn "fuzzel config not found: $config"
        return
    fi

    eval "$colors"

    cp "$config" "$config.bak"

    sed -i "s/background=[0-9a-fA-F]\{8\}/background=${base}e6/" "$config"
    sed -i "s/text=[0-9a-fA-F]\{6\}/text=$text/" "$config"
    sed -i "s/match=[0-9a-fA-F]\{6\}/match=$pink/" "$config"
    sed -i "s/selection_background=[0-9a-fA-F]\{6\}/selection_background=$mauve/" "$config"
    sed -i "s/selection_text=[0-9a-fA-F]\{6\}/selection_text=$base/" "$config"
    sed -i "s/input_text=[0-9a-fA-F]\{6\}/input_text=$text/" "$config"
    sed -i "s/prompt_text=[0-9a-fA-F]\{6\}/prompt_text=$pink/" "$config"
    sed -i "s/border=[0-9a-fA-F]\{6\}/border=$mauve/" "$config"
    sed -i "s/scroll_indicator=[0-9a-fA-F]\{6\}/scroll_indicator=$mauve/" "$config"

    log_success "Applied theme to fuzzel"
}

apply_wofi() {
    local colors="$1"
    local config="$CONFIG_DIR/wofi/config"
    local style="$CONFIG_DIR/wofi/style.css"

    if [[ ! -f "$config" ]]; then
        log_warn "wofi config not found: $config"
        return
    fi

    eval "$colors"

    cp "$config" "$config.bak"

    sed -i "s/background_color=#[0-9a-fA-F]\{8\}/background_color=${base}e6/" "$config"
    sed -i "s/text_color=#[0-9a-fA-F]\{6\}/text_color=$text/" "$config"
    sed -i "s/selection_color=#[0-9a-fA-F]\{6\}/selection_color=$mauve/" "$config"
    sed -i "s/selection_text_color=#[0-9a-fA-F]\{6\}/selection_text_color=$base/" "$config"
    sed -i "s/input_color=#[0-9a-fA-F]\{8\}/input_color=${base}e6/" "$config"
    sed -i "s/input_text_color=#[0-9a-fA-F]\{6\}/input_text_color=$text/" "$config"
    sed -i "s/prompt_color=#[0-9a-fA-F]\{6\}/prompt_color=$pink/" "$config"
    sed -i "s/border_color=#[0-9a-fA-F]\{6\}/border_color=$mauve/" "$config"
    sed -i "s/scrollbar_color=#[0-9a-fA-F]\{6\}/scrollbar_color=$mauve/" "$config"

    # Also update style.css if it exists
    if [[ -f "$style" ]]; then
        cp "$style" "$style.bak"
        sed -i "s/--bg: #[0-9a-fA-F]\{8\};/--bg: ${base}e6;/g" "$style"
        sed -i "s/--fg: #[0-9a-fA-F]\{6\};/--fg: $text;/g" "$style"
        sed -i "s/--selection-bg: #[0-9a-fA-F]\{6\};/--selection-bg: $mauve;/g" "$style"
        sed -i "s/--selection-fg: #[0-9a-fA-F]\{6\};/--selection-fg: $base;/g" "$style"
        sed -i "s/--prompt-fg: #[0-9a-fA-F]\{6\};/--prompt-fg: $pink;/g" "$style"
        sed -i "s/--border: #[0-9a-fA-F]\{6\};/--border: $mauve;/g" "$style"
        sed -i "s/--scrollbar: #[0-9a-fA-F]\{6\};/--scrollbar: $mauve;/g" "$style"
        sed -i "s/--match-fg: #[0-9a-fA-F]\{6\};/--match-fg: $pink;/g" "$style"
        sed -i "s/--description-fg: #[0-9a-fA-F]\{6\};/--description-fg: $subtext0;/g" "$style"
        sed -i "s/--action-fg: #[0-9a-fA-F]\{6\};/--action-fg: $sky;/g" "$style"
        sed -i "s/--glass-border: rgba([0-9, ]*);/--glass-border: ${mauve}4d;/g" "$style"
    fi

    log_success "Applied theme to wofi"
}

apply_rofi() {
    local colors="$1"
    local config="$CONFIG_DIR/rofi/config.rasi"

    if [[ ! -f "$config" ]]; then
        log_warn "rofi config not found: $config"
        return
    fi

    eval "$colors"

    cp "$config" "$config.bak"

    sed -i "s/bg: #[0-9a-fA-F]\{8\};/bg: ${base}e6;/" "$config"
    sed -i "s/bg-alt: #[0-9a-fA-F]\{8\};/bg-alt: ${mantle}ee;/" "$config"
    sed -i "s/fg: #[0-9a-fA-F]\{6\};/fg: $text;/" "$config"
    sed -i "s/fg-alt: #[0-9a-fA-F]\{6\};/fg-alt: $subtext1;/" "$config"
    sed -i "s/selection-bg: #[0-9a-fA-F]\{6\};/selection-bg: $mauve;/" "$config"
    sed -i "s/selection-fg: #[0-9a-fA-F]\{6\};/selection-fg: $base;/" "$config"
    sed -i "s/selection-bg-alt: #[0-9a-fA-F]\{6\};/selection-bg-alt: $pink;/" "$config"
    sed -i "s/selection-fg-alt: #[0-9a-fA-F]\{6\};/selection-fg-alt: $base;/" "$config"
    sed -i "s/border: #[0-9a-fA-F]\{6\};/border: $mauve;/" "$config"
    sed -i "s/border-alt: #[0-9a-fA-F]\{6\};/border-alt: $surface0;/" "$config"
    sed -i "s/prompt: #[0-9a-fA-F]\{6\};/prompt: $pink;/" "$config"
    sed -i "s/input: #[0-9a-fA-F]\{6\};/input: $text;/" "$config"
    sed -i "s/match: #[0-9a-fA-F]\{6\};/match: $pink;/" "$config"
    sed -i "s/description: #[0-9a-fA-F]\{6\};/description: $subtext0;/" "$config"
    sed -i "s/urgent: #[0-9a-fA-F]\{6\};/urgent: $red;/" "$config"
    sed -i "s/active: #[0-9a-fA-F]\{6\};/active: $green;/" "$config"
    sed -i "s/inactive: #[0-9a-fA-F]\{6\};/inactive: $surface2;/" "$config"
    sed -i "s/glass-bg: #[0-9a-fA-F]\{8\};/glass-bg: ${base}e6;/" "$config"
    sed -i "s/glass-border: #[0-9a-fA-F]\{8\};/glass-border: ${mauve}4d;/" "$config"

    log_success "Applied theme to rofi"
}

apply_mako() {
    local colors="$1"
    local config="$CONFIG_DIR/mako/config"

    if [[ ! -f "$config" ]]; then
        log_warn "mako config not found: $config"
        return
    fi

    eval "$colors"

    cp "$config" "$config.bak"

    sed -i "s/background-color=#[0-9a-fA-F]\{8\}/background-color=${base}e6/" "$config"
    sed -i "s/text-color=#[0-9a-fA-F]\{6\}/text-color=$text/" "$config"
    sed -i "s/border-color=#[0-9a-fA-F]\{6\}/border-color=$mauve/" "$config"
    sed -i "s/progress-color=#[0-9a-fA-F]\{6\}/progress-color=$mauve/" "$config"
    sed -i "s/progress-color-over=#[0-9a-fA-F]\{6\}/progress-color-over=$pink/" "$config"

    # Urgency colors
    sed -i "/^\[urgency=low\]/,/^\[/ s/background-color=#[0-9a-fA-F]\{8\}/background-color=${base}e6/" "$config"
    sed -i "/^\[urgency=low\]/,/^\[/ s/text-color=#[0-9a-fA-F]\{6\}/text-color=$subtext0/" "$config"
    sed -i "/^\[urgency=low\]/,/^\[/ s/border-color=#[0-9a-fA-F]\{6\}/border-color=$surface2/" "$config"

    sed -i "/^\[urgency=normal\]/,/^\[/ s/background-color=#[0-9a-fA-F]\{8\}/background-color=${base}e6/" "$config"
    sed -i "/^\[urgency=normal\]/,/^\[/ s/text-color=#[0-9a-fA-F]\{6\}/text-color=$text/" "$config"
    sed -i "/^\[urgency=normal\]/,/^\[/ s/border-color=#[0-9a-fA-F]\{6\}/border-color=$mauve/" "$config"

    sed -i "/^\[urgency=critical\]/,/^\[/ s/background-color=#[0-9a-fA-F]\{8\}/background-color=${base}e6/" "$config"
    sed -i "/^\[urgency=critical\]/,/^\[/ s/text-color=#[0-9a-fA-F]\{6\}/text-color=$red/" "$config"
    sed -i "/^\[urgency=critical\]/,/^\[/ s/border-color=#[0-9a-fA-F]\{6\}/border-color=$red/" "$config"

    log_success "Applied theme to mako"
}

apply_swaync() {
    local colors="$1"
    local config="$CONFIG_DIR/swaync/config.json"

    if [[ ! -f "$config" ]]; then
        log_warn "swaync config not found: $config"
        return
    fi

    eval "$colors"

    cp "$config" "$config.bak"

    # Use jq to update the CSS in the JSON
    local new_css="$(cat <<EOF | sed 's/"/\\"/g' | sed ':a;N;$!ba;s/\n/\\n/g'
* {
    --rosewater: $rosewater;
    --flamingo: $flamingo;
    --pink: $pink;
    --mauve: $mauve;
    --red: $red;
    --maroon: $maroon;
    --peach: $peach;
    --yellow: $yellow;
    --green: $green;
    --teal: $teal;
    --sky: $sky;
    --sapphire: $sapphire;
    --blue: $blue;
    --lavender: $lavender;
    --text: $text;
    --subtext1: $subtext1;
    --subtext0: $subtext0;
    --overlay2: $overlay2;
    --overlay1: $overlay1;
    --overlay0: $overlay0;
    --surface2: $surface2;
    --surface1: $surface1;
    --surface0: $surface0;
    --base: $base;
    --mantle: $mantle;
    --crust: $crust;
    --glass-bg: ${base}e6;
    --glass-border: ${mauve}4d;
    --glass-highlight: #ffffff0d;
    --glass-shadow: #00000066;
    --blur-radius: 20px;
    --corner-radius: 16px;
    --inner-radius: 12px;
    font-family: "JetBrains Mono Nerd Font", "FiraCode Nerd Font", monospace;
    font-size: 13px;
}
EOF
)"

    jq --arg css "$new_css" '.css = $css' "$config" > "$config.tmp" && mv "$config.tmp" "$config"

    log_success "Applied theme to swaync"
}

apply_swaylock() {
    local colors="$1"
    local config="$CONFIG_DIR/swaylock/config"

    if [[ ! -f "$config" ]]; then
        log_warn "swaylock config not found: $config"
        return
    fi

    eval "$colors"

    cp "$config" "$config.bak"

    sed -i "s/color=#[0-9a-fA-F]\{6\}/color=$base/" "$config"
    sed -i "s/clock-color=#[0-9a-fA-F]\{8\}/clock-color=${text}ff/" "$config"
    sed -i "s/date-color=#[0-9a-fA-F]\{8\}/date-color=${subtext1}ff/" "$config"
    sed -i "s/indicator-idle-color=#[0-9a-fA-F]\{8\}/indicator-idle-color=${surface0}ff/" "$config"
    sed -i "s/indicator-input-color=#[0-9a-fA-F]\{8\}/indicator-input-color=${mauve}ff/" "$config"
    sed -i "s/indicator-success-color=#[0-9a-fA-F]\{8\}/indicator-success-color=${green}ff/" "$config"
    sed -i "s/indicator-error-color=#[0-9a-fA-F]\{8\}/indicator-error-color=${red}ff/" "$config"
    sed -i "s/indicator-caps-lock-color=#[0-9a-fA-F]\{8\}/indicator-caps-lock-color=${yellow}ff/" "$config"
    sed -i "s/indicator-text-color=#[0-9a-fA-F]\{8\}/indicator-text-color=${text}ff/" "$config"
    sed -i "s/keyboard-layout-color=#[0-9a-fA-F]\{8\}/keyboard-layout-color=${subtext0}ff/" "$config"
    sed -i "s/failed-attempts-color=#[0-9a-fA-F]\{8\}/failed-attempts-color=${red}ff/" "$config"

    # Ring colors
    sed -i "s/ring-ver-color=#[0-9a-fA-F]\{8\}/ring-ver-color=${mauve}ff/" "$config"
    sed -i "s/ring-wrong-color=#[0-9a-fA-F]\{8\}/ring-wrong-color=${red}ff/" "$config"
    sed -i "s/ring-clear-color=#[0-9a-fA-F]\{8\}/ring-clear-color=${surface0}ff/" "$config"
    sed -i "s/ring-caps-lock-color=#[0-9a-fA-F]\{8\}/ring-caps-lock-color=${yellow}ff/" "$config"

    # Text colors
    sed -i "s/text-color=#[0-9a-fA-F]\{8\}/text-color=${text}ff/" "$config"
    sed -i "s/text-ver-color=#[0-9a-fA-F]\{8\}/text-ver-color=${text}ff/" "$config"
    sed -i "s/text-wrong-color=#[0-9a-fA-F]\{8\}/text-wrong-color=${red}ff/" "$config"
    sed -i "s/text-clear-color=#[0-9a-fA-F]\{8\}/text-clear-color=${text}ff/" "$config"
    sed -i "s/text-caps-lock-color=#[0-9a-fA-F]\{8\}/text-caps-lock-color=${yellow}ff/" "$config"

    # Inside colors
    sed -i "s/inside-ver-color=#[0-9a-fA-F]\{8\}/inside-ver-color=${base}ff/" "$config"
    sed -i "s/inside-wrong-color=#[0-9a-fA-F]\{8\}/inside-wrong-color=${base}ff/" "$config"
    sed -i "s/inside-clear-color=#[0-9a-fA-F]\{8\}/inside-clear-color=${base}ff/" "$config"
    sed -i "s/inside-caps-lock-color=#[0-9a-fA-F]\{8\}/inside-caps-lock-color=${base}ff/" "$config"

    log_success "Applied theme to swaylock"
}

apply_nvim() {
    local colors="$1"
    local config="$CONFIG_DIR/nvim/lua/config/theme.lua"

    if [[ ! -f "$config" ]]; then
        log_warn "nvim theme config not found: $config"
        return
    fi

    eval "$colors"

    cp "$config" "$config.bak"

    # Update the theme file with new colors
    cat > "$config" <<EOF
-- Auto-generated by theme-switcher.sh
-- Theme: $theme
local M = {}

M.colors = {
    base = "$base",
    mantle = "$mantle",
    crust = "$crust",
    surface0 = "$surface0",
    surface1 = "$surface1",
    surface2 = "$surface2",
    overlay0 = "$overlay0",
    overlay1 = "$overlay1",
    overlay2 = "$overlay2",
    subtext0 = "$subtext0",
    subtext1 = "$subtext1",
    text = "$text",
    rosewater = "$rosewater",
    flamingo = "$flamingo",
    pink = "$pink",
    mauve = "$mauve",
    red = "$red",
    maroon = "$maroon",
    peach = "$peach",
    yellow = "$yellow",
    green = "$green",
    teal = "$teal",
    sky = "$sky",
    sapphire = "$sapphire",
    blue = "$blue",
    lavender = "$lavender",
}

return M
EOF

    log_success "Applied theme to nvim"
}

apply_helix() {
    local colors="$1"
    local config="$CONFIG_DIR/helix/config.toml"

    if [[ ! -f "$config" ]]; then
        log_warn "helix config not found: $config"
        return
    fi

    eval "$colors"

    cp "$config" "$config.bak"

    # Update theme section in helix config
    sed -i "/^theme = /c\theme = \"$theme\"" "$config"

    log_success "Applied theme to helix"
}

apply_vscode() {
    local colors="$1"
    local settings="$CONFIG_DIR/Code/User/settings.json"

    if [[ ! -f "$settings" ]]; then
        log_warn "vscode settings not found: $settings"
        return
    fi

    eval "$colors"

    cp "$settings" "$settings.bak"

    # Update workbench.colorCustomizations
    local customizations="{
        \"editor.background\": \"$base\",
        \"editor.foreground\": \"$text\",
        \"editor.lineHighlightBackground\": \"$surface0\",
        \"editor.selectionBackground\": \"$surface2\",
        \"editorCursor.foreground\": \"$rosewater\",
        \"terminal.foreground\": \"$text\",
        \"terminal.background\": \"$base\",
        \"terminal.ansiBlack\": \"$base\",
        \"terminal.ansiRed\": \"$red\",
        \"terminal.ansiGreen\": \"$green\",
        \"terminal.ansiYellow\": \"$yellow\",
        \"terminal.ansiBlue\": \"$blue\",
        \"terminal.ansiMagenta\": \"$mauve\",
        \"terminal.ansiCyan\": \"$teal\",
        \"terminal.ansiWhite\": \"$subtext1\",
        \"terminal.ansiBrightBlack\": \"$surface2\",
        \"terminal.ansiBrightRed\": \"$red\",
        \"terminal.ansiBrightGreen\": \"$green\",
        \"terminal.ansiBrightYellow\": \"$yellow\",
        \"terminal.ansiBrightBlue\": \"$blue\",
        \"terminal.ansiBrightMagenta\": \"$mauve\",
        \"terminal.ansiBrightCyan\": \"$teal\",
        \"terminal.ansiBrightWhite\": \"$text\",
        \"activityBar.background\": \"$mantle\",
        \"activityBar.foreground\": \"$text\",
        \"sideBar.background\": \"$mantle\",
        \"sideBar.foreground\": \"$text\",
        \"statusBar.background\": \"$surface0\",
        \"statusBar.foreground\": \"$text\",
        \"titleBar.activeBackground\": \"$base\",
        \"titleBar.activeForeground\": \"$text\",
        \"panel.background\": \"$mantle\"
    }"

    jq --argjson customizations "$customizations" '.["workbench.colorCustomizations"] = $customizations' "$settings" > "$settings.tmp" && mv "$settings.tmp" "$settings"

    log_success "Applied theme to vscode"
}

apply_gtk() {
    local colors="$1"
    local gtk3="$CONFIG_DIR/gtk-3.0/settings.ini"
    local gtk4="$CONFIG_DIR/gtk-4.0/settings.ini"

    eval "$colors"

    # GTK3
    if [[ -f "$gtk3" ]]; then
        cp "$gtk3" "$gtk3.bak"
        sed -i "s/gtk-theme-name=.*/gtk-theme-name=Catppuccin-$theme/" "$gtk3"
        sed -i "s/gtk-icon-theme-name=.*/gtk-icon-theme-name=Papirus-Dark/" "$gtk3"
        sed -i "s/gtk-cursor-theme-name=.*/gtk-cursor-theme-name=Bibata-Modern-Ice/" "$gtk3"
    fi

    # GTK4
    if [[ -f "$gtk4" ]]; then
        cp "$gtk4" "$gtk4.bak"
        sed -i "s/gtk-theme-name=.*/gtk-theme-name=Catppuccin-$theme/" "$gtk4"
        sed -i "s/gtk-icon-theme-name=.*/gtk-icon-theme-name=Papirus-Dark/" "$gtk4"
        sed -i "s/gtk-cursor-theme-name=.*/gtk-cursor-theme-name=Bibata-Modern-Ice/" "$gtk4"
    fi

    # Generate GTK CSS for Catppuccin
    local gtk_css="$CONFIG_DIR/gtk-3.0/gtk.css"
    cat > "$gtk_css" <<EOF
/* Catppuccin $theme GTK Theme */
@define-color bg_color $base;
@define-color fg_color $text;
@define-color base_color $mantle;
@define-color text_color $text;
@define-color selected_bg_color $mauve;
@define-color selected_fg_color $base;
@define-color accent_bg_color $mauve;
@define-color accent_fg_color $base;
@define-color border_color $surface0;
@define-color toolbar_bg_color $mantle;
@define-color toolbar_fg_color $text;
@define-color menu_bg_color $mantle;
@define-color menu_fg_color $text;
@define-color headerbar_bg_color $mantle;
@define-color headerbar_fg_color $text;
@define-color headerbar_border_color $surface0;
@define-color button_bg_color $surface0;
@define-color button_fg_color $text;
@define-color button_hover_bg_color $surface1;
@define-color button_active_bg_color $mauve;
@define-color button_active_fg_color $base;
@define-color link_color $blue;
@define-color success_color $green;
@define-color warning_color $yellow;
@define-color error_color $red;
EOF

    cp "$gtk_css" "$CONFIG_DIR/gtk-4.0/gtk.css"

    log_success "Applied theme to GTK"
}

apply_qt() {
    local colors="$1"
    local qt5ct="$CONFIG_DIR/qt5ct/qt5ct.conf"
    local qt6ct="$CONFIG_DIR/qt6ct/qt6ct.conf"

    eval "$colors"

    for qt in "$qt5ct" "$qt6ct"; do
        if [[ -f "$qt" ]]; then
            cp "$qt" "$qt.bak"
            sed -i "s/style=.*/style=Catppuccin-$theme/" "$qt"
            sed -i "s/icon_theme=.*/icon_theme=Papirus-Dark/" "$qt"
        fi
    done

    log_success "Applied theme to Qt"
}

apply_cursor() {
    local colors="$1"
    local cursor_dir="$HOME/.local/share/icons"

    eval "$colors"

    # Set cursor theme
    if command -v gsettings &> /dev/null; then
        gsettings set org.gnome.desktop.interface cursor-theme "Bibata-Modern-Ice" 2>/dev/null || true
        gsettings set org.gnome.desktop.interface cursor-size 24 2>/dev/null || true
    fi

    # X11 cursor
    cat > "$HOME/.Xcursor.theme" <<EOF
[Icon Theme]
Name=Bibata-Modern-Ice
Comment=Bibata Modern Ice Cursor Theme
Inherits=Bibata-Modern-Ice
EOF

    log_success "Applied cursor theme"
}

apply_wallpaper() {
    local theme="$1"
    local wallpaper_dir="$HOME/Pictures/Wallpapers/$theme"

    if [[ -d "$wallpaper_dir" ]]; then
        # Set wallpaper with swaybg or similar
        if command -v swaybg &> /dev/null; then
            pkill swaybg 2>/dev/null || true
            swaybg -i "$wallpaper_dir/lockscreen.png" -m fill &
        fi
        log_success "Applied wallpaper for $theme"
    else
        log_warn "Wallpaper directory not found: $wallpaper_dir"
    fi
}

# =============================================================================
# MAIN FUNCTION
# =============================================================================
main() {
    local theme=""
    local dry_run=false
    local only_component=""
    local list_only=false
    local show_current=false

    # Parse arguments
    while [[ $# -gt 0 ]]; do
        case $1 in
            -l|--list)
                list_only=true
                shift
                ;;
            -c|--current)
                show_current=true
                shift
                ;;
            -h|--help)
                usage
                exit 0
                ;;
            --dry-run)
                dry_run=true
                shift
                ;;
            --only)
                only_component="$2"
                shift 2
                ;;
            -*)
                log_error "Unknown option: $1"
                usage
                exit 1
                ;;
            *)
                if [[ -z "$theme" ]]; then
                    theme="$1"
                else
                    log_error "Multiple themes specified"
                    usage
                    exit 1
                fi
                shift
                ;;
        esac
    done

    # List themes
    if [[ "$list_only" == true ]]; then
        echo "Available themes:"
        for t in "${THEMES[@]}"; do
            echo "  $t"
        done
        exit 0
    fi

    # Show current theme
    if [[ "$show_current" == true ]]; then
        if [[ -f "$CURRENT_THEME_FILE" ]]; then
            cat "$CURRENT_THEME_FILE"
        else
            echo "catppuccin-mocha (default)"
        fi
        exit 0
    fi

    # Default theme
    if [[ -z "$theme" ]]; then
        if [[ -f "$CURRENT_THEME_FILE" ]]; then
            theme=$(cat "$CURRENT_THEME_FILE")
        else
            theme="catppuccin-mocha"
        fi
    fi

    # Validate theme
    if [[ ! " ${THEMES[*]} " =~ " ${theme} " ]]; then
        log_error "Invalid theme: $theme"
        echo "Available themes: ${THEMES[*]}"
        exit 1
    fi

    log_info "Applying theme: $theme"

    # Get theme colors
    local colors
    colors=$(get_theme_colors "$theme")

    if [[ "$dry_run" == true ]]; then
        log_info "DRY RUN - Would apply theme: $theme"
        echo "$colors"
        exit 0
    fi

    # Apply to specific component or all
    local components=("niri" "waybar" "foot" "alacritty" "kitty" "fuzzel" "wofi" "rofi" "mako" "swaync" "swaylock" "nvim" "helix" "vscode" "gtk" "qt" "cursor" "wallpaper")

    if [[ -n "$only_component" ]]; then
        components=("$only_component")
    fi

    for component in "${components[@]}"; do
        case "$component" in
            niri) apply_niri "$colors" ;;
            waybar) apply_waybar "$colors" ;;
            foot) apply_foot "$colors" ;;
            alacritty) apply_alacritty "$colors" ;;
            kitty) apply_kitty "$colors" ;;
            fuzzel) apply_fuzzel "$colors" ;;
            wofi) apply_wofi "$colors" ;;
            rofi) apply_rofi "$colors" ;;
            mako) apply_mako "$colors" ;;
            swaync) apply_swaync "$colors" ;;
            swaylock) apply_swaylock "$colors" ;;
            nvim) apply_nvim "$colors" ;;
            helix) apply_helix "$colors" ;;
            vscode) apply_vscode "$colors" ;;
            gtk) apply_gtk "$colors" ;;
            qt) apply_qt "$colors" ;;
            cursor) apply_cursor "$colors" ;;
            wallpaper) apply_wallpaper "$theme" ;;
            *) log_warn "Unknown component: $component" ;;
        esac
    done

    # Save current theme
    echo "$theme" > "$CURRENT_THEME_FILE"

    log_success "Theme '$theme' applied successfully!"

    # Reload applications
    log_info "Reloading applications..."

    # Reload waybar
    if command -v waybar &> /dev/null; then
        pkill -SIGUSR2 waybar 2>/dev/null || true
    fi

    # Reload mako
    if command -v makoctl &> /dev/null; then
        makoctl reload 2>/dev/null || true
    fi

    # Reload swaync
    if command -v swaync-client &> /dev/null; then
        swaync-client -R 2>/dev/null || true
    fi

    log_info "Done! Some applications may require restart."
}

main "$@"