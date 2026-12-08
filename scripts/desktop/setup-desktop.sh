#!/bin/bash
# setup-desktop.sh - Configure desktop environment for RUSTOS ISO
# Runs during mkiso build to set up /etc/skel and system services

set -euo pipefail

# Source directory (where this script lives)
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RICE_DIR="${SCRIPT_DIR}/../../userspace/desktop-rice"

# Target directories in the ISO rootfs
ETC_SKEL="/etc/skel"
ETC_SKEL_CONFIG="${ETC_SKEL}/.config"
ETC_SYSTEMD="/etc/systemd/system"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[OK]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

# Check if running in chroot/ISO build context
if [[ ! -d "/etc" ]] || [[ ! -w "/etc" ]]; then
    log_error "This script must run in a chroot/ISO build environment with write access to /etc"
    exit 1
fi

# =============================================================================
# 1. Copy desktop configs to /etc/skel/.config/
# =============================================================================
setup_skel_configs() {
    log_info "Setting up /etc/skel/.config with desktop configs..."

    mkdir -p "${ETC_SKEL_CONFIG}"

    # List of config directories to copy
    local configs=(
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
    )

    for config in "${configs[@]}"; do
        local src="${RICE_DIR}/.config/${config}"
        local dst="${ETC_SKEL_CONFIG}/${config}"

        if [[ -d "${src}" ]]; then
            log_info "Copying ${config} config..."
            cp -r "${src}" "${dst}"
            log_success "Copied ${config}"
        elif [[ -f "${src}" ]]; then
            log_info "Copying ${config} config file..."
            mkdir -p "$(dirname "${dst}")"
            cp "${src}" "${dst}"
            log_success "Copied ${config}"
        else
            log_warn "Config not found: ${src}"
        fi
    done

    # Copy local bin scripts
    local local_bin_src="${RICE_DIR}/.local/bin"
    local local_bin_dst="${ETC_SKEL}/.local/bin"
    if [[ -d "${local_bin_src}" ]]; then
        mkdir -p "${local_bin_dst}"
        cp -r "${local_bin_src}"/* "${local_bin_dst}/"
        chmod +x "${local_bin_dst}"/*
        log_success "Copied local bin scripts"
    fi

    # Copy wallpaper generation script
    local scripts_src="${RICE_DIR}/scripts"
    local scripts_dst="${ETC_SKEL}/.local/share/rustos/scripts"
    if [[ -d "${scripts_src}" ]]; then
        mkdir -p "${scripts_dst}"
        cp -r "${scripts_src}"/* "${scripts_dst}/"
        chmod +x "${scripts_dst}"/*.sh 2>/dev/null || true
        log_success "Copied desktop scripts"
    fi

    # Generate default wallpaper for skel
    if [[ -f "${scripts_dst}/generate-lock-wallpaper.sh" ]]; then
        mkdir -p "${ETC_SKEL}/Pictures/wallpapers"
        "${scripts_dst}/generate-lock-wallpaper.sh" "${ETC_SKEL}/Pictures/wallpapers/yamiwall_lock.png" || log_warn "Wallpaper generation failed"
        log_success "Generated default lock wallpaper"
    fi
}

# =============================================================================
# 2. Create rustos user with required groups
# =============================================================================
create_rustos_user() {
    log_info "Creating rustos user with required groups..."

    # Required groups for Wayland/desktop
    local required_groups=(
        "wheel"     # sudo access
        "video"     # GPU/DRM access
        "audio"     # Audio devices
        "seat"      # seatd seat management
        "input"     # Input devices
        "render"    # Render nodes (GPU)
        "kvm"       # QEMU/KVM access
        "docker"    # Container access (optional)
    )

    # Create groups if they don't exist
    for group in "${required_groups[@]}"; do
        if ! getent group "${group}" >/dev/null 2>&1; then
            groupadd -r "${group}" 2>/dev/null || groupadd "${group}"
            log_info "Created group: ${group}"
        fi
    done

    # Create rustos user
    if ! id "rustos" >/dev/null 2>&1; then
        useradd -m -G "$(IFS=,; echo "${required_groups[*]}")" -s /bin/bash rustos
        log_success "Created user 'rustos' with groups: ${required_groups[*]}"
    else
        # Update existing user's groups
        usermod -aG "$(IFS=,; echo "${required_groups[*]}")" rustos
        log_success "Updated user 'rustos' groups"
    fi

    # Set password (empty for auto-login, or set a default)
    echo "rustos:rustos" | chpasswd
    log_info "Set default password for rustos user"

    # Configure sudo for wheel group
    echo "%wheel ALL=(ALL:ALL) NOPASSWD: ALL" > /etc/sudoers.d/99-wheel-nopasswd
    chmod 440 /etc/sudoers.d/99-wheel-nopasswd
    log_success "Configured passwordless sudo for wheel group"
}

# =============================================================================
# 3. Configure seatd for seat management
# =============================================================================
configure_seatd() {
    log_info "Configuring seatd for seat management..."

    # Create seatd config directory
    mkdir -p /etc/seatd

    # seatd configuration
    cat > /etc/seatd/seatd.conf << 'EOF'
# seatd configuration for RUSTOS
# Provides seat management for Wayland compositors

[seat:seat0]
# Devices to include in this seat
# By default, all devices are included
# devices = ["drm:/dev/dri/card0", "input:/dev/input/event*"]

# Session control
# disable-device-acl = false

# Log level
log-level = "info"
EOF

    # Create systemd service override for seatd
    mkdir -p /etc/systemd/system/seatd.service.d
    cat > /etc/systemd/system/seatd.service.d/override.conf << 'EOF'
[Service]
# Ensure seatd starts after graphics are ready
After=systemd-udev-settle.service
Wants=systemd-udev-settle.service

# Restart on failure
Restart=on-failure
RestartSec=2
EOF

    # Enable seatd
    systemctl enable seatd.service 2>/dev/null || log_warn "seatd service not found, will need to install seatd package"
    log_success "Configured seatd"
}

# =============================================================================
# 4. Configure PipeWire/WirePlumber for audio
# =============================================================================
configure_pipewire() {
    log_info "Configuring PipeWire/WirePlumber for audio..."

    # PipeWire config directory
    mkdir -p /etc/pipewire/pipewire.conf.d
    mkdir -p /etc/wireplumber/main.lua.d

    # Main PipeWire config - enable alsa, pulse, jack
    cat > /etc/pipewire/pipewire.conf.d/99-rustos.conf << 'EOF'
# RUSTOS PipeWire configuration
# Optimized for desktop use with low latency

context.properties = {
    # Default clock rate
    default.clock.rate = 48000
    # Allow higher sample rates
    default.clock.allowed-rates = [ 48000 44100 96000 192000 ]
    # Default quantum (buffer size)
    default.clock.quantum = 1024
    # Min/max quantum
    default.clock.min-quantum = 32
    default.clock.max-quantum = 8192
    # Enable dsp
    default.dsp.enabled = true
}

# ALSA monitor configuration
alsa.monitor = {
    enabled = true
    # Auto-connect ports
    api.alsa.auto-connect = true
    # Don't reserve devices
    api.alsa.reserve = false
}

# PulseAudio compatibility
pulse = {
    enabled = true
    # Allow flatpak apps
    pulse.cmd = [
        { path = "pactl" args = "load-module module-native-protocol-unix socket=/run/user/1000/pulse/native" }
    ]
}

# JACK compatibility
jack = {
    enabled = false
}

# Session manager
session = {
    enabled = true
}
EOF

    # WirePlumber config - enable autoconnect and policy
    cat > /etc/wireplumber/main.lua.d/50-rustos-policy.lua << 'EOF'
-- RUSTOS WirePlumber policy
-- Auto-connect devices, set default volumes

-- Default volume for new sinks/sources
alsa_monitor.rules = {
    {
        matches = {
            {
                -- Match all ALSA devices
                { "device.api", "equals", "alsa" },
            },
        },
        apply_properties = {
            -- Set default volume to 75%
            ["audio.volume"] = 0.75,
            -- Enable dB-based volume
            ["api.alsa.volume.dB"] = true,
        },
    },
}

-- Auto-connect Bluetooth devices
bluez_monitor.rules = {
    {
        matches = {
            { "device.api", "equals", "bluez" },
        },
        apply_properties = {
            ["bluez5.auto-connect"] = true,
            ["bluez5.headset-role"] = "headset-unit",
        },
    },
}

-- Default nodes
link_defaults = {
    -- Default sink/source
    ["node.default-sink"] = true,
    ["node.default-source"] = true,
}

-- Session management
session = {
    -- Restore stream volumes
    ["session.restore-stream-volumes"] = true,
    -- Restore device volumes
    ["session.restore-device-volumes"] = true,
}
EOF

    # Enable PipeWire services for user
    mkdir -p /etc/systemd/user/pipewire.service.d
    cat > /etc/systemd/user/pipewire.service.d/override.conf << 'EOF'
[Service]
# Increase RLIMIT_MEMLOCK for real-time audio
LimitMEMLOCK=infinity
# Realtime priority
RealtimeKit=yes
EOF

    mkdir -p /etc/systemd/user/wireplumber.service.d
    cat > /etc/systemd/user/wireplumber.service.d/override.conf << 'EOF'
[Service]
LimitMEMLOCK=infinity
RealtimeKit=yes
EOF

    # Enable user services (will be started on login)
    log_success "Configured PipeWire/WirePlumber"
}

# =============================================================================
# 5. Configure theme switcher (Catppuccin/Dracula/Nord)
# =============================================================================
setup_theme_switcher() {
    log_info "Setting up theme switcher with Catppuccin/Dracula/Nord..."

    local theme_dir="${ETC_SKEL}/.local/share/rustos/themes"
    local switcher_script="${ETC_SKEL}/.local/bin/rustos-theme-switcher"

    mkdir -p "${theme_dir}"
    mkdir -p "$(dirname "${switcher_script}")"

    # Catppuccin Mocha theme (default)
    cat > "${theme_dir}/catppuccin-mocha.conf" << 'EOF'
# Catppuccin Mocha - Default RUSTOS theme
# =============================================================================
# Terminal (foot/alacritty/kitty)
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

# Waybar / niri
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

# Fuzzel/wofi
LAUNCHER_BG="#1e1e2ee6"
LAUNCHER_FG="#cdd6f4"
LAUNCHER_MATCH="#f5c2e7"
LAUNCHER_SELECTION_BG="#cba6f7"
LAUNCHER_SELECTION_FG="#1e1e2e"
LAUNCHER_BORDER="#cba6f7"

# Swaylock
LOCK_BG="#07060c"
LOCK_RING="#d9577c"
LOCK_INSIDE="#07060c88"
LOCK_TEXT="#ece6ff"
LOCK_WRONG="#f38ba8"
LOCK_VER="#f2c35a"
LOCK_CLEAR="#a6e3a1"

# GTK/Qt
GTK_THEME="Catppuccin-Mocha-Standard-Mauve-Dark"
ICON_THEME="Papirus-Dark"
CURSOR_THEME="Bibata-Modern-Ice"
EOF

    # Dracula theme
    cat > "${theme_dir}/dracula.conf" << 'EOF'
# Dracula Theme
# =============================================================================
TERMINAL_BG="#282a36"
TERMINAL_FG="#f8f8f2"
TERMINAL_CURSOR="#f8f8f2"
TERMINAL_BLACK="#21222c"
TERMINAL_RED="#ff5555"
TERMINAL_GREEN="#50fa7b"
TERMINAL_YELLOW="#f1fa8c"
TERMINAL_BLUE="#bd93f9"
TERMINAL_MAGENTA="#ff79c6"
TERMINAL_CYAN="#8be9fd"
TERMINAL_WHITE="#f8f8f2"
TERMINAL_BRIGHT_BLACK="#6272a4"
TERMINAL_BRIGHT_RED="#ff6e6e"
TERMINAL_BRIGHT_GREEN="#69ff94"
TERMINAL_BRIGHT_YELLOW="#ffffa5"
TERMINAL_BRIGHT_BLUE="#d6acff"
TERMINAL_BRIGHT_MAGENTA="#ff92df"
TERMINAL_BRIGHT_CYAN="#a4ffff"
TERMINAL_BRIGHT_WHITE="#ffffff"

BAR_BG="rgba(40,42,54,0.8)"
BAR_BORDER="rgba(98,114,164,0.6)"
BAR_TEXT="#f8f8f2"
ACCENT_MAUVE="#bd93f9"
ACCENT_BLUE="#bd93f9"
ACCENT_GREEN="#50fa7b"
ACCENT_YELLOW="#f1fa8c"
ACCENT_RED="#ff5555"
ACCENT_PINK="#ff79c6"
ACCENT_TEAL="#8be9fd"
ACCENT_SKY="#8be9fd"

LAUNCHER_BG="#282a36e6"
LAUNCHER_FG="#f8f8f2"
LAUNCHER_MATCH="#ff79c6"
LAUNCHER_SELECTION_BG="#bd93f9"
LAUNCHER_SELECTION_FG="#282a36"
LAUNCHER_BORDER="#bd93f9"

LOCK_BG="#1e1f29"
LOCK_RING="#bd93f9"
LOCK_INSIDE="#1e1f29cc"
LOCK_TEXT="#f8f8f2"
LOCK_WRONG="#ff5555"
LOCK_VER="#f1fa8c"
LOCK_CLEAR="#50fa7b"

GTK_THEME="Dracula"
ICON_THEME="Papirus-Dark"
CURSOR_THEME="Bibata-Modern-Ice"
EOF

    # Nord theme
    cat > "${theme_dir}/nord.conf" << 'EOF'
# Nord Theme
# =============================================================================
TERMINAL_BG="#2e3440"
TERMINAL_FG="#d8dee9"
TERMINAL_CURSOR="#d8dee9"
TERMINAL_BLACK="#3b4252"
TERMINAL_RED="#bf616a"
TERMINAL_GREEN="#a3be8c"
TERMINAL_YELLOW="#ebcb8b"
TERMINAL_BLUE="#81a1c1"
TERMINAL_MAGENTA="#b48ead"
TERMINAL_CYAN="#88c0d0"
TERMINAL_WHITE="#e5e9f0"
TERMINAL_BRIGHT_BLACK="#4c566a"
TERMINAL_BRIGHT_RED="#bf616a"
TERMINAL_BRIGHT_GREEN="#a3be8c"
TERMINAL_BRIGHT_YELLOW="#ebcb8b"
TERMINAL_BRIGHT_BLUE="#81a1c1"
TERMINAL_BRIGHT_MAGENTA="#b48ead"
TERMINAL_BRIGHT_CYAN="#8fbcbb"
TERMINAL_BRIGHT_WHITE="#eceff4"

BAR_BG="rgba(46,52,64,0.8)"
BAR_BORDER="rgba(76,86,106,0.6)"
BAR_TEXT="#d8dee9"
ACCENT_MAUVE="#b48ead"
ACCENT_BLUE="#81a1c1"
ACCENT_GREEN="#a3be8c"
ACCENT_YELLOW="#ebcb8b"
ACCENT_RED="#bf616a"
ACCENT_PINK="#b48ead"
ACCENT_TEAL="#88c0d0"
ACCENT_SKY="#88c0d0"

LAUNCHER_BG="#2e3440e6"
LAUNCHER_FG="#d8dee9"
LAUNCHER_MATCH="#b48ead"
LAUNCHER_SELECTION_BG="#81a1c1"
LAUNCHER_SELECTION_FG="#2e3440"
LAUNCHER_BORDER="#81a1c1"

LOCK_BG="#242933"
LOCK_RING="#81a1c1"
LOCK_INSIDE="#242933cc"
LOCK_TEXT="#d8dee9"
LOCK_WRONG="#bf616a"
LOCK_VER="#ebcb8b"
LOCK_CLEAR="#a3be8c"

GTK_THEME="Nordic"
ICON_THEME="Papirus-Dark"
CURSOR_THEME="Bibata-Modern-Ice"
EOF

    # Theme switcher script
    cat > "${switcher_script}" << 'EOF'
#!/bin/bash
# rustos-theme-switcher - Switch between Catppuccin/Dracula/Nord themes
# Usage: rustos-theme-switcher [catppuccin|dracula|nord|list|current]

set -euo pipefail

THEME_DIR="${HOME}/.local/share/rustos/themes"
CONFIG_DIR="${HOME}/.config"
CURRENT_THEME_FILE="${HOME}/.local/state/rustos/current-theme"

# Colors for output
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[OK]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

list_themes() {
    echo "Available themes:"
    for theme in "${THEME_DIR}"/*.conf; do
        [[ -f "$theme" ]] || continue
        basename "$theme" .conf
    done
}

get_current_theme() {
    if [[ -f "${CURRENT_THEME_FILE}" ]]; then
        cat "${CURRENT_THEME_FILE}"
    else
        echo "catppuccin-mocha"
    fi
}

apply_theme() {
    local theme_name="$1"
    local theme_file="${THEME_DIR}/${theme_name}.conf"

    if [[ ! -f "${theme_file}" ]]; then
        log_error "Theme not found: ${theme_name}"
        list_themes
        return 1
    fi

    log_info "Applying theme: ${theme_name}"

    # Source theme variables
    source "${theme_file}"

    # Create state directory
    mkdir -p "$(dirname "${CURRENT_THEME_FILE}")"
    echo "${theme_name}" > "${CURRENT_THEME_FILE}"

    # Apply to foot
    if [[ -d "${CONFIG_DIR}/foot" ]]; then
        cat > "${CONFIG_DIR}/foot/foot.ini" << FOOT_EOF
[main]
term=xterm-256color
font=JetBrainsMono Nerd Font:size=10
bold-text-in-bright=yes
letter-spacing=0
line-height=1.2

[colors]
background=${TERMINAL_BG}
foreground=${TERMINAL_FG}

black=${TERMINAL_BLACK}
red=${TERMINAL_RED}
green=${TERMINAL_GREEN}
yellow=${TERMINAL_YELLOW}
blue=${TERMINAL_BLUE}
magenta=${TERMINAL_MAGENTA}
cyan=${TERMINAL_CYAN}
white=${TERMINAL_WHITE}

bright-black=${TERMINAL_BRIGHT_BLACK}
bright-red=${TERMINAL_BRIGHT_RED}
bright-green=${TERMINAL_BRIGHT_GREEN}
bright-yellow=${TERMINAL_BRIGHT_YELLOW}
bright-blue=${TERMINAL_BRIGHT_BLUE}
bright-magenta=${TERMINAL_BRIGHT_MAGENTA}
bright-cyan=${TERMINAL_BRIGHT_CYAN}
bright-white=${TERMINAL_BRIGHT_WHITE}

cursor=${TERMINAL_CURSOR}
cursor-text=${TERMINAL_BG}

selection=${TERMINAL_BRIGHT_BLACK}

[scrollback]
lines=10000
multiplier=3

[mouse]
hide-when-typing=yes

[keyboard]
FOOT_EOF
        log_success "Updated foot config"
    fi

    # Apply to alacritty
    if [[ -d "${CONFIG_DIR}/alacritty" ]]; then
        cat > "${CONFIG_DIR}/alacritty/alacritty.toml" << ALACRITTY_EOF
[env]
TERM = "xterm-256color"

[font]
normal = { family = "JetBrainsMono Nerd Font", style = "Regular" }
bold = { family = "JetBrainsMono Nerd Font", style = "Bold" }
italic = { family = "JetBrainsMono Nerd Font", style = "Italic" }
bold_italic = { family = "JetBrainsMono Nerd Font", style = "Bold Italic" }
size = 10.0

[colors.primary]
background = '${TERMINAL_BG}'
foreground = '${TERMINAL_FG}'

[colors.normal]
black   = '${TERMINAL_BLACK}'
red     = '${TERMINAL_RED}'
green   = '${TERMINAL_GREEN}'
yellow  = '${TERMINAL_YELLOW}'
blue    = '${TERMINAL_BLUE}'
magenta = '${TERMINAL_MAGENTA}'
cyan    = '${TERMINAL_CYAN}'
white   = '${TERMINAL_WHITE}'

[colors.bright]
black   = '${TERMINAL_BRIGHT_BLACK}'
red     = '${TERMINAL_BRIGHT_RED}'
green   = '${TERMINAL_BRIGHT_GREEN}'
yellow  = '${TERMINAL_BRIGHT_YELLOW}'
blue    = '${TERMINAL_BRIGHT_BLUE}'
magenta = '${TERMINAL_BRIGHT_MAGENTA}'
cyan    = '${TERMINAL_BRIGHT_CYAN}'
white   = '${TERMINAL_BRIGHT_WHITE}'

[colors.cursor]
text = '${TERMINAL_BG}'
cursor = '${TERMINAL_CURSOR}'

[window]
opacity = 0.95
decorations = "none"
padding = { x = 12, y = 12 }

[scrolling]
history = 10000
multiplier = 3
ALACRITTY_EOF
        log_success "Updated alacritty config"
    fi

    # Apply to kitty
    if [[ -d "${CONFIG_DIR}/kitty" ]]; then
        cat > "${CONFIG_DIR}/kitty/kitty.conf" << KITTY_EOF
font_family JetBrainsMono Nerd Font
bold_font auto
italic_font auto
bold_italic_font auto
font_size 10.0

background ${TERMINAL_BG}
foreground ${TERMINAL_FG}
cursor ${TERMINAL_CURSOR}

color0 ${TERMINAL_BLACK}
color1 ${TERMINAL_RED}
color2 ${TERMINAL_GREEN}
color3 ${TERMINAL_YELLOW}
color4 ${TERMINAL_BLUE}
color5 ${TERMINAL_MAGENTA}
color6 ${TERMINAL_CYAN}
color7 ${TERMINAL_WHITE}
color8 ${TERMINAL_BRIGHT_BLACK}
color9 ${TERMINAL_BRIGHT_RED}
color10 ${TERMINAL_BRIGHT_GREEN}
color11 ${TERMINAL_BRIGHT_YELLOW}
color12 ${TERMINAL_BRIGHT_BLUE}
color13 ${TERMINAL_BRIGHT_MAGENTA}
color14 ${TERMINAL_BRIGHT_CYAN}
color15 ${TERMINAL_BRIGHT_WHITE}

selection_foreground ${TERMINAL_BG}
selection_background ${TERMINAL_CURSOR}

window_padding_width 12
background_opacity 0.95
KITTY_EOF
        log_success "Updated kitty config"
    fi

    # Apply to fuzzel
    if [[ -d "${CONFIG_DIR}/fuzzel" ]]; then
        cat > "${CONFIG_DIR}/fuzzel/fuzzel.ini" << FUZZEL_EOF
[main]
run=true
drun=true
window=false
clipboard=false

background=${LAUNCHER_BG}
text=${LAUNCHER_FG}
match=${LAUNCHER_MATCH}
selection_background=${LAUNCHER_SELECTION_BG}
selection_text=${LAUNCHER_SELECTION_FG}
input_text=${LAUNCHER_FG}
prompt_text=${LAUNCHER_MATCH}
border=${LAUNCHER_BORDER}
scroll_indicator=${LAUNCHER_BORDER}

width=60
lines=15
max-entries=15
anchor=center
margin=0,0,0,0
padding=24,16,24,16

font=JetBrains Mono Nerd Font 11
prompt-font=JetBrains Mono Nerd Font 11

border-width=2
border-radius=16
layer=overlay

animation-duration=150
animation-easing=ease-out-cubic

fuzzy=true
fuzzy-min-length=1
fuzzy-max-distance=3
case-insensitive=true

[bindings]
down=Down,Ctrl+n,Ctrl+j
up=Up,Ctrl+p,Ctrl+k
select=Return,Ctrl+m
quit=Escape,Ctrl+g,Ctrl+c
delete=BackSpace,Ctrl+h
delete-word=Ctrl+w
delete-line=Ctrl+u
move-start=Home,Ctrl+a
move-end=End,Ctrl+e
move-word-left=Ctrl+Left,Alt+b
move-word-right=Ctrl+Right,Alt+f
move-char-left=Left,Ctrl+b
move-char-right=Right,Ctrl+f
page-down=Page_Down,Ctrl+f
page-up=Page_Up,Ctrl+b
select-and-exit=Return
select-and-type=Ctrl+Return
toggle-run=Ctrl+r
toggle-drun=Ctrl+d
toggle-window=Ctrl+w
toggle-clipboard=Ctrl+y
exec-script=Ctrl+Shift+Return

[drun]
show-generic=true
show-description=true
description-max-length=60
sort=true
terminal=foot -e

[window]
format={app_id}: {title}
minimize=false

[clipboard]
max-history=100

[input-method]
enabled=true

[log]
level=warn
file=/tmp/fuzzel.log
FUZZEL_EOF
        log_success "Updated fuzzel config"
    fi

    # Apply to wofi
    if [[ -d "${CONFIG_DIR}/wofi" ]]; then
        cat > "${CONFIG_DIR}/wofi/config" << WOFI_EOF
[main]
font=JetBrainsMono Nerd Font 10
width=600
height=400
location=center
anchor=center
margin=0,0,0,0
padding=16,16,16,16
border-width=2
border-radius=12
layer=overlay
opacity=0.95

background-color=${LAUNCHER_BG}
text-color=${LAUNCHER_FG}
selection-color=${LAUNCHER_SELECTION_BG}
selection-text-color=${LAUNCHER_SELECTION_FG}
input-color=${LAUNCHER_BG}
input-text-color=${LAUNCHER_FG}
prompt-color=${LAUNCHER_MATCH}
border-color=${LAUNCHER_BORDER}
scrollbar-color=${LAUNCHER_BORDER}
scrollbar-handle-color=${TERMINAL_BRIGHT_BLACK}
separator-color=${LAUNCHER_BORDER}

mode=drun
show-icons=true
icon-theme=Papirus-Dark
icon-size=24
case-sensitive=false
fuzzy=true
allow-images=true
allow-markup=true
drun-categories=true
drun-show-actions=true
run-command={cmd}
run-shell-command=foot -e {cmd}
window-command=close

prompt=▶
placeholder=Search applications, files, commands...
lines=10
columns=1
fixed-height=true
dynamic=true
require-input=false

[bindings]
bind=Escape=exit
bind=Ctrl+c=exit
bind=Ctrl+g=exit
bind=Return=accept
bind=Ctrl+j=accept
bind=Ctrl+m=accept
bind=Ctrl+Return=accept-alt
bind=Ctrl+Shift+Return=accept-custom
bind=Tab=complete
bind=Shift+Tab=complete-prev
bind=Ctrl+n=down
bind=Ctrl+p=up
bind=Down=down
bind=Up=up
bind=Right=right
bind=Left=left
bind=Home=home
bind=End=end
bind=Ctrl+w=delete-word
bind=Ctrl+u=delete-line
bind=Ctrl+k=delete-line-end
bind=Ctrl+y=paste
bind=Ctrl+d=delete-char
bind=Backspace=backspace
bind=Delete=delete-char
WOFI_EOF
        log_success "Updated wofi config"
    fi

    # Apply to waybar (regenerate style.css from template)
    if [[ -d "${CONFIG_DIR}/waybar" ]]; then
        # We'll use a simpler approach - replace CSS variables in style.css
        if [[ -f "${CONFIG_DIR}/waybar/style.css" ]]; then
            sed -i "s/--rosewater: #[0-9a-f]*/--rosewater: #f5e0dc/g" "${CONFIG_DIR}/waybar/style.css"
            # Note: Full waybar theme regeneration would need a template
            log_warn "Waybar style.css needs manual regeneration for full theme support"
        fi
    fi

    # Apply to swaylock
    if [[ -d "${CONFIG_DIR}/swaylock" ]]; then
        cat > "${CONFIG_DIR}/swaylock/config" << SWAYLOCK_EOF
# swaylock-effects configuration - Theme: ${theme_name}

daemonize=false
ignore-empty-password=true
show-failed-attempts=true
hide-keyboard-layout=false

color=${LOCK_BG}
image=~/Pictures/wallpapers/yamiwall_lock.png
scaling=fill

clock=true
time-format=%H:%M
date-format=%A, %B %d, %Y
font=JetBrains Mono Nerd Font
font-size=72

indicator=true
indicator-radius=120
indicator-thickness=8

inside-color=${LOCK_INSIDE}
inside-ver-color=${LOCK_VER}88
inside-wrong-color=${LOCK_WRONG}88
inside-clear-color=${LOCK_CLEAR}88
inside-caps-lock-color=${ACCENT_YELLOW}88

ring-color=${LOCK_RING}
ring-ver-color=${LOCK_VER}
ring-wrong-color=${LOCK_WRONG}
ring-clear-color=${LOCK_CLEAR}
ring-caps-lock-color=${ACCENT_YELLOW}

line-color=00000000
separator-color=00000000

text-color=${LOCK_TEXT}
text-ver-color=${LOCK_TEXT}
text-wrong-color=${LOCK_TEXT}
text-clear-color=${LOCK_TEXT}
text-caps-lock-color=${LOCK_TEXT}

key-hl-color=${LOCK_RING}
bshl-color=${LOCK_WRONG}

grace=2
fade-in=0.3
SWAYLOCK_EOF
        log_success "Updated swaylock config"
    fi

    # Update GTK theme
    if command -v gsettings >/dev/null 2>&1; then
        gsettings set org.gnome.desktop.interface gtk-theme "${GTK_THEME}" 2>/dev/null || true
        gsettings set org.gnome.desktop.interface icon-theme "${ICON_THEME}" 2>/dev/null || true
        gsettings set org.gnome.desktop.interface cursor-theme "${CURSOR_THEME}" 2>/dev/null || true
    fi

    # Update Qt theme via qt5ct/qt6ct
    mkdir -p "${CONFIG_DIR}/qt5ct"
    cat > "${CONFIG_DIR}/qt5ct/qt5ct.conf" << QT_EOF
[Appearance]
style=${GTK_THEME}
icon_theme=${ICON_THEME}
font="JetBrains Mono,10,-1,5,50,0,0,0,0,0"
palette=dark
QT_EOF

    mkdir -p "${CONFIG_DIR}/qt6ct"
    cat > "${CONFIG_DIR}/qt6ct/qt6ct.conf" << QT_EOF
[Appearance]
style=${GTK_THEME}
icon_theme=${ICON_THEME}
font="JetBrains Mono,10,-1,5,50,0,0,0,0,0"
palette=dark
QT_EOF

    # Reload niri if running
    if command -v niri >/dev/null 2>&1 && pgrep -x niri >/dev/null; then
        niri msg action reload-config 2>/dev/null || log_warn "Could not reload niri config"
    fi

    # Reload waybar if running
    if pgrep -x waybar >/dev/null; then
        pkill -SIGUSR2 waybar 2>/dev/null || log_warn "Could not reload waybar"
    fi

    log_success "Theme '${theme_name}' applied successfully!"
    log_info "Some changes may require restarting applications (foot, waybar, etc.)"
}

