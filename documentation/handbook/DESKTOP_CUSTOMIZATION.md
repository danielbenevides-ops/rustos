# Desktop Customization

## Overview

This chapter provides deep customization guides for the RUSTOS desktop stack: **niri** (scrollable-tiling Wayland compositor), **waybar** (status bar), and **yamiwall** (wallpaper daemon). While DESKTOP_ENVIRONMENT.md covers basic setup, this chapter focuses on advanced theming, scripting, and workflow optimization.

---

## niri Advanced Configuration

### Complete Configuration Reference

```kdl
// ~/.config/niri/kdl
// Full niri configuration with all options

// ==================== INPUT ====================
input {
    keyboard {
        xkb_layout "us,br,de"
        xkb_variant ",abnt2,"
        xkb_options "grp:alt_shift_toggle,caps:escape,compose:ralt"
        repeat_rate 25
        repeat_delay 300
    }
    
    mouse {
        accel_profile "flat"
        sensitivity 0.5
        natural_scroll false
    }
    
    touchpad {
        tap true
        tap_button_map "lrm"
        natural_scroll true
        accel_profile "flat"
        sensitivity 0.3
        disable_while_typing true
    }
    
    // Tablet support
    tablet {
        mapping "output:eDP-1"
    }
}

// ==================== OUTPUT ====================
output "eDP-1" {
    resolution "1920x1080@144"
    scale 1.0
    transform "normal"
    enabled true
}

output "HDMI-A-1" {
    resolution "2560x1440@60"
    scale 1.0
    transform "normal"
    enabled true
    position "right-of eDP-1"
}

// Dynamic output configuration via script
// output "DP-1" {
//     mode "auto"
//     scale "auto"
// }

// ==================== WINDOW MANAGEMENT ====================
window {
    default_layout "column"
    border_width 2
    border_color_focused "#89b4fa"
    border_color_unfocused "#313244"
    border_color_urgent "#f38ba8"
    gaps 4
    focus_follows_mouse true
    click_to_focus true
    
    // Float rules - comprehensive list
    float_rule { app_id "pavucontrol" }
    float_rule { app_id "nm-connection-editor" }
    float_rule { app_id "blueman-manager" }
    float_rule { app_id "gnome-calculator" }
    float_rule { app_id "org.gnome.Characters" }
    float_rule { app_id "org.gnome.Calendar" }
    float_rule { title "Picture-in-Picture" }
    float_rule { window_type "dialog" }
    float_rule { window_type "menu" }
    float_rule { window_type "tooltip" }
    float_rule { window_type "splash" }
    float_rule { window_type "utility" }
    
    // Specific app rules
    // window_rule {
    //     match { app_id "firefox" }
    //     layout "column"
    //     // opacity 0.95
    // }
    
    // window_rule {
    //     match { app_id "code" }
    //     layout "column"
    // }
}

// ==================== KEYBINDINGS ====================
keybindings {
    mod "Super"
    
    // === Launchers ===
    bind "Return" { spawn "foot" }
    bind "Shift+Return" { spawn "alacritty" }
    bind "R" { spawn "bemenu-run" }
    bind "D" { spawn "bemenu-run" }
    bind "Shift+R" { spawn "foot -e niri msg action reload-config" }
    
    // === Window Management ===
    bind "Q" { close_window }
    bind "F" { toggle_fullscreen }
    bind "Shift+F" { toggle_floating }
    bind "M" { toggle_maximized }
    bind "Shift+M" { toggle_minimized }
    
    // Focus
    bind "H" { focus_left }
    bind "J" { focus_down }
    bind "K" { focus_up }
    bind "L" { focus_right }
    bind "Tab" { focus_next }
    bind "Shift+Tab" { focus_prev }
    bind "Escape" { focus_prev }
    
    // Move windows
    bind "Shift+H" { move_left }
    bind "Shift+J" { move_down }
    bind "Shift+K" { move_up }
    bind "Shift+L" { move_right }
    
    // Resize (floating mode)
    bind "Control+H" { resize_left 50 }
    bind "Control+J" { resize_down 50 }
    bind "Control+K" { resize_up 50 }
    bind "Control+L" { resize_right 50 }
    
    // === Workspaces (Scrollable) ===
    bind "1" { workspace 1 }
    bind "2" { workspace 2 }
    bind "3" { workspace 3 }
    bind "4" { workspace 4 }
    bind "5" { workspace 5 }
    bind "6" { workspace 6 }
    bind "7" { workspace 7 }
    bind "8" { workspace 8 }
    bind "9" { workspace 9 }
    bind "0" { workspace 10 }
    
    bind "Shift+1" { move_to_workspace 1 }
    bind "Shift+2" { move_to_workspace 2 }
    bind "Shift+3" { move_to_workspace 3 }
    bind "Shift+4" { move_to_workspace 4 }
    bind "Shift+5" { move_to_workspace 5 }
    bind "Shift+6" { move_to_workspace 6 }
    bind "Shift+7" { move_to_workspace 7 }
    bind "Shift+8" { move_to_workspace 8 }
    bind "Shift+9" { move_to_workspace 9 }
    bind "Shift+0" { move_to_workspace 10 }
    
    // Scroll workspaces
    bind "ScrollUp" { workspace_prev }
    bind "Shift+ScrollUp" { move_to_workspace_prev }
    bind "ScrollDown" { workspace_next }
    bind "Shift+ScrollDown" { move_to_workspace_next }
    
    // Workspace navigation
    bind "Control+Tab" { workspace_prev }
    bind "Control+Shift+Tab" { workspace_next }
    
    // === Layouts ===
    bind "Control+L" { set_window_layout "column" }
    bind "Control+Shift+L" { set_window_layout "row" }
    bind "Control+G" { set_window_layout "grid" }
    
    // === Screenshots ===
    bind "Print" { spawn "grim -g \"$(slurp)\" - | wl-copy" }
    bind "Shift+Print" { spawn "grim - | wl-copy" }
    bind "Control+Print" { spawn "grim -g \"$(slurp)\" ~/Pictures/screenshot-$(date +%s).png" }
    
    // === Audio ===
    bind "XF86AudioRaiseVolume" { spawn "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+" }
    bind "XF86AudioLowerVolume" { spawn "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-" }
    bind "XF86AudioMute" { spawn "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle" }
    bind "XF86AudioMicMute" { spawn "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle" }
    bind "Control+XF86AudioRaiseVolume" { spawn "wpctl set-volume @DEFAULT_AUDIO_SOURCE@ 5%+" }
    bind "Control+XF86AudioLowerVolume" { spawn "wpctl set-volume @DEFAULT_AUDIO_SOURCE@ 5%-" }
    
    // === Brightness ===
    bind "XF86MonBrightnessUp" { spawn "brightnessctl set 5%+" }
    bind "XF86MonBrightnessDown" { spawn "brightnessctl set 5%-" }
    bind "Shift+XF86MonBrightnessUp" { spawn "brightnessctl set 100%" }
    bind "Shift+XF86MonBrightnessDown" { spawn "brightnessctl set 1%" }
    
    // === Power ===
    bind "XF86PowerOff" { spawn "wlogout" }
    bind "Shift+XF86PowerOff" { spawn "systemctl suspend" }
    bind "Control+XF86PowerOff" { spawn "systemctl hibernate" }
    
    // === Media ===
    bind "XF86AudioPlay" { spawn "playerctl play-pause" }
    bind "XF86AudioNext" { spawn "playerctl next" }
    bind "XF86AudioPrev" { spawn "playerctl previous" }
    bind "XF86AudioStop" { spawn "playerctl stop" }
    
    // === Custom Scripts ===
    bind "Super+E" { spawn "foot -e vifm" }
    bind "Super+B" { spawn "firefox" }
    bind "Super+Shift+B" { spawn "firefox --private-window" }
    bind "Super+V" { spawn "code" }
    bind "Super+T" { spawn "foot -e btop" }
    bind "Super+Shift+T" { spawn "foot -e htop" }
    
    // Reload & Quit
    bind "Shift+R" { reload_config }
    bind "Shift+Q" { quit }
}

// ==================== ANIMATIONS ====================
animations {
    enabled true
    duration 0.15
    easing "ease-out"
    
    window_open { enabled true }
    window_close { enabled true }
    workspace_switch { enabled true }
    window_move { enabled true }
    window_resize { enabled true }
    
    // Per-window animation overrides
    // window_open {
    //     match { app_id "firefox" }
    //     enabled false
    // }
}

// ==================== LAYOUTS ====================
layouts {
    default "column"
    // Available: column, row, grid, manual
}

// ==================== CURSOR ====================
cursor {
    theme "Bibata-Modern-Ice"
    size 24
}

// ==================== XWAYLAND ====================
xwayland {
    enabled true
    scale 1.0
    // lazy true  // Start XWayland on demand
}

// ==================== IDLE ====================
idle {
    timeout 600
    on_timeout { spawn "swaylock -f -c 1e1e2e" }
    on_timeout_warning 60 { spawn "brightnessctl set 10%" }
    on_resume { spawn "brightnessctl restore" }
    // on_timeout_warning 300 { spawn "notify-send 'Locking in 5 minutes'" }
}

// ==================== INPUT METHOD ====================
input_method {
    enabled true
    // For fcitx5:
    // preedit "true"
    // For ibus:
    // preedit "true"
}

// ==================== ENVIRONMENT ====================
env {
    // Wayland
    XDG_CURRENT_DESKTOP "niri"
    XDG_SESSION_DESKTOP "niri"
    XDG_SESSION_TYPE "wayland"
    
    // Qt
    QT_QPA_PLATFORM "wayland"
    QT_QPA_PLATFORMTHEME "qt6ct"
    QT_WAYLAND_DISABLE_WINDOWDECORATION "1"
    
    // GTK
    GDK_BACKEND "wayland,x11"
    GTK_THEME "Catppuccin-Mocha-Standard-Blue-Dark"
    
    // Firefox
    MOZ_ENABLE_WAYLAND "1"
    MOZ_DBUS_REMOTE "1"
    MOZ_USE_XINPUT2 "1"
    
    // Java
    _JAVA_AWT_WM_NONREPARENTING "1"
    
    // Cursor
    XCURSOR_THEME "Bibata-Modern-Ice"
    XCURSOR_SIZE "24"
    
    // Locale
    LANG "pt_BR.UTF-8"
    LC_ALL "pt_BR.UTF-8"
    
    // Toolkit
    SDL_VIDEODRIVER "wayland"
    CLUTTER_BACKEND "wayland"
    ECORE_EVAS_ENGINE "wayland_egl"
    ELM_DISPLAY "wl"
    ELM_ACCEL "opengl"
    
    // Performance
    WLR_RENDERER "vulkan"
    WLR_DRM_DEVICES "/dev/dri/renderD128"
}
```

