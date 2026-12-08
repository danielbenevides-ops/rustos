#!/bin/bash
# apply-rice.sh - Quick apply script for the yamiwall rice
# Symlinks configs to ~/.config instead of copying

set -euo pipefail

RICE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CONFIG_DIR="$HOME/.config"
LOCAL_BIN="$HOME/.local/bin"
WALLPAPER_DIR="$HOME/Pictures/wallpapers"

# Colors
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
NC='\033[0m'

link_config() {
    local src="$1"
    local dst="$2"
    mkdir -p "$(dirname "$dst")"
    if [[ -L "$dst" ]]; then
        rm "$dst"
    elif [[ -e "$dst" ]]; then
        echo -e "${YELLOW}Backing up existing $dst to $dst.bak${NC}"
        mv "$dst" "$dst.bak"
    fi
    ln -sf "$src" "$dst"
    echo -e "${GREEN}Linked${NC} $dst -> $src"
}

echo -e "${BLUE}Applying yamiwall rice from $RICE_DIR${NC}"

# niri
link_config "$RICE_DIR/.config/niri" "$CONFIG_DIR/niri"

# Waybar
link_config "$RICE_DIR/.config/waybar" "$CONFIG_DIR/waybar"

# Terminals
link_config "$RICE_DIR/.config/foot" "$CONFIG_DIR/foot"
link_config "$RICE_DIR/.config/alacritty" "$CONFIG_DIR/alacritty"
link_config "$RICE_DIR/.config/kitty" "$CONFIG_DIR/kitty"

# Launchers
link_config "$RICE_DIR/.config/fuzzel" "$CONFIG_DIR/fuzzel"
link_config "$RICE_DIR/.config/wofi" "$CONFIG_DIR/wofi"
link_config "$RICE_DIR/.config/rofi" "$CONFIG_DIR/rofi"

# Notifications
link_config "$RICE_DIR/.config/mako" "$CONFIG_DIR/mako"
link_config "$RICE_DIR/.config/swaync" "$CONFIG_DIR/swaync"

# Lock screen
link_config "$RICE_DIR/.config/swaylock" "$CONFIG_DIR/swaylock"

# Scripts
mkdir -p "$LOCAL_BIN"
for script in "$RICE_DIR/.local/bin/"*; do
    [[ -f "$script" ]] && link_config "$script" "$LOCAL_BIN/$(basename "$script")"
done

# Wallpapers
mkdir -p "$WALLPAPER_DIR"
if [[ ! -f "$WALLPAPER_DIR/yamiwall_lock.png" ]]; then
    echo -e "${BLUE}Generating lock wallpaper...${NC}"
    "$RICE_DIR/scripts/generate-lock-wallpaper.sh" "$WALLPAPER_DIR/yamiwall_lock.png"
fi

# Build yamiwall-wayland if not present
if [[ ! -f "$RICE_DIR/yamiwall_port/target/release/yamiwall-wayland" ]] && command -v cargo &> /dev/null; then
    echo -e "${BLUE}Building yamiwall-wayland...${NC}"
    cd "$RICE_DIR/yamiwall_port" && cargo build --release
fi

echo -e "${GREEN}Rice applied successfully!${NC}"
echo ""
echo "Next steps:"
echo "  1. Install required packages (see README.md)"
echo "  2. Log out and select 'niri' from your display manager"
echo "  3. Run 'yamiwall-wayland' to start animated wallpaper"
echo "  4. Press Super+L to test lock screen"