# Main
case "${1:-}" in
    list)
        list_themes
        ;;
    current)
        get_current_theme
        ;;
    "")
        log_error "Usage: $0 [theme-name|list|current]"
        list_themes
        exit 1
        ;;
    *)
        apply_theme "$1"
        ;;
esac
EOF

    chmod +x "${switcher_script}"
    log_success "Created theme switcher at ${switcher_script}"

    # Create default theme symlink
    ln -sf catppuccin-mocha.conf "${theme_dir}/default.conf"

    # Create mkiso overlay hook for theme
    local overlay_hook="/etc/mkiso/overlays/99-theme-switcher.sh"
    mkdir -p "$(dirname "${overlay_hook}")"
    cat > "${overlay_hook}" << 'EOF'
#!/bin/bash
# mkiso overlay hook: Install theme switcher and default theme
# This runs during ISO build

set -euo pipefail

TARGET_ROOT="${1:-/mnt}"

# Copy theme files to target
cp -r /etc/skel/.local/share/rustos/themes "${TARGET_ROOT}/etc/skel/.local/share/rustos/"
cp /etc/skel/.local/bin/rustos-theme-switcher "${TARGET_ROOT}/etc/skel/.local/bin/"

# Set default theme for live user
mkdir -p "${TARGET_ROOT}/etc/skel/.local/state/rustos"
echo "catppuccin-mocha" > "${TARGET_ROOT}/etc/skel/.local/state/rustos/current-theme"