### niri IPC Scripting

```bash
#!/bin/bash
# ~/.local/bin/niri-workspace-manager.sh
# Advanced workspace management script

SOCKET="${NIRI_SOCKET:-/run/user/$(id -u)/niri.sock}"

niri_msg() {
    echo "$1" | socat - "UNIX-CONNECT:${SOCKET}"
}

# Get all workspaces
get_workspaces() {
    niri_msg '{"Workspaces":{}}' | jq -r '.[] | "\(.id):\(.name):\(.focused):\(.active_window)"'
}

# Create workspace with name
create_workspace() {
    local name="$1"
    niri_msg "{\"Action\":{\"Workspace\":{\"name\":\"${name}\"}}}"
}

# Move window to named workspace
move_window_to_named() {
    local window_id="$1"
    local workspace_name="$2"
    niri_msg "{\"Action\":{\"MoveWindowToWorkspace\":{\"window_id\":${window_id},\"workspace\":\"${workspace_name}\"}}}"
}

# Rename current workspace
rename_workspace() {
    local new_name="$1"
    local focused=$(get_workspaces | grep ":true:" | cut -d: -f1)
    niri_msg "{\"Action\":{\"RenameWorkspace\":{\"workspace\":${focused},\"name\":\"${new_name}\"}}}"
}

# Layout presets
layout_preset() {
    case "$1" in
        coding)
            niri_msg '{"Action":{"SetWindowLayout":{"layout":"column"}}}'
            # Split vertically for editor + terminal
            ;;
        browsing)
            niri_msg '{"Action":{"SetWindowLayout":{"layout":"column"}}}'
            ;;
        media)
            niri_msg '{"Action":{"SetWindowLayout":{"layout":"row"}}}'
            ;;
        grid)
            niri_msg '{"Action":{"SetWindowLayout":{"layout":"grid"}}}'
            ;;
    esac
}

# Auto-arrange windows
auto_arrange() {
    local layout="${1:-column}"
    niri_msg "{\"Action\":{\"SetWindowLayout\":\"${layout}\"}}"
}

# Example: Workspace per project
setup_project_workspaces() {
    declare -A projects=(
        ["1"]="main"
        ["2"]="code"
        ["3"]="web"
        ["4"]="chat"
        ["5"]="music"
        ["6"]="notes"
    )
    
    for num in "${!projects[@]}"; do
        create_workspace "${projects[$num]}"
    done
}
```

