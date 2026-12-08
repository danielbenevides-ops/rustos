#!/bin/bash
# Deploy desktop-rice configurations via mkiso overlay system
# This script prepares the overlay structure for inclusion in rustos ISO

set -euo pipefail

# =============================================================================
# CONFIGURATION
# =============================================================================
RICE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OVERLAY_DIR="$RICE_DIR/overlay"
DEST_DIR="${1:-/tmp/rustos-overlay}"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[OK]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

# =============================================================================
# MAIN
# =============================================================================
main() {
    log_info "Deploying desktop-rice overlay to $DEST_DIR"

    # Clean destination
    rm -rf "$DEST_DIR"
    mkdir -p "$DEST_DIR"

    # Copy overlay structure
    log_info "Copying overlay files..."
    cp -r "$OVERLAY_DIR"/* "$DEST_DIR/"

    # Copy user configs to /etc/skel
    log_info "Setting up /etc/skel..."
    mkdir -p "$DEST_DIR/etc/skel/.config"
    mkdir -p "$DEST_DIR/etc/skel/.local/share"
    mkdir -p "$DEST_DIR/etc/skel/.local/bin"
    mkdir -p "$DEST_DIR/etc/skel/Pictures/Wallpapers"
    mkdir -p "$DEST_DIR/etc/skel/.themes"
    mkdir -p "$DEST_DIR/etc/skel/.icons"

    # Copy all .config directories
    for config_dir in "$RICE_DIR/.config"/*/; do
        if [[ -d "$config_dir" ]]; then
            basename_dir=$(basename "$config_dir")
            log_info "  Copying $basename_dir to /etc/skel/.config/"
            cp -r "$config_dir" "$DEST_DIR/etc/skel/.config/"
        fi
    done

    # Copy themes
    log_info "Copying themes..."
    cp -r "$RICE_DIR/themes"/* "$DEST_DIR/usr/share/themes/" 2>/dev/null || true
    mkdir -p "$DEST_DIR/usr/share/themes"
    cp -r "$RICE_DIR/themes"/* "$DEST_DIR/usr/share/themes/"

    # Copy scripts
    log_info "Copying scripts..."
    mkdir -p "$DEST_DIR/usr/local/bin"
    cp "$RICE_DIR/scripts/theme-switcher.sh" "$DEST_DIR/usr/local/bin/theme-switcher"
    chmod +x "$DEST_DIR/usr/local/bin/theme-switcher"

    # Copy wallpapers (placeholder)
    log_info "Setting up wallpapers..."
    mkdir -p "$DEST_DIR/usr/share/backgrounds/rustos"
    # Create placeholder wallpapers
    for theme in catppuccin-mocha catppuccin-latte catppuccin-frappe catppuccin-macchiato dracula nord; do
        convert -size 1920x1080 xc:"#1e1e2e" "$DEST_DIR/usr/share/backgrounds/rustos/${theme}.png" 2>/dev/null || \
        echo "Placeholder for $theme" > "$DEST_DIR/usr/share/backgrounds/rustos/${theme}.txt"
    done

    # Create default theme symlink
    ln -sf catppuccin-mocha.png "$DEST_DIR/usr/share/backgrounds/rustos/default.png"

    # Create environment.d for systemd
    log_info "Creating environment.d..."
    mkdir -p "$DEST_DIR/etc/environment.d"
    cat > "$DEST_DIR/etc/environment.d/99-rustos-rice.conf" <<'EOF'
# rustos desktop-rice environment variables
EDITOR=nvim
VISUAL=nvim
TERMINAL=foot
BROWSER=firefox
FILE_MANAGER=thunar
OPENER=xdg-open
QT_QPA_PLATFORM=wayland
QT_QPA_PLATFORMTHEME=qt6ct
GTK_THEME=Catppuccin-Mocha
ICON_THEME=Papirus-Dark
CURSOR_THEME=Bibata-Modern-Ice
CURSOR_SIZE=24
MOZ_ENABLE_WAYLAND=1
GTK_USE_PORTAL=1
EOF

    # Create systemd user services
    log_info "Creating systemd user services..."
    mkdir -p "$DEST_DIR/etc/systemd/user"
    cat > "$DEST_DIR/etc/systemd/user/waybar.service" <<'EOF'
[Unit]
Description=Waybar
After=graphical-session.target
Wants=graphical-session.target

[Service]
Type=simple
ExecStart=/usr/bin/waybar
Restart=on-failure
RestartSec=2
Environment=WAYLAND_DISPLAY=%w

[Install]
WantedBy=graphical-session.target
EOF

    cat > "$DEST_DIR/etc/systemd/user/mako.service" <<'EOF'
[Unit]
Description=Mako Notification Daemon
After=graphical-session.target
Wants=graphical-session.target

[Service]
Type=simple
ExecStart=/usr/bin/mako
Restart=on-failure
RestartSec=2
Environment=WAYLAND_DISPLAY=%w

[Install]
WantedBy=graphical-session.target
EOF

    cat > "$DEST_DIR/etc/systemd/user/swaync.service" <<'EOF'
[Unit]
Description=Sway Notification Center
After=graphical-session.target
Wants=graphical-session.target

[Service]
Type=simple
ExecStart=/usr/bin/swaync
Restart=on-failure
RestartSec=2
Environment=WAYLAND_DISPLAY=%w

[Install]
WantedBy=graphical-session.target
EOF

    # Create niri session
    log_info "Creating niri session..."
    mkdir -p "$DEST_DIR/usr/share/wayland-sessions"
    cat > "$DEST_DIR/usr/share/wayland-sessions/niri.desktop" <<'EOF'
[Desktop Entry]
Name=niri
Comment=A scrollable-tiling Wayland compositor
Exec=niri
Type=Application
DesktopNames=niri
EOF

    # Create niri systemd service
    cat > "$DEST_DIR/etc/systemd/user/niri.service" <<'EOF'
[Unit]
Description=niri compositor
Documentation=man:niri(1)
After=graphical-session.target
Wants=graphical-session.target

[Service]
Type=simple
ExecStart=/usr/bin/niri
Restart=on-failure
RestartSec=2
Environment=WAYLAND_DISPLAY=%w
Environment=XDG_CURRENT_DESKTOP=niri
Environment=XDG_SESSION_DESKTOP=niri
Environment=XDG_SESSION_TYPE=wayland

[Install]
WantedBy=graphical-session.target
EOF

    # Create default target
    cat > "$DEST_DIR/etc/systemd/user/graphical-session.target" <<'EOF'
[Unit]
Description=Graphical Session
Requires=wayland-session.target
Wants=waybar.service mako.service swaync.service
EOF

    # Create wayland session target
    cat > "$DEST_DIR/etc/systemd/user/wayland-session.target" <<'EOF'
[Unit]
Description=Wayland Session
Requires=niri.service
EOF

    # Set permissions
    log_info "Setting permissions..."
    find "$DEST_DIR" -type f -name "*.sh" -exec chmod +x {} \;
    find "$DEST_DIR" -type f -name "*.py" -exec chmod +x {} \;

    # Create manifest
    log_info "Creating manifest..."
    cat > "$DEST_DIR/MANIFEST.txt" <<EOF
rustos desktop-rice overlay
===========================
Generated: $(date)
Version: 1.0.0

Components:
- niri compositor config
- waybar status bar (glassmorphism)
- foot terminal (Catppuccin)
- alacritty terminal (Catppuccin)
- kitty terminal (Catppuccin)
- fuzzel launcher
- wofi launcher
- rofi launcher
- mako notifications
- swaync notification center
- swaylock lock screen
- thunar file manager (custom actions)
- yazi file manager
- nnn file manager
- btop system monitor
- bottom system monitor
- zenith system monitor
- neovim editor
- helix editor
- vscode settings
- lapce editor
- Theme switcher (Catppuccin/Dracula/Nord)
- GTK/Qt theming
- Systemd user services

Themes:
- Catppuccin (Mocha, Latte, Frappe, Macchiato)
- Dracula
- Nord

Deployed to: /etc/skel/.config/ and /usr/share/
EOF

    log_success "Overlay deployed to $DEST_DIR"
    log_info "To include in mkiso, add this to your profile:"
    log_info "  overlay_dirs += [\"$DEST_DIR\"]"
}

main "$@"