echo "Theme switcher installed in ISO overlay"
EOF
    chmod +x "${overlay_hook}"
    log_success "Created mkiso overlay hook for theme switcher"
}

# =============================================================================
# 6. Configure niri with glass/blur, animations, vim keys (already in rice)
# =============================================================================
configure_niri() {
    log_info "Configuring niri (configs already in desktop-rice)..."
    
    # Ensure niri config directory exists in skel
    mkdir -p "${ETC_SKEL_CONFIG}/niri"
    
    # The niri config.kdl is already copied from desktop-rice
    # Just verify it exists
    if [[ -f "${ETC_SKEL_CONFIG}/niri/config.kdl" ]]; then
        log_success "niri config already in place"
    else
        log_warn "niri config not found in desktop-rice"
    fi
}

# =============================================================================
# 7. Configure waybar with glassmorphism CSS, audio viz (already in rice)
# =============================================================================
configure_waybar() {
    log_info "Configuring waybar (configs already in desktop-rice)..."
    
    # Verify waybar scripts exist
    local scripts_dir="${ETC_SKEL_CONFIG}/waybar/scripts"
    mkdir -p "${scripts_dir}"
    
    # Copy audio visualizer script if not present
    if [[ ! -f "${scripts_dir}/audio_visualizer.sh" ]]; then
        cat > "${scripts_dir}/audio_visualizer.sh" << 'AUDIO_EOF'
#!/bin/bash
# Audio visualizer for waybar using pipewire/pulseaudio
# Outputs JSON with bars for CSS styling

# Get audio levels using pactl or pw-cli
# This is a simple implementation - can be replaced with cava

BARS=15
OUTPUT=""

for ((i=0; i<BARS; i++)); do
    # Generate pseudo-random heights based on time
    # In real implementation, read from audio stream
    HEIGHT=$((RANDOM % 20 + 5))
    OUTPUT="${OUTPUT}<span class='bar' style='height:${HEIGHT}px;'></span>"
done

echo "{\"text\":\"${OUTPUT}\",\"class\":\"audio-visualizer\",\"tooltip\":\"Audio Visualizer\"}"
AUDIO_EOF
        chmod +x "${scripts_dir}/audio_visualizer.sh"
    fi

    # Copy updates script
    if [[ ! -f "${scripts_dir}/updates.sh" ]]; then
        cat > "${scripts_dir}/updates.sh" << 'UPDATES_EOF'
#!/bin/bash
# Check for system updates (xbps/pacman/flatpak)

UPDATES=0
ICON=""

# Check xbps (Void Linux)
if command -v xbps-install >/dev/null 2>&1; then
    XBPS_UPDATES=$(xbps-install -nu 2>/dev/null | wc -l)
    UPDATES=$((UPDATES + XBPS_UPDATES))
    [[ $XBPS_UPDATES -gt 0 ]] && ICON="󰮯"
fi

# Check flatpak
if command -v flatpak >/dev/null 2>&1; then
    FLATPAK_UPDATES=$(flatpak remote-ls --updates 2>/dev/null | wc -l)
    UPDATES=$((UPDATES + FLATPAK_UPDATES))
    [[ $FLATPAK_UPDATES -gt 0 ]] && ICON="${ICON}󰏓"
fi

if [[ $UPDATES -gt 0 ]]; then
    echo "{\"text\":\"${ICON} ${UPDATES}\",\"class\":\"has-updates\",\"tooltip\":\"${UPDATES} updates available\"}"
else
    echo "{\"text\":\"\",\"class\":\"\",\"tooltip\":\"System up to date\"}"
fi
UPDATES_EOF
        chmod +x "${scripts_dir}/updates.sh"
    fi

    log_success "waybar scripts configured"
}