### Dynamic Configuration with Variables

```kdl
// ~/.config/niri/kdl.d/99-dynamic.kdl
// Generate this file from a script

// Load colors from a theme file
// This is a template - use a script to generate actual values
env {
    // Theme colors (Catppuccin Mocha)
    NIRI_BORDER_FOCUSED "#89b4fa"
    NIRI_BORDER_UNFOCUSED "#313244"
    NIRI_BORDER_URGENT "#f38ba8"
    NIRI_GAPS "4"
    NIRI_BORDER_WIDTH "2"
}

// Then in main kdl:
// border_color_focused $NIRI_BORDER_FOCUSED
```

```bash
#!/bin/bash
# ~/.local/bin/generate-niri-config.sh
# Generate niri config from theme

THEME_FILE="$HOME/.config/theme/current.json"
CONFIG_TEMPLATE="$HOME/.config/niri/kdl.template"
CONFIG_OUTPUT="$HOME/.config/niri/kdl"

# Read theme
BORDER_FOCUSED=$(jq -r '.border_focused' "$THEME_FILE")
BORDER_UNFOCUSED=$(jq -r '.border_unfocused' "$THEME_FILE")
BORDER_URGENT=$(jq -r '.border_urgent' "$THEME_FILE")
GAPS=$(jq -r '.gaps' "$THEME_FILE")
BORDER_WIDTH=$(jq -r '.border_width' "$THEME_FILE")

# Generate config
sed -e "s/\$NIRI_BORDER_FOCUSED/$BORDER_FOCUSED/g" \
    -e "s/\$NIRI_BORDER_UNFOCUSED/$BORDER_UNFOCUSED/g" \
    -e "s/\$NIRI_BORDER_URGENT/$BORDER_URGENT/g" \
    -e "s/\$NIRI_GAPS/$GAPS/g" \
    -e "s/\$NIRI_BORDER_WIDTH/$BORDER_WIDTH/g" \
    "$CONFIG_TEMPLATE" > "$CONFIG_OUTPUT"

# Reload niri
niri msg action reload-config
```

---

## waybar Advanced Configuration

### Module Development

