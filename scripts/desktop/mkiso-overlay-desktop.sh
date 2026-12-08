#!/bin/bash
# mkiso-overlay-desktop.sh - mkiso overlay hook for desktop environment
# Runs during ISO build to install desktop configs and services

set -euo pipefail

# This script is called by mkiso with the target rootfs as first argument
TARGET_ROOT="${1:-/mnt}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RICE_DIR="${SCRIPT_DIR}/../../userspace/desktop-rice"

# Colors
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[OVERLAY]${NC} $*"; }
log_success() { echo -e "${GREEN}[OK]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

# =============================================================================
# Copy desktop configs to /etc/skel
# =============================================================================
log_info "Installing desktop configs to ${TARGET_ROOT}/etc/skel/.config"

ETC_SKEL_CONFIG="${TARGET_ROOT}/etc/skel/.config"
mkdir -p "${ETC_SKEL_CONFIG}"

configs=(
    "niri"
    "waybar"
    "foot"
    "alacritty"
    "kitty"
    "fuzzel"
    "wofi"
    "rofi"
    "mako"
    "swaync"
    "swaylock"
    "swayidle"
    "gtk-3.0"
    "gtk-4.0"
)

for config in "${configs[@]}"; do
    src="${RICE_DIR}/.config/${config}"
    dst="${ETC_SKEL_CONFIG}/${config}"
    if [[ -d "${src}" ]]; then
        cp -r "${src}" "${dst}"
        log_success "Installed ${config} config"
    elif [[ -f "${src}" ]]; then
        mkdir -p "$(dirname "${dst}")"
        cp "${src}" "${dst}"
        log_success "Installed ${config} config file"
    fi
done

# =============================================================================
# Copy local bin scripts
# =============================================================================
log_info "Installing local bin scripts"
LOCAL_BIN="${TARGET_ROOT}/etc/skel/.local/bin"
mkdir -p "${LOCAL_BIN}"

if [[ -d "${RICE_DIR}/.local/bin" ]]; then
    cp -r "${RICE_DIR}/.local/bin/"* "${LOCAL_BIN}/"
    chmod +x "${LOCAL_BIN}"/*
    log_success "Installed local bin scripts"
fi

# =============================================================================
# Install theme switcher
# =============================================================================
log_info "Installing theme switcher"
THEME_DIR="${TARGET_ROOT}/etc/skel/.local/share/rustos/themes"
mkdir -p "${THEME_DIR}"

# Copy theme files
if [[ -d "${SCRIPT_DIR}/themes" ]]; then
    cp "${SCRIPT_DIR}/themes/"*.conf "${THEME_DIR}/"
else
    # Generate default themes
    cat > "${THEME_DIR}/catppuccin-mocha.conf" << 'THEME_EOF'
# Catppuccin Mocha - Default RUSTOS theme
TERMINAL_BG="#1e1e2e"
TERMINAL_FG="#cdd6f4"
TERMINAL_CURSOR="#f5e0dc"
TERMINAL_BLACK="#181825"
TERMINAL_RED="#f38ba8"
TERMINAL_GREEN="#a6e3a1"
TERMINAL_YELLOW="#f9e2af"
TERMINAL_BLUE="#89b4fa"
TERMINAL_MAGENTA="#f5c2e7"
TERMINAL_CYAN="#94e2d5"
TERMINAL_WHITE="#bac2de"
TERMINAL_BRIGHT_BLACK="#313244"
TERMINAL_BRIGHT_RED="#f38ba8"
TERMINAL_BRIGHT_GREEN="#a6e3a1"
TERMINAL_BRIGHT_YELLOW="#f9e2af"
TERMINAL_BRIGHT_BLUE="#89b4fa"
TERMINAL_BRIGHT_MAGENTA="#f5c2e7"
TERMINAL_BRIGHT_CYAN="#94e2d5"
TERMINAL_BRIGHT_WHITE="#a6adc8"
BAR_BG="rgba(30,30,46,0.75)"
BAR_BORDER="rgba(49,50,68,0.6)"
BAR_TEXT="#cdd6f4"
ACCENT_MAUVE="#cba6f7"
ACCENT_BLUE="#89b4fa"
ACCENT_GREEN="#a6e3a1"
ACCENT_YELLOW="#f9e2af"
ACCENT_RED="#f38ba8"
ACCENT_PINK="#f5c2e7"
ACCENT_TEAL="#94e2d5"
ACCENT_SKY="#89dceb"
LAUNCHER_BG="#1e1e2ee6"
LAUNCHER_FG="#cdd6f4"
LAUNCHER_MATCH="#f5c2e7"
LAUNCHER_SELECTION_BG="#cba6f7"
LAUNCHER_SELECTION_FG="#1e1e2e"
LAUNCHER_BORDER="#cba6f7"
LOCK_BG="#07060c"
LOCK_RING="#d9577c"
LOCK_INSIDE="#07060c88"
LOCK_TEXT="#ece6ff"
LOCK_WRONG="#f38ba8"
LOCK_VER="#f2c35a"
LOCK_CLEAR="#a6e3a1"
GTK_THEME="Catppuccin-Mocha-Standard-Mauve-Dark"
ICON_THEME="Papirus-Dark"
CURSOR_THEME="Bibata-Modern-Ice"
THEME_EOF
    log_success "Created default Catppuccin theme"
fi

# Copy theme switcher script
cp "${SCRIPT_DIR}/rustos-theme-switcher" "${TARGET_ROOT}/etc/skel/.local/bin/" 2>/dev/null || \
    log_warn "Theme switcher script not found, skipping"

# =============================================================================
# Generate default wallpaper
# =============================================================================
log_info "Generating default wallpaper"
WALLPAPER_DIR="${TARGET_ROOT}/etc/skel/Pictures/wallpapers"
mkdir -p "${WALLPAPER_DIR}"

if [[ -f "${SCRIPT_DIR}/generate-wallpaper.py" ]]; then
    python3 "${SCRIPT_DIR}/generate-wallpaper.py" \
        "${WALLPAPER_DIR}/yamiwall_lock.png" \
        --theme catppuccin-mocha --style yamiwall \
        --width 1920 --height 1080
    log_success "Generated default lock wallpaper"
else
    # Create a simple placeholder
    convert -size 1920x1080 xc:'#1e1e2e' "${WALLPAPER_DIR}/yamiwall_lock.png" 2>/dev/null || \
        log_warn "Could not generate wallpaper (imagemagick not available)"
fi

# =============================================================================
# Install systemd services
# =============================================================================
log_info "Installing systemd services"

# seatd
mkdir -p "${TARGET_ROOT}/etc/systemd/system"
if [[ -f "${SCRIPT_DIR}/seatd.service" ]]; then
    cp "${SCRIPT_DIR}/seatd.service" "${TARGET_ROOT}/etc/systemd/system/"
    log_success "Installed seatd service"
fi

# Enable seatd
mkdir -p "${TARGET_ROOT}/etc/systemd/system/multi-user.target.wants"
ln -sf "/etc/systemd/system/seatd.service" "${TARGET_ROOT}/etc/systemd/system/multi-user.target.wants/seatd.service"

# PipeWire/WirePlumber user services
mkdir -p "${TARGET_ROOT}/etc/systemd/user"
# These are typically provided by the pipewire/wireplumber packages
# Just ensure the directories exist

# =============================================================================
# Configure sudo for wheel group
# =============================================================================
log_info "Configuring sudo for wheel group"
echo "%wheel ALL=(ALL:ALL) NOPASSWD: ALL" > "${TARGET_ROOT}/etc/sudoers.d/99-wheel-nopasswd"
chmod 440 "${TARGET_ROOT}/etc/sudoers.d/99-wheel-nopasswd"
log_success "Configured passwordless sudo"

# =============================================================================
# Create rustos user in target
# =============================================================================
log_info "Creating rustos user in target rootfs"

# Use systemd-sysusers if available
SYSUSERS_CONF="${TARGET_ROOT}/etc/sysusers.d/rustos.conf"
mkdir -p "$(dirname "${SYSUSERS_CONF}")"
cat > "${SYSUSERS_CONF}" << 'SYSUSERS_EOF'
# RUSTOS default user
u rustos - "RUSTOS Default User" /home/rustos /bin/bash
m rustos wheel
m rustos video
m rustos audio
m rustos seat
m rustos input
m rustos render
m rustos kvm
SYSUSERS_EOF
log_success "Created sysusers.d configuration"

# Also create tmpfiles.d for home directory
TMPFILES_CONF="${TARGET_ROOT}/etc/tmpfiles.d/rustos.conf"
cat > "${TMPFILES_CONF}" << 'TMPFILES_EOF'
# Create rustos home directory with correct permissions
d /home/rustos 0750 rustos rustos -
TMPFILES_EOF
log_success "Created tmpfiles.d configuration"

# =============================================================================
# Configure autologin for live ISO (optional)
# =============================================================================
AUTOLOGIN_CONF="${TARGET_ROOT}/etc/systemd/system/getty@tty1.service.d/autologin.conf"
mkdir -p "$(dirname "${AUTOLOGIN_CONF}")"
cat > "${AUTOLOGIN_CONF}" << 'AUTOLOGIN_EOF'
[Service]
ExecStart=
ExecStart=-/usr/bin/agetty --autologin rustos --noclear %I $TERM
AUTOLOGIN_EOF
log_success "Configured autologin for tty1 (live ISO)"

# =============================================================================
# Set default target to graphical
# =============================================================================
ln -sf "/usr/lib/systemd/system/graphical.target" "${TARGET_ROOT}/etc/systemd/system/default.target"
log_success "Set default target to graphical.target"

# =============================================================================
# Install QEMU test script
# =============================================================================
log_info "Installing QEMU test script"
mkdir -p "${TARGET_ROOT}/usr/local/bin"
if [[ -f "${SCRIPT_DIR}/rustos-qemu-test" ]]; then
    cp "${SCRIPT_DIR}/rustos-qemu-test" "${TARGET_ROOT}/usr/local/bin/"
    chmod +x "${TARGET_ROOT}/usr/local/bin/rustos-qemu-test"
    log_success "Installed QEMU test script"
fi

# =============================================================================
# Summary
# =============================================================================
log_success "Desktop environment overlay complete!"
echo ""
echo "Installed components:"
echo "  - niri, waybar, foot, fuzzel, wofi, swaylock configs"
echo "  - Theme switcher (Catppuccin/Dracula/Nord)"
echo "  - seatd service for seat management"
echo "  - PipeWire/WirePlumber user services"
echo "  - rustos user with groups: wheel,video,audio,seat,input,render,kvm"
echo "  - Passwordless sudo for wheel group"
echo "  - Autologin for live ISO"
echo "  - Default graphical.target"
echo "  - QEMU test script"