# =============================================================================
# 8. Configure fuzzel/wofi as launchers (already in rice)
# =============================================================================
configure_launchers() {
    log_info "Configuring fuzzel/wofi launchers (already in desktop-rice)..."
    log_success "Launchers configured"
}

# =============================================================================
# 9. Configure swaylock-effects for lock screen (already in rice)
# =============================================================================
configure_swaylock() {
    log_info "Configuring swaylock-effects (already in desktop-rice)..."
    log_success "swaylock configured"
}

# =============================================================================
# 10. Create QEMU test script with GPU passthrough
# =============================================================================
create_qemu_test_script() {
    log_info "Creating QEMU test script with virtio-gpu..."

    local qemu_script="/usr/local/bin/rustos-qemu-test"
    mkdir -p "$(dirname "${qemu_script}")"

    cat > "${qemu_script}" << 'QEMU_EOF'
#!/bin/bash
# rustos-qemu-test - Test RUSTOS ISO in QEMU with GPU passthrough
# Supports: virtio-gpu, virgl, host GPU passthrough

set -euo pipefail

ISO_PATH="${1:-}"
QEMU_IMG="${2:-/tmp/rustos-test.qcow2}"

# Colors
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[OK]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

usage() {
    cat << USAGE_EOF
Usage: $0 <iso-path> [disk-image-path]

Test RUSTOS ISO in QEMU with various GPU configurations.

GPU Options (set via GPU_MODE env var):
  virtio-gpu    - VirtIO GPU with VirGL 3D acceleration (default)
  virtio-gpu-native - VirtIO GPU native contexts (no virgl)
  host-passthrough  - VFIO GPU passthrough (requires IOMMU, root)
  none          - No GPU (headless/serial only)

Examples:
  GPU_MODE=virtio-gpu $0 rustos-desktop.iso
  GPU_MODE=host-passthrough $0 rustos-desktop.iso /dev/nvme0n1p3
USAGE_EOF
}

if [[ -z "${ISO_PATH}" ]] || [[ ! -f "${ISO_PATH}" ]]; then
    log_error "ISO path required and must exist"
    usage
    exit 1
fi

# Default to virtio-gpu with virgl
GPU_MODE="${GPU_MODE:-virtio-gpu}"

# Create disk image if it doesn't exist
if [[ ! -f "${QEMU_IMG}" ]]; then
    log_info "Creating disk image: ${QEMU_IMG}"
    qemu-img create -f qcow2 "${QEMU_IMG}" 20G
fi

# Base QEMU command
QEMU_CMD=(
    qemu-system-x86_64
    -enable-kvm
    -cpu host,migratable=on
    -smp 4
    -m 4G
    -drive file="${QEMU_IMG}",format=qcow2,if=virtio
    -cdrom "${ISO_PATH}"
    -boot d
    -netdev user,id=net0,hostfwd=tcp::2222-:22
    -device virtio-net-pci,netdev=net0
    -serial stdio
    -display gtk,gl=on
)

# GPU configuration
case "${GPU_MODE}" in
    virtio-gpu)
        log_info "Using virtio-gpu with VirGL 3D acceleration"
        QEMU_CMD+=(
            -device virtio-gpu-pci,virgl=on,xres=1920,yres=1080
            -device virtio-keyboard-pci
            -device virtio-mouse-pci
            -display gtk,gl=on
        )
        export MESA_GL_VERSION_OVERRIDE=4.5
        export MESA_GLSL_VERSION_OVERRIDE=450
        ;;
    virtio-gpu-native)
        log_info "Using virtio-gpu with native contexts"
        QEMU_CMD+=(
            -device virtio-gpu-pci,virgl=off,xres=1920,yres=1080
            -display gtk,gl=on
        )
        ;;
    host-passthrough)
        log_info "Using host GPU passthrough (VFIO)"
        # Requires: VFIO kernel module, IOMMU, GPU bound to vfio-pci
        GPU_PCI="${GPU_PCI:-}"
        if [[ -z "${GPU_PCI}" ]]; then
            log_error "GPU_PCI environment variable required for host-passthrough (e.g., 0000:01:00.0)"
            exit 1
        fi
        QEMU_CMD+=(
            -device vfio-pci,host="${GPU_PCI}",multifunction=on
            -display none
            -vga none
        )
        ;;
    none)
        log_info "Running headless (no GPU)"
        QEMU_CMD+=(
            -display none
            -vga none
            -nographic
        )
        ;;
    *)
        log_error "Unknown GPU_MODE: ${GPU_MODE}"
        usage
        exit 1
        ;;