```jsonc
// ~/.config/waybar/config
// Advanced waybar with custom modules

{
    "layer": "top",
    "position": "top",
    "height": 36,
    "spacing": 8,
    
    "modules-left": [
        "niri/workspaces",
        "custom/separator",
        "niri/window",
        "custom/separator",
        "custom/system_menu"
    ],
    
    "modules-center": [
        "clock",
        "custom/weather"
    ],
    
    "modules-right": [
        "custom/updates",
        "custom/separator",
        "pulseaudio",
        "custom/separator",
        "network",
        "custom/separator",
        "cpu",
        "memory",
        "custom/separator",
        "temperature",
        "battery",
        "custom/separator",
        "tray"
    ],
    
    // ==================== Custom Modules ====================
    
    // System menu (power, settings, etc.)
    "custom/system_menu": {
        "format": "    ",
        "on-click": "~/.config/waybar/scripts/system-menu.sh",
        "tooltip": "System Menu",
        "class": "system-menu"
    },
    
    // Weather
    "custom/weather": {
        "format": "{}",
        "exec": "~/.config/waybar/scripts/weather.sh",
        "interval": 1800,
        "signal": 10,
        "return-type": "json",
        "on-click": "~/.config/waybar/scripts/weather.sh --click"
    },
    
    // Package updates
    "custom/updates": {
        "format": "{}",
        "exec": "~/.config/waybar/scripts/check-updates.sh",
        "interval": 3600,
        "signal": 11,
        "return-type": "json",
        "on-click": "foot -e xbps-install -Su"
    },
    
    // Separator
    "custom/separator": {
        "format": "  │  ",
        "class": "separator"
    },
    
    // ==================== Enhanced Modules ====================
    
    "niri/workspaces": {
        "format": "{icon}",
        "format-icons": {
            "1": "1", "2": "2", "3": "3", "4": "4", "5": "5",
            "6": "6", "7": "7", "8": "8", "9": "9", "10": "10",
            "urgent": "!", "default": "●"
        },
        "on-click": "activate",
        "on-scroll-up": "prev",
        "on-scroll-down": "next",
        "tooltip": true,
        "persistent-workspaces": {
            "1": "main", "2": "code", "3": "web", "4": "chat",
            "5": "media", "6": "sys", "7": "vm", "8": "notes",
            "9": "game", "10": "misc"
        }
    },
    
    "niri/window": {
        "format": "{}",
        "max-length": 60,
        "tooltip": true,
        "format-icons": {
            "focused": "● ",
            "floating": "◌ ",
            "fullscreen": "▢ "
        }
    },
    
    "clock": {
        "format": "{:%a %d %b %H:%M}",
        "format-alt": "{:%Y-%m-%d %H:%M:%S}",
        "tooltip-format": "<big>{:%A, %B %d, %Y}</big>\n{:%H:%M:%S}",
        "on-click": "toggle-format",
        "on-scroll-up": "~/.config/waybar/scripts/calendar.sh prev",
        "on-scroll-down": "~/.config/waybar/scripts/calendar.sh next"
    },
    
    "cpu": {
        "format": "🖥 {usage}%",
        "format-alt": "🖥 {usage}% ({frequency} MHz)",
        "interval": 2,
        "on-click": "toggle-format",
        "on-scroll-up": "~/.config/waybar/scripts/cpu-governor.sh up",
        "on-scroll-down": "~/.config/waybar/scripts/cpu-governor.sh down"
    },
    
    "memory": {
        "format": "🧠 {}%",
        "format-alt": "🧠 {used}G/{total}G",
        "interval": 5
    },
    
    "temperature": {
        "thermal-zone": 0,
        "format": "🌡 {temperatureC}°C",
        "format-critical": "🔥 {temperatureC}°C",
        "critical-threshold": 80,
        "interval": 5,
        "on-click": "foot -e btop"
    },
    
    "battery": {
        "bat": "BAT0",
        "format": "{icon} {capacity}%",
        "format-charging": "⚡ {capacity}%",
        "format-plugged": "🔌 {capacity}%",
        "format-alt": "{icon} {time}",
        "format-icons": ["🔋", "🔋", "🔋", "🔋", "🔋"],
        "threshold": 15,
        "interval": 30,
        "on-click": "foot -e btop"
    },
    
    "network": {
        "format": "{icon} {essid}",
        "format-disconnected": "❌ Offline",
        "format-alt": "{ipaddr}/{cidr}",
        "interface": "wlan0",
        "interval": 10,
        "tooltip": true,
        "on-click": "nm-connection-editor",
        "on-scroll-up": "~/.config/waybar/scripts/wifi-scan.sh",
        "on-scroll-down": "~/.config/waybar/scripts/wifi-toggle.sh"
    },
    
    "pulseaudio": {
        "format": "{icon} {volume}%",
        "format-bluetooth": "{icon} {volume}% 🎧",
        "format-muted": "🔇 Muted",
        "format-source": "🎤 {volume}%",
        "format-source-muted": "🎤 Muted",
        "on-click": "pavucontrol",
        "scroll-step": 5,
        "on-scroll-up": "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+",
        "on-scroll-down": "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-",
        "on-middle-click": "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle"
    },
    
    "tray": {
        "icon-size": 18,
        "spacing": 6,
        "passive-items": ["nm-applet", "blueman-applet", "keepassxc", "kdeconnect-indicator"],
        "on-click": "toggle"
    }
}
```

