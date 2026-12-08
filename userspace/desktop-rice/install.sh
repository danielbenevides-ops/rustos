#!/bin/bash
# install.sh - Install yamiwall rice configuration
# Run with: bash install.sh [--user|--system] [--dry-run]

set -euo pipefail

# ─── Configuration ────────────────────────────────────────────────────────────
RICE_DIR="/h/rustos/userspace/desktop-rice"
CONFIG_DIR="$HOME/.config"
LOCAL_BIN="$HOME/.local/bin"
LOCAL_SHARE="$HOME/.local/share"
WALLPAPER_DIR="$HOME/Pictures/wallpapers"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
MAGENTA='\033[0;35m'
CYAN='\033[0;36m'
NC='\033[0m' # No Color

# ─── Helper Functions ─────────────────────────────────────────────────────────
log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[OK]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_step() { echo -e "${MAGENTA}[STEP]${NC} $*"; }

dry_run=false
install_mode="user"

# Parse arguments
for arg in "$@"; do
    case $arg in
        --dry-run) dry_run=true ;;
        --system) install_mode="system" ;;
        --user) install_mode="user" ;;
        --help)
            echo "Usage: $0 [--user|--system] [--dry-run]"
            echo "  --user      Install to user directories (default)"
            echo "  --system    Install to system directories (requires sudo)"
            echo "  --dry-run   Show what would be done without making changes"
            exit 0
            ;;
    esac
done

run_cmd() {
    if $dry_run; then
        echo -e "${CYAN}[DRY-RUN]${NC} $*"
    else
        eval "$*"
    fi
}