esac

# UEFI firmware (OVMF)
if [[ -f "/usr/share/edk2/x64/OVMF_CODE.fd" ]]; then
    QEMU_CMD+=(
        -drive if=pflash,format=raw,readonly=on,file=/usr/share/edk2/x64/OVMF_CODE.fd
        -drive if=pflash,format=raw,file=/tmp/OVMF_VARS.fd
    )
    # Copy OVMF_VARS if not exists
    [[ -f "/tmp/OVMF_VARS.fd" ]] || cp /usr/share/edk2/x64/OVMF_VARS.fd /tmp/OVMF_VARS.fd
fi

log_info "Starting QEMU with GPU_MODE=${GPU_MODE}"
log_info "ISO: ${ISO_PATH}"
log_info "Disk: ${QEMU_IMG}"
log_info "SSH: ssh -p 2222 rustos@localhost"
echo ""

# Run QEMU
exec "${QEMU_CMD[@]}"
QEMU_EOF

    chmod +x "${qemu_script}"
    log_success "Created QEMU test script at ${qemu_script}"

    # Also create a simpler test script for CI
    local ci_script="/usr/local/bin/rustos-qemu-ci"
    cat > "${ci_script}" << 'CI_EOF'
#!/bin/bash
# rustos-qemu-ci - Minimal QEMU test for CI (headless, no GPU)