### Custom Scripts

```bash
#!/bin/bash
# ~/.config/waybar/scripts/system-menu.sh
# Rofi-based system menu

MENU_ITEMS="
 Lock\n
 Logout\n
 Reboot\n
 Shutdown\n
 Suspend\n
 Hibernate\n
⚙ Settings\n
"

CHOICE=$(echo -e "$MENU_ITEMS" | rofi -dmenu -i -p "System" -theme ~/.config/rofi/powermenu.rasi)

case "$CHOICE" in
    " Lock") swaylock -f -c 1e1e2e ;;
    " Logout") niri msg action quit ;;
    " Reboot") systemctl reboot ;;
    " Shutdown") systemctl poweroff ;;
    " Suspend") systemctl suspend ;;
    " Hibernate") systemctl hibernate ;;
    "⚙ Settings") foot -e nmtui ;;
esac
```

```bash
#!/bin/bash
# ~/.config/waybar/scripts/check-updates.sh
# Check for package updates

UPDATES=$(xbps-install -un 2>/dev/null | wc -l)

if [ "$UPDATES" -gt 0 ]; then
    echo "{\"text\": \"📦 $UPDATES\", \"tooltip\": \"$UPDATES updates available\", \"class\": \"updates-available\"}"
else
    echo "{\"text\": \"\", \"tooltip\": \"System up to date\", \"class\": \"up-to-date\"}"
fi
```

```bash
#!/bin/bash
# ~/.config/waybar/scripts/weather.sh
# Weather using wttr.in

CACHE_FILE="/tmp/waybar-weather-cache"
CACHE_TIMEOUT=1800  # 30 minutes

get_weather() {
    curl -s "wttr.in/?format=j1" | jq -r '
        .current_condition[0] | 
        "\(.weatherDesc[0].value) \(.temp_C)°C \(.FeelsLikeC)°C"
    '
}

if [ "$1" = "--click" ]; then
    foot -e curl "wttr.in"
    exit 0
fi

# Check cache
if [ -f "$CACHE_FILE" ] && [ $(($(date +%s) - $(stat -c %Y "$CACHE_FILE"))) -lt $CACHE_TIMEOUT ]; then
    cat "$CACHE_FILE"
else
    WEATHER=$(get_weather)
    if [ -n "$WEATHER" ]; then
        echo "{\"text\": \"$WEATHER\", \"tooltip\": \"Click for details\"}" > "$CACHE_FILE"
        cat "$CACHE_FILE"
    else
        echo "{\"text\": \"⛅ N/A\", \"tooltip\": \"Weather unavailable\"}"
    fi
fi
```

### Advanced CSS Styling

```css
/* ~/.config/waybar/style.css */
/* Complete Catppuccin Mocha theme with animations */

@import "colors.css";

* {
    border: none;
    border-radius: 0;
    font-family: "JetBrains Mono Nerd Font", "Noto Sans", sans-serif;
    font-size: 13px;
    min-height: 0;
    transition: all 0.2s ease;
}

window#waybar {
    background: @base;
    color: @text;
    border-bottom: 2px solid @blue;
}

window#waybar.hidden {
    opacity: 0.0;
}

/* Workspaces */
#workspaces {
    padding: 0 8px;
    margin: 4px 0;
}

#workspaces button {
    padding: 0 10px;
    color: @overlay0;
    background: transparent;
    border-radius: 6px;
    transition: all 0.2s ease;
}

#workspaces button.active {
    color: @blue;
    background: alpha(@blue, 0.15);
    border-bottom: 2px solid @blue;
}

#workspaces button.urgent {
    color: @red;
    background: alpha(@red, 0.15);
    animation: pulse 1.5s infinite;
}

#workspaces button:hover {
    color: @text;
    background: alpha(@blue, 0.2);
}

#workspaces button.persistent {
    color: @green;
}

/* Window title */
#window {
    padding: 0 16px;
    color: @subtext1;
    font-weight: 500;
}

/* Clock */
#clock {
    padding: 0 16px;
    color: @peach;
    font-weight: 600;
}

/* System modules */
#cpu, #memory, #temperature, #battery, #network, #pulseaudio, #custom-updates, #custom-weather {
    padding: 0 14px;
    color: @green;
    font-weight: 500;
}

#cpu.critical, #memory.critical, #temperature.critical, #battery.critical {
    color: @red;
    animation: blink 1s infinite;
}

#custom-updates.updates-available {
    color: @yellow;
    animation: pulse 2s infinite;
}

/* Battery icons */
#battery {
    color: @green;
}

#battery.charging {
    color: @blue;
}

#battery.warning:not(.charging) {
    color: @yellow;
}

#battery.critical:not(.charging) {
    color: @red;
    animation: blink 1s infinite;
}

/* Network */
#network.disconnected {
    color: @red;
}

/* PulseAudio */
#pulseaudio.muted {
    color: @overlay0;
}

/* Tray */
#tray {
    padding: 0 8px;
}

#tray > .passive {
    -gtk-icon-effect: dim;
    opacity: 0.6;
}

#tray > .needs-attention {
    -gtk-icon-effect: highlight;
    background: alpha(@red, 0.2);
    border-radius: 4px;
}

/* Separator */
#custom-separator {
    color: @surface1;
    padding: 0 4px;
}

/* Tooltip */
tooltip {
    background: @crust;
    border: 1px solid @surface0;
    border-radius: 10px;
    padding: 10px;
    box-shadow: 0 4px 12px alpha(@crust, 0.5);
}

tooltip label {
    color: @text;
}

/* Animations */
@keyframes blink {
    0% { color: @red; }
    50% { color: @crust; }
    100% { color: @red; }
}

@keyframes pulse {
    0% { transform: scale(1); }
    50% { transform: scale(1.05); }
    100% { transform: scale(1); }
}

/* Module-specific hover effects */
#cpu:hover, #memory:hover, #temperature:hover, #battery:hover, #network:hover, #pulseaudio:hover {
    background: alpha(@surface0, 0.5);
    border-radius: 6px;
}
```