# ─── Main Installation ────────────────────────────────────────────────────────
main() {
    log_step "Starting yamiwall rice installation"
    log_info "Rice directory: $RICE_DIR"
    log_info "Install mode: $install_mode"
    $dry_run && log_warn "DRY RUN MODE - no changes will be made"

    # Check rice directory exists
    if [[ ! -d "$RICE_DIR" ]]; then
        log_error "Rice directory not found: $RICE_DIR"
        exit 1
    fi

    # 1. Install niri config
    log_step "Installing niri configuration"
    run_cmd mkdir -p "$CONFIG_DIR/niri"
    run_cmd cp -v "$RICE_DIR/.config/niri/config.kdl" "$CONFIG_DIR/niri/"

    # 2. Install Waybar config
    log_step "Installing Waybar configuration"
    run_cmd mkdir -p "$CONFIG_DIR/waybar"
    run_cmd cp -v "$RICE_DIR/.config/waybar/config.jsonc" "$CONFIG_DIR/waybar/"
    run_cmd cp -v "$RICE_DIR/.config/waybar/style.css" "$CONFIG_DIR/waybar/"

    # 3. Install terminal configs
    log_step "Installing terminal configurations"
    run_cmd mkdir -p "$CONFIG_DIR/foot"
    run_cmd cp -v "$RICE_DIR/.config/foot/foot.ini" "$CONFIG_DIR/foot/"

    run_cmd mkdir -p "$CONFIG_DIR/alacritty"
    run_cmd cp -v "$RICE_DIR/.config/alacritty/alacritty.toml" "$CONFIG_DIR/alacritty/"

    run_cmd mkdir -p "$CONFIG_DIR/kitty"
    run_cmd cp -v "$RICE_DIR/.config/kitty/kitty.conf" "$CONFIG_DIR/kitty/"

    # 4. Install launcher configs
    log_step "Installing launcher configurations"
    run_cmd mkdir -p "$CONFIG_DIR/fuzzel"
    run_cmd cp -v "$RICE_DIR/.config/fuzzel/fuzzel.ini" "$CONFIG_DIR/fuzzel/"

    run_cmd mkdir -p "$CONFIG_DIR/wofi"
    run_cmd cp -v "$RICE_DIR/.config/wofi/config" "$CONFIG_DIR/wofi/"
    run_cmd cp -v "$RICE_DIR/.config/wofi/style.css" "$CONFIG_DIR/wofi/"

    run_cmd mkdir -p "$CONFIG_DIR/rofi"
    run_cmd cp -v "$RICE_DIR/.config/rofi/"*.rasi "$CONFIG_DIR/rofi/" 2>/dev/null || true

    # 5. Install notification daemon configs
    log_step "Installing notification configurations"
    run_cmd mkdir -p "$CONFIG_DIR/mako"
    run_cmd cp -v "$RICE_DIR/.config/mako/config" "$CONFIG_DIR/mako/"

    run_cmd mkdir -p "$CONFIG_DIR/swaync"
    run_cmd cp -v "$RICE_DIR/.config/swaync/config.json" "$CONFIG_DIR/swaync/"

    # 6. Install lock screen config
    log_step "Installing lock screen configuration"
    run_cmd mkdir -p "$CONFIG_DIR/swaylock"
    run_cmd cp -v "$RICE_DIR/.config/swaylock/config" "$CONFIG_DIR/swaylock/"

    # 7. Install scripts
    log_step "Installing scripts"
    run_cmd mkdir -p "$LOCAL_BIN"
    run_cmd cp -v "$RICE_DIR/.local/bin/"* "$LOCAL_BIN/"
    run_cmd chmod +x "$LOCAL_BIN/"*

    # 8. Create wallpapers directory and generate lock screen image
    log_step "Setting up wallpapers"
    run_cmd mkdir -p "$WALLPAPER_DIR"

    # Generate yamiwall-inspired lock screen wallpaper
    if command -v magick &> /dev/null; then
        log_info "Generating lock screen wallpaper with ImageMagick..."
        run_cmd magick -size "1920x1080" xc:"#07060c" \
            \( -size "1920x1080" gradient:"#07060c-#0d0b18-#161229-#241a3b-#382347" -rotate 90 \) \
            -compose blend -define compose:args=50 -composite \
            \( -size "1920x1080" xc:none -fill "#d9577c" -draw "circle 1344,324 1344,240" -blur 0x20 \) \
            -compose screen -composite \
            \( -size "1920x1080" xc:none -fill "#f4ece0" -draw "circle 1344,324 1344,304" \) \
            -composite \
            "$WALLPAPER_DIR/yamiwall_lock.png"
        log_success "Lock screen wallpaper generated"
    elif command -v convert &> /dev/null; then
        log_info "Generating lock screen wallpaper with convert..."
        run_cmd convert -size "1920x1080" xc:"#07060c" \
            \( -size "1920x1080" gradient:"#07060c-#0d0b18-#161229-#241a3b-#382347" -rotate 90 \) \
            -compose blend -define compose:args=50 -composite \
            \( -size "1920x1080" xc:none -fill "#d9577c" -draw "circle 1344,324 1344,240" -blur 0x20 \) \
            -compose screen -composite \
            \( -size "1920x1080" xc:none -fill "#f4ece0" -draw "circle 1344,324 1344,304" \) \
            -composite \
            "$WALLPAPER_DIR/yamiwall_lock.png"
        log_success "Lock screen wallpaper generated"
    else
        log_warn "ImageMagick not found, skipping wallpaper generation"
        log_info "You can generate it later with: $LOCAL_BIN/swaylock-yami"
    fi

    # 9. Build yamiwall-wayland (optional)
    log_step "Building yamiwall-wayland (optional)"
    if [[ -f "$RICE_DIR/yamiwall_port/Cargo.toml" ]]; then
        if command -v cargo &> /dev/null; then
            log_info "Building yamiwall-wayland..."
            run_cmd cd "$RICE_DIR/yamiwall_port" && cargo build --release
            if [[ -f "$RICE_DIR/yamiwall_port/target/release/yamiwall-wayland" ]]; then
                run_cmd cp -v "$RICE_DIR/yamiwall_port/target/release/yamiwall-wayland" "$LOCAL_BIN/"
                log_success "yamiwall-wayland built and installed"
            fi
        else
            log_warn "Rust/cargo not found, skipping yamiwall-wayland build"
        fi
    fi

    # 10. Install Python version (optional)
    if [[ -f "$RICE_DIR/yamiwall_port/yamiwall_wayland.py" ]]; then
        if command -v python3 &> /dev/null; then
            log_info "Installing Python yamiwall-wayland..."
            run_cmd cp -v "$RICE_DIR/yamiwall_port/yamiwall_wayland.py" "$LOCAL_BIN/yamiwall-wayland-python"
            run_cmd chmod +x "$LOCAL_BIN/yamiwall-wayland-python"
        fi
    fi

    # 11. Set up fonts (informational)
    log_step "Font requirements"
    log_info "Required fonts (install via your package manager):"
    log_info "  - jetbrains-mono-nerd-font (or nerd-fonts-jetbrains-mono)"
    log_info "  - noto-fonts-emoji"
    log_info "  - papirus-icon-theme (for fuzzel/wofi icons)"

    # 12. Dependencies checklist
    log_step "Required dependencies"
    log_info "Core packages (Arch/Fedora/Ubuntu/Debian names):"
    log_info "  niri, waybar, foot/alacritty/kitty, fuzzel/wofi, mako/swaync"
    log_info "  swaylock-effects, grim, slurp, wl-clipboard, brightnessctl"
    log_info "  pipewire, wireplumber, pavucontrol, playerctl"
    log_info "  polkit-gnome, swayidle"
    log_info "  ImageMagick (for wallpaper generation)"

    # 13. Niri window rules (informational)
    log_step "Niri window rules (add to config.kdl if needed)"
    cat << 'EOF'
# For glass/blur on specific windows:
window-rule "fuzzel" { blur true; blur-radius 30; opacity 0.95; border-radius 16 }
window-rule "wofi" { blur true; blur-radius 30; opacity 0.95; border-radius 20 }
window-rule "mako" { blur true; blur-radius 30; opacity 0.95; border-radius 14 }
window-rule "swaync" { blur true; blur-radius 30; opacity 0.95; border-radius 16 }
window-rule "yamiwall-wayland" { layer "background"; blur false; opacity 1.0 }
EOF

    log_success "Installation complete!"
    log_info ""
    log_info "Next steps:"
    log_info "  1. Install required packages for your distribution"
    log_info "  2. Install fonts: jetbrains-mono-nerd-font, noto-fonts-emoji"
    log_info "  3. Log out and select 'niri' from your display manager"
    log_info "  4. Run 'yamiwall-wayland' to start animated wallpaper"
    log_info "  5. Use Super+L to test lock screen"
    log_info ""
    log_info "Key bindings (Super = Windows key):"
    log_info "  Super+Return    - Terminal"
    log_info "  Super+D         - App launcher (fuzzel)"
    log_info "  Super+Shift+D   - App launcher (rofi)"
    log_info "  Super+H/J/K/L   - Focus windows (vim-like)"
    log_info "  Super+1-0       - Switch workspaces"
    log_info "  Super+Shift+Q   - Close window"
    log_info "  Super+F         - Fullscreen"
    log_info "  Super+O         - Overview"
    log_info "  Super+L         - Lock screen"
    log_info "  Super+Shift+R   - Reload niri config"
}

main "$@"