set -euo pipefail

ISO_PATH="${1:-}"

if [[ -z "${ISO_PATH}" ]] || [[ ! -f "${ISO_PATH}" ]]; then
    echo "Usage: $0 <iso-path>"
    exit 1
fi

# Run headless with serial console
qemu-system-x86_64 \
    -enable-kvm \
    -cpu host \
    -smp 2 \
    -m 2G \
    -cdrom "${ISO_PATH}" \
    -boot d \
    -netdev user,id=net0 \
    -device virtio-net-pci,netdev=net0 \
    -nographic \
    -serial mon:stdio \
    -no-reboot \
    -watchdog-action reset \
    -device virtio-rng-pci
CI_EOF
    chmod +x "${ci_script}"
    log_success "Created CI QEMU test script at ${ci_script}"
}

# =============================================================================
# Main execution
# =============================================================================
main() {
    log_info "Starting RUSTOS desktop environment setup..."
    
    setup_skel_configs
    create_rustos_user
    configure_seatd
    configure_pipewire
    setup_theme_switcher
    configure_niri
    configure_waybar
    configure_launchers
    configure_swaylock
    create_qemu_test_script
    
    log_success "RUSTOS desktop environment setup complete!"
    log_info "Summary:"
    log_info "  - Configs copied to /etc/skel/.config/"
    log_info "  - User 'rustos' created with groups: wheel,video,audio,seat,input,render,kvm"
    log_info "  - seatd configured for seat management"
    log_info "  - PipeWire/WirePlumber configured for audio"
    log_info "  - Theme switcher (Catppuccin/Dracula/Nord) installed"
    log_info "  - niri/waybar/foot/fuzzel/wofi/swaylock configs in place"
    log_info "  - QEMU test script created at /usr/local/bin/rustos-qemu-test"
}

# Run main if not sourced
if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
    main "$@"
fi