```css
/* ~/.config/waybar/colors.css */
/* Catppuccin Mocha color palette */

@base: #1e1e2e;
@mantle: #181825;
@crust: #11111b;

@text: #cdd6f4;
@subtext1: #bac2de;
@subtext0: #a6adc8;
@overlay2: #9399b2;
@overlay1: #7f849c;
@overlay0: #6c7086;
@surface2: #585b70;
@surface1: #45475a;
@surface0: #313244;

@blue: #89b4fa;
@lavender: #b4befe;
@sapphire: #74c7ec;
@sky: #89dceb;
@teal: #94e2d5;
@green: #a6e3a1;
@yellow: #f9e2af;
@peach: #fab387;
@maroon: #eba0ac;
@red: #f38ba8;
@mauve: #cba6f7;
@pink: #f5c2e7;
@flamingo: #f2cdcd;
@rosewater: #f5e0dc;
```

---

## yamiwall Advanced Configuration

### Multi-Monitor Setup

```toml
# ~/.config/yamiwall/config.toml
# Advanced multi-monitor configuration

[general]
wallpaper_dir = "~/Pictures/wallpapers"
interval = 300
transition = "fade"
transition_duration = 1.5
randomize = true
follow_workspace = true
recursive = true

# Supported image formats
valid_extensions = ["jpg", "jpeg", "png", "webp", "bmp", "gif"]

[outputs]
# Per-output configuration (matches niri output names)
"eDP-1" = { 
    scale = "fill", 
    anchor = "center",
    # Custom wallpaper directory for this output
    # wallpaper_dir = "~/Pictures/wallpapers/laptop"
}
"HDMI-A-1" = { 
    scale = "fill", 
    anchor = "center",
    # Different wallpaper set for external monitor
    # wallpaper_dir = "~/Pictures/wallpapers/external"
}
"DP-1" = { 
    scale = "crop", 
    anchor = "center"
}

# Scale modes: fill, crop, fit, center, tile
# Anchor: center, top, bottom, left, right, top-left, etc.

[daemon]
daemonize = true
pid_file = "/run/user/1000/yamiwall.pid"
log_level = "info"
log_file = "/tmp/yamiwall.log"

# Auto-restart on crash
restart_on_failure = true
restart_delay = 5

[ipc]
enabled = true
socket_path = "/run/user/1000/yamiwall.sock"
# Allow commands from other users (for scripts)
# allow_other_users = false

[hooks]
# Run scripts on wallpaper change
# on_change = "~/.config/yamiwall/hooks/on-change.sh"
# on_change_args = ["{path}", "{output}"]

[filters]
# Filter wallpapers by criteria
# min_width = 1920
# min_height = 1080
# aspect_ratio_tolerance = 0.1
# exclude_patterns = ["*thumbnail*", "*preview*"]
```

### Workspace-Specific Wallpapers

```bash
#!/bin/bash
# ~/.config/yamiwall/hooks/on-workspace-change.sh
# Called by niri when workspace changes

WORKSPACE_NAME="$1"
WALLPAPER_DIR="$HOME/Pictures/wallpapers/workspaces"

case "$WORKSPACE_NAME" in
    "main"|"1")
        yamiwall-ctl set "$WALLPAPER_DIR/main.jpg"
        ;;
    "code"|"2")
        yamiwall-ctl set "$WALLPAPER_DIR/code.jpg"
        ;;
    "web"|"3")
        yamiwall-ctl set "$WALLPAPER_DIR/web.jpg"
        ;;
    "chat"|"4")
        yamiwall-ctl set "$WALLPAPER_DIR/chat.jpg"
        ;;
    "media"|"5")
        yamiwall-ctl set "$WALLPAPER_DIR/media.jpg"
        ;;
    *)
        yamiwall-ctl random
        ;;
esac
```

```kdl
// Add to niri config for workspace change hooks
// This requires niri IPC script
keybindings {
    // ... existing bindings ...
    
    // Workspace change with wallpaper
    bind "1" { 
        spawn "niri msg action workspace 1 && ~/.config/yamiwall/hooks/on-workspace-change.sh main"
    }
    bind "2" { 
        spawn "niri msg action workspace 2 && ~/.config/yamiwall/hooks/on-workspace-change.sh code"
    }
    // ... etc
}
```

### Dynamic Wallpaper Sources

```bash
#!/bin/bash
# ~/.config/yamiwall/scripts/fetch-wallpapers.sh
# Fetch wallpapers from online sources

WALLPAPER_DIR="$HOME/Pictures/wallpapers"
mkdir -p "$WALLPAPER_DIR"

# Unsplash random
fetch_unsplash() {
    local collection="$1"
    local count="${2:-10}"
    
    for i in $(seq 1 $count); do
        curl -sL "https://source.unsplash.com/collection/${collection}/1920x1080" \
            -o "$WALLPAPER_DIR/unsplash_${collection}_${i}.jpg" &
    done
    wait
}

# Wallhaven
fetch_wallhaven() {
    local query="$1"
    local purity="100"  # SFW only
    local sorting="random"
    local page=1
    
    response=$(curl -s "https://wallhaven.cc/api/v1/search?q=${query}&purity=${purity}&sorting=${sorting}&page=${page}")
    urls=$(echo "$response" | jq -r '.data[].path')
    
    for url in $urls; do
        filename=$(basename "$url")
        curl -sL "$url" -o "$WALLPAPER_DIR/wallhaven_$filename" &
    done
    wait
}

# Reddit
fetch_reddit() {
    local subreddit="$1"
    local limit=20
    
    response=$(curl -s -H "User-Agent: wallpaper-fetcher" \
        "https://www.reddit.com/r/${subreddit}/hot.json?limit=${limit}")
    
    echo "$response" | jq -r '.data.children[].data | select(.post_hint=="image") | .url' | \
    while read url; do
        filename=$(basename "$url")
        curl -sL "$url" -o "$WALLPAPER_DIR/reddit_${subreddit}_$filename" &
    done
    wait
}

# Main
case "$1" in
    unsplash) fetch_unsplash "${2:-123456}" "${3:-10}" ;;
    wallhaven) fetch_wallhaven "${2:-nature}" ;;
    reddit) fetch_reddit "${2:-wallpapers}" ;;
    all)
        fetch_unsplash "123456" 10
        fetch_wallhaven "nature" 
        fetch_reddit "wallpapers"
        ;;
esac

# Notify yamiwall to refresh
yamiwall-ctl scan
```

---

## Theming Integration

### Complete Theme System

```bash
#!/bin/bash
# ~/.local/bin/apply-theme.sh
# Apply complete theme across all components

THEME_NAME="${1:-catppuccin-mocha}"
THEME_DIR="$HOME/.config/themes/$THEME_NAME"

if [ ! -d "$THEME_DIR" ]; then
    echo "Theme not found: $THEME_DIR"
    exit 1
fi

# Load theme colors
source "$THEME_DIR/colors.sh"

# 1. Generate niri config
sed -e "s/@BORDER_FOCUSED/$BORDER_FOCUSED/g" \
    -e "s/@BORDER_UNFOCUSED/$BORDER_UNFOCUSED/g" \
    -e "s/@BORDER_URGENT/$BORDER_URGENT/g" \
    -e "s/@GAPS/$GAPS/g" \
    "$HOME/.config/niri/kdl.template" > "$HOME/.config/niri/kdl"

# 2. Generate waybar CSS
sed -e "s/@base/$BASE/g" \
    -e "s/@text/$TEXT/g" \
    -e "s/@blue/$BLUE/g" \
    -e "s/@green/$GREEN/g" \
    -e "s/@red/$RED/g" \
    -e "s/@yellow/$YELLOW/g" \
    -e "s/@peach/$PEACH/g" \
    -e "s/@mauve/$MAUVE/g" \
    -e "s/@surface0/$SURFACE0/g" \
    -e "s/@surface1/$SURFACE1/g" \
    -e "s/@crust/$CRUST/g" \
    "$HOME/.config/waybar/style.css.template" > "$HOME/.config/waybar/style.css"

# 3. Generate GTK theme
cat > "$HOME/.config/gtk-3.0/settings.ini" <<EOF
[Settings]
gtk-theme-name=$GTK_THEME
gtk-icon-theme-name=$ICON_THEME
gtk-font-name=$FONT_NAME
gtk-cursor-theme-name=$CURSOR_THEME
gtk-cursor-theme-size=$CURSOR_SIZE
gtk-application-prefer-dark-theme=1
gtk-enable-animations=1
EOF

cp "$HOME/.config/gtk-3.0/settings.ini" "$HOME/.config/gtk-4.0/settings.ini"

# 4. Generate Qt theme (qt6ct)
cat > "$HOME/.config/qt6ct/qt6ct.conf" <<EOF
[Appearance]
style=kvantum-dark
icon_theme=$ICON_THEME
font="$FONT_NAME,11,-1,5,50,0,0,0,0,0"
EOF

# 5. Generate foot config
cat > "$HOME/.config/foot/foot.ini" <<EOF
[main]
font=$FONT_NAME:size=11

[colors]
foreground=$FOREGROUND
background=$BACKGROUND
cursor=$CURSOR

[colors.regular]
black=$BLACK
red=$RED
green=$GREEN
yellow=$YELLOW
blue=$BLUE
magenta=$MAGENTA
cyan=$CYAN
white=$WHITE

[colors.bright]
black=$BRIGHT_BLACK
red=$BRIGHT_RED
green=$BRIGHT_GREEN
yellow=$BRIGHT_YELLOW
blue=$BRIGHT_BLUE
magenta=$BRIGHT_MAGENTA
cyan=$BRIGHT_CYAN
white=$BRIGHT_WHITE
EOF

# 6. Reload all
niri msg action reload-config
pkill -USR1 waybar
yamiwall-ctl reload

notify-send "Theme Applied" "$THEME_NAME"
```

### Theme Definition

```bash
# ~/.config/themes/catppuccin-mocha/colors.sh
# Catppuccin Mocha color definitions

# Base
BASE="#1e1e2e"
MANTLE="#181825"
CRUST="#11111b"

# Text
TEXT="#cdd6f4"
SUBTEXT1="#bac2de"
SUBTEXT0="#a6adc8"
OVERLAY2="#9399b2"
OVERLAY1="#7f849c"
OVERLAY0="#6c7086"
SURFACE2="#585b70"
SURFACE1="#45475a"
SURFACE0="#313244"

# Colors
BLUE="#89b4fa"
LAVENDER="#b4befe"
SAPPHIRE="#74c7ec"
SKY="#89dceb"
TEAL="#94e2d5"
GREEN="#a6e3a1"
YELLOW="#f9e2af"
PEACH="#fab387"
MAROON="#eba0ac"
RED="#f38ba8"
MAUVE="#cba6f7"
PINK="#f5c2e7"
FLAMINGO="#f2cdcd"
ROSEWATER="#f5e0dc"

# Terminal colors
FOREGROUND="#cdd6f4"
BACKGROUND="#1e1e2e"
CURSOR="#f5e0dc"

BLACK="#45475a"
RED_T="#f38ba8"
GREEN_T="#a6e3a1"
YELLOW_T="#f9e2af"
BLUE_T="#89b4fa"
MAGENTA="#f5c2e7"
CYAN="#94e2d5"
WHITE="#bac2de"

BRIGHT_BLACK="#585b70"
BRIGHT_RED="#f38ba8"
BRIGHT_GREEN="#a6e3a1"
BRIGHT_YELLOW="#f9e2af"
BRIGHT_BLUE="#89b4fa"
BRIGHT_MAGENTA="#f5c2e7"
BRIGHT_CYAN="#94e2d5"
BRIGHT_WHITE="#a6adc8"

# UI
BORDER_FOCUSED="$BLUE"
BORDER_UNFOCUSED="$SURFACE0"
BORDER_URGENT="$RED"
GAPS="4"

# Themes
GTK_THEME="Catppuccin-Mocha-Standard-Blue-Dark"
ICON_THEME="Papirus-Dark"
FONT_NAME="JetBrains Mono Nerd Font"
CURSOR_THEME="Bibata-Modern-Ice"
CURSOR_SIZE="24"
```

---

## Performance Optimization

### niri Performance

```kdl
// ~/.config/niri/kdl
// Performance tuning

animations {
    enabled true
    duration 0.1
    easing "ease-out"
    
    // Disable for specific apps
    window_open {
        match { app_id "firefox" }
        enabled false
    }
    window_open {
        match { app_id "code" }
        enabled false
    }
}

// Reduce gaps for more screen real estate
window {
    gaps 2
    border_width 1
}

// Disable unused features
// idle {
//     timeout 0  // Disable idle
// }
```

### waybar Performance

```jsonc
// ~/.config/waybar/config
// Performance optimizations

{
    // Increase intervals for less frequent updates
    "cpu": { "interval": 5 },
    "memory": { "interval": 10 },
    "temperature": { "interval": 10 },
    "battery": { "interval": 60 },
    "network": { "interval": 30 },
    
    // Disable tooltips for heavy modules
    "cpu": { "tooltip": false },
    "memory": { "tooltip": false },
    
    // Use return-type json for custom scripts (faster)
    "custom/updates": { "return-type": "json" }
}
```

---

## Troubleshooting Customization

| Issue | Solution |
|-------|----------|
| niri config not reloading | Check syntax: `niri --validate`, check logs |
| waybar module not showing | Test script: `~/.config/waybar/scripts/script.sh`, check JSON output |
| yamiwall not changing wallpaper | Check `yamiwall-ctl get`, verify wallpaper directory exists |
| Theme not applying | Run `fc-cache -fv`, restart applications |
| Animations laggy | Reduce duration, disable for heavy apps |
| Custom script errors | Check script permissions (`chmod +x`), shebang line |

---

## Resources

- [niri Configuration](https://github.com/YaLTeR/niri/blob/main/docs/configuration.md)
- [waybar Configuration](https://github.com/Alexays/Waybar/wiki/Configuration)
- [yamiwall Documentation](https://github.com/dnakov/yamiwall)
- [Catppuccin Theme](https://github.com/catppuccin/catppuccin)
- [RUSTOS Desktop Environment](DESKTOP_ENVIRONMENT.md)

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*