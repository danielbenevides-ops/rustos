# Desktop Environment

## Overview

RUSTOS uses **niri** (a scrollable-tiling Wayland compositor) as the default desktop environment, with **waybar** for status bars, **yamiwall** for wallpaper management, and a cohesive theming system.

### Component Stack

```mermaid
graph TD
    WM[niri<br/>Wayland Compositor] --> WB[waybar<br/>Status Bar]
    WM --> YW[yamiwall<br/>Wallpaper Daemon]
    WM --> WT[wtype<br/>Virtual Keyboard]
    WM --> WL[wlr-randr<br/>Display Config]
    WM --> NS[noto-fonts<br/>Font Rendering]
    
    WB --> JQ[jq<br/>JSON parsing]
    WB --> FMT[fmt<br/>Formatting]
    
    YW --> IMG[image-rs<br/>Image loading]
    YW --> WLR[wlr-layer-shell<br/>Protocol]
    
    WM --> WLROOTS[wlgroots<br/>Compositor Library]
    WLROOTS --> DRM[DRM/KMS]
    WLROOTS --> GB[GBM]
    WLROOTS --> EGL[EGL]
    
    style WM fill:#f9f,stroke:#333
    style WB fill:#bbf,stroke:#333
    style YW fill:#9f9,stroke:#333
```

---

## niri Configuration

### Installation

```bash
xbps-install -S niri waybar yamiwall wtype wlr-randr \
    noto-fonts noto-fonts-emoji noto-fonts-cjk \
    foot alacritty bemenu swaylock swayidle \
    xdg-desktop-portal-wlr polkit-gnome \
    gvfs gvfs-mtp gvfs-smb
```

### Configuration File: `~/.config/niri/kdl`

```kdl
// niri configuration - scrollable tiling Wayland compositor
// ~/.config/niri/kdl

// ==================== INPUT ====================
input {
    // Keyboard
    keyboard {
        xkb_layout "us,br"
        xkb_variant ",abnt2"
        xkb_options "grp:alt_shift_toggle,caps:escape"
        repeat_rate 25
        repeat_delay 300
    }
    
    // Mouse
    mouse {
        accel_profile "flat"
        sensitivity 0.5
        natural_scroll true
    }
    
    // Touchpad
    touchpad {
        tap true
        tap_button_map "lrm"
        natural_scroll true
        accel_profile "flat"
        sensitivity 0.3
    }
}

// ==================== OUTPUT ====================
output "eDP-1" {
    // Internal laptop display
    resolution "1920x1080"
    scale 1.0
    transform "normal"
    enabled true
}

output "HDMI-A-1" {
    // External monitor
    resolution "2560x1440"
    scale 1.0
    transform "normal"
    enabled true
    position "right-of eDP-1"
}

// ==================== WINDOW MANAGEMENT ====================
window {
    // Default layout for new windows
    default_layout "column"
    
    // Border
    border_width 2
    border_color_focused "#89b4fa"
    border_color_unfocused "#313244"
    border_color_urgent "#f38ba8"
    
    // Gaps
    gaps 4
    
    // Focus
    focus_follows_mouse true
    click_to_focus true
    
    // Float rules
    float_rule {
        app_id "pavucontrol"
    }
    float_rule {
        app_id "nm-connection-editor"
    }
    float_rule {
        title "Picture-in-Picture"
    }
    float_rule {
        window_type "dialog"
    }
    float_rule {
        window_type "menu"
    }
    float_rule {
        window_type "tooltip"
    }
    float_rule {
        window_type "splash"
    }
}

// ==================== KEYBINDINGS ====================
keybindings {
    // Mod key (Super/Windows key)
    mod "Super"
    
    // Terminal
    bind "Return" { spawn "foot" }
    bind "Shift+Return" { spawn "alacritty" }
    
    // Application launcher
    bind "R" { spawn "bemenu-run" }
    bind "D" { spawn "bemenu-run" }
    
    // Window management
    bind "Q" { close_window }
    bind "F" { toggle_fullscreen }
    bind "Shift+F" { toggle_floating }
    bind "M" { toggle_maximized }
    
    // Focus
    bind "H" { focus_left }
    bind "J" { focus_down }
    bind "K" { focus_up }
    bind "L" { focus_right }
    bind "Tab" { focus_next }
    bind "Shift+Tab" { focus_prev }
    
    // Move windows
    bind "Shift+H" { move_left }
    bind "Shift+J" { move_down }
    bind "Shift+K" { move_up }
    bind "Shift+L" { move_right }
    
    // Resize (in floating mode)
    bind "Control+H" { resize_left 50 }
    bind "Control+J" { resize_down 50 }
    bind "Control+K" { resize_up 50 }
    bind "Control+L" { resize_right 50 }
    
    // Workspaces (scrollable)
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
    bind "ScrollDown" { workspace_next }
    
    // Screenshot
    bind "Print" { spawn "grim -g \"$(slurp)\" - | wl-copy" }
    bind "Shift+Print" { spawn "grim - | wl-copy" }
    bind "Control+Print" { spawn "grim -g \"$(slurp)\" ~/Pictures/screenshot-$(date +%s).png" }
    
    // Audio
    bind "XF86AudioRaiseVolume" { spawn "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+" }
    bind "XF86AudioLowerVolume" { spawn "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-" }
    bind "XF86AudioMute" { spawn "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle" }
    bind "XF86AudioMicMute" { spawn "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle" }
    
    // Brightness
    bind "XF86MonBrightnessUp" { spawn "brightnessctl set 5%+" }
    bind "XF86MonBrightnessDown" { spawn "brightnessctl set 5%-" }
    
    // Power
    bind "XF86PowerOff" { spawn "wlogout" }
    
    // Reload config
    bind "Shift+R" { reload_config }
    
    // Quit niri
    bind "Shift+Q" { quit }
}

// ==================== ANIMATIONS ====================
animations {
    enabled true
    duration 0.15
    easing "ease-out"
    
    // Window open/close
    window_open { enabled true }
    window_close { enabled true }
    
    // Workspace switch
    workspace_switch { enabled true }
    
    // Window move/resize
    window_move { enabled true }
    window_resize { enabled true }
}

// ==================== LAYOUTS ====================
layouts {
    // Default: column (vertical stack)
    default "column"
    
    // Available: column, row, grid, manual
    // Per-window override with: `niri msg action set-window-layout <layout>`
}

// ==================== CURSOR ====================
cursor {
    theme "Bibata-Modern-Ice"
    size 24
}

// ==================== XWAYLAND ====================
xwayland {
    enabled true
    // X11 app scaling
    scale 1.0
}

// ==================== IDLE ====================
idle {
    timeout 600  // 10 minutes
    // Lock screen
    on_timeout { spawn "swaylock -f -c 1e1e2e" }
    // Dim screen before lock
    on_timeout_warning 60 { spawn "brightnessctl set 10%" }
    on_resume { spawn "brightnessctl restore" }
}

// ==================== INPUT METHOD ====================
input_method {
    enabled true
    // For fcitx5/ibus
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
    
    // Java
    _JAVA_AWT_WM_NONREPARENTING "1"
    
    // Cursor
    XCURSOR_THEME "Bibata-Modern-Ice"
    XCURSOR_SIZE "24"
    
    // Locale
    LANG "pt_BR.UTF-8"
    LC_ALL "pt_BR.UTF-8"
}
```

### niri IPC Commands

```bash
# Query workspaces
niri msg workspaces

# Query windows
niri msg windows

# Focus window
niri msg action focus-window --id 123

# Move window to workspace
niri msg action move-window-to-workspace --window-id 123 --workspace 3

# Set layout
niri msg action set-window-layout --layout grid

# Screenshot
niri msg action screenshot

# Reload config
niri msg action reload-config

# Get focused output
niri msg focused-output

# List outputs
niri msg outputs
```

---

## waybar Configuration

### Installation

```bash
xbps-install -S waybar
```

### Configuration: `~/.config/waybar/config`

```jsonc
// ~/.config/waybar/config
{
    "layer": "top",
    "position": "top",
    "height": 32,
    "spacing": 4,
    "modules-left": ["niri/workspaces", "niri/window"],
    "modules-center": ["clock"],
    "modules-right": ["pulseaudio", "network", "battery", "cpu", "memory", "temperature", "tray"],
    
    // ==================== Niri Workspaces ====================
    "niri/workspaces": {
        "format": "{icon} {name}",
        "format-icons": {
            "1": "1",
            "2": "2",
            "3": "3",
            "4": "4",
            "5": "5",
            "6": "6",
            "7": "7",
            "8": "8",
            "9": "9",
            "10": "10",
            "urgent": "!",
            "default": "●"
        },
        "on-click": "activate",
        "on-scroll-up": "prev",
        "on-scroll-down": "next",
        "tooltip": true
    },
    
    // ==================== Niri Window ====================
    "niri/window": {
        "format": "{}",
        "max-length": 50,
        "tooltip": true
    },
    
    // ==================== Clock ====================
    "clock": {
        "format": "{:%a %d %b %H:%M}",
        "format-alt": "{:%Y-%m-%d %H:%M:%S}",
        "tooltip-format": "<big>{:%A, %B %d, %Y}</big>\n{:%H:%M:%S}",
        "on-click": "toggle-format"
    },
    
    // ==================== CPU ====================
    "cpu": {
        "format": "🖥 {usage}%",
        "format-alt": "🖥 {usage}% ({frequency} MHz)",
        "interval": 2,
        "on-click": "toggle-format"
    },
    
    // ==================== Memory ====================
    "memory": {
        "format": "🧠 {}%",
        "format-alt": "🧠 {used}G/{total}G",
        "interval": 5
    },
    
    // ==================== Temperature ====================
    "temperature": {
        "thermal-zone": 0,
        "format": "🌡 {temperatureC}°C",
        "format-critical": "🔥 {temperatureC}°C",
        "critical-threshold": 80,
        "interval": 5
    },
    
    // ==================== Battery ====================
    "battery": {
        "bat": "BAT0",
        "format": "{icon} {capacity}%",
        "format-charging": "⚡ {capacity}%",
        "format-plugged": "🔌 {capacity}%",
        "format-alt": "{icon} {time}",
        "format-icons": ["🔋", "🔋", "🔋", "🔋", "🔋"],
        "threshold": 15,
        "interval": 30
    },
    
    // ==================== Network ====================
    "network": {
        "format": "{icon} {essid}",
        "format-disconnected": "❌ Disconnected",
        "format-alt": "{ipaddr}/{cidr}",
        "interface": "wlan0",
        "interval": 10,
        "tooltip": true
    },
    
    // ==================== PulseAudio ====================
    "pulseaudio": {
        "format": "{icon} {volume}%",
        "format-bluetooth": "{icon} {volume}% 🎧",
        "format-muted": "🔇 Muted",
        "format-source": "🎤 {volume}%",
        "format-source-muted": "🎤 Muted",
        "on-click": "pavucontrol",
        "scroll-step": 5
    },
    
    // ==================== Tray ====================
    "tray": {
        "icon-size": 16,
        "spacing": 4,
        "passive-items": ["nm-applet", "blueman-applet", "keepassxc"]
    }
}
```

### Style: `~/.config/waybar/style.css`

```css
/* ~/.config/waybar/style.css */
/* Catppuccin Mocha theme */

* {
    border: none;
    border-radius: 0;
    font-family: "JetBrains Mono Nerd Font", "Noto Sans", sans-serif;
    font-size: 13px;
    min-height: 0;
}

window#waybar {
    background: rgba(30, 30, 46, 0.95);
    color: #cdd6f4;
    border-bottom: 2px solid #89b4fa;
}

#workspaces {
    padding: 0 8px;
}

#workspaces button {
    padding: 0 8px;
    color: #6c7086;
    background: transparent;
    transition: all 0.2s ease;
}

#workspaces button.active {
    color: #89b4fa;
    background: rgba(137, 180, 250, 0.1);
    border-bottom: 2px solid #89b4fa;
}

#workspaces button.urgent {
    color: #f38ba8;
    background: rgba(243, 139, 168, 0.1);
}

#workspaces button:hover {
    color: #cdd6f4;
    background: rgba(137, 180, 250, 0.2);
}

#window {
    padding: 0 12px;
    color: #bac2de;
}

#clock {
    padding: 0 12px;
    color: #fab387;
    font-weight: bold;
}

#cpu, #memory, #temperature, #battery, #network, #pulseaudio {
    padding: 0 12px;
    color: #a6e3a1;
}

#cpu.critical, #memory.critical, #temperature.critical, #battery.critical {
    color: #f38ba8;
    animation: blink 1s infinite;
}

@keyframes blink {
    0% { color: #f38ba8; }
    50% { color: #1e1e2e; }
    100% { color: #f38ba8; }
}

#tray {
    padding: 0 8px;
}

#tray > .passive {
    -gtk-icon-effect: dim;
}

#tray > .needs-attention {
    -gtk-icon-effect: highlight;
    background: rgba(243, 139, 168, 0.2);
}

tooltip {
    background: #1e1e2e;
    border: 1px solid #313244;
    border-radius: 8px;
    padding: 8px;
}

tooltip label {
    color: #cdd6f4;
}
```

---

## yamiwall Configuration

### Installation

```bash
xbps-install -S yamiwall
```

### Configuration: `~/.config/yamiwall/config.toml`

```toml
# ~/.config/yamiwall/config.toml

[general]
# Wallpaper directory (recursive)
wallpaper_dir = "~/Pictures/wallpapers"

# Interval in seconds (0 = disabled)
interval = 300

# Transition
transition = "fade"
transition_duration = 1.0

# Randomize order
randomize = true

# Follow niri workspace changes
follow_workspace = true

[outputs]
# Per-output configuration (matches niri output names)
"eDP-1" = { scale = "fill", anchor = "center" }
"HDMI-A-1" = { scale = "fill", anchor = "center" }

[daemon]
# Run as daemon
daemonize = true

# PID file
pid_file = "/run/user/1000/yamiwall.pid"

# Log level: error, warn, info, debug, trace
log_level = "info"

[ipc]
# Enable IPC for external control
enabled = true
socket_path = "/run/user/1000/yamiwall.sock"
```

### Usage

```bash
# Start daemon
yamiwall &

# Or as service
mkdir -p ~/.config/systemd/user
cat > ~/.config/systemd/user/yamiwall.service << 'EOF'
[Unit]
Description=yamiwall wallpaper daemon
After=graphical-session.target

[Service]
Type=simple
ExecStart=/usr/bin/yamiwall
Restart=on-failure

[Install]
WantedBy=default.target
EOF
systemctl --user enable --now yamiwall
```

### IPC Commands

```bash
# Next wallpaper
yamiwall-ctl next

# Previous wallpaper
yamiwall-ctl prev

# Random wallpaper
yamiwall-ctl random

# Set specific wallpaper
yamiwall-ctl set ~/Pictures/wallpapers/my-wallpaper.jpg

# Pause/resume rotation
yamiwall-ctl pause
yamiwall-ctl resume

# Get current
yamiwall-ctl get

# List wallpapers
yamiwall-ctl list
```

---

## Theming

### Catppuccin Mocha (Default)

```bash
# Install theme packages
xbps-install -S catppuccin-gtk-theme catppuccin-cursors \
    catppuccin-kvantum-theme catppuccin-qt6ct
```

### GTK Theme

```bash
# ~/.config/gtk-3.0/settings.ini
[Settings]
gtk-theme-name=Catppuccin-Mocha-Standard-Blue-Dark
gtk-icon-theme-name=Papirus-Dark
gtk-font-name=JetBrains Mono Nerd Font 11
gtk-cursor-theme-name=Bibata-Modern-Ice
gtk-cursor-theme-size=24
gtk-application-prefer-dark-theme=1
gtk-enable-animations=1
```

```bash
# ~/.config/gtk-4.0/settings.ini (same as above)
```

### Qt Theme (qt6ct)

```bash
# Configure via qt6ct GUI or:
# ~/.config/qt6ct/qt6ct.conf
[Appearance]
style=kvantum-dark
icon_theme=Papirus-Dark
font="JetBrains Mono Nerd Font,11,-1,5,50,0,0,0,0,0"
standard_dialogs=false

[Interface]
activate_item_on_single_click=1
buttonbox_layout=0
cursor_flash_time=1000
dialog_buttons_have_icons=1
double_click_interval=400
gui_effects=2
keyboard_scheme=2
menus_have_icons=1
message_box_has_icon=1
show_shortcuts_in_context_menus=1
stylesheets=@Invalid()
toolbutton_style=3
underline_shortcut=1
wheel_scroll_lines=3

[Fonts]
fixed="JetBrains Mono Nerd Font,11,-1,5,50,0,0,0,0,0"
general="JetBrains Mono Nerd Font,11,-1,5,50,0,0,0,0,0"
```

```bash
# Kvantum theme
mkdir -p ~/.config/Kvantum
cat > ~/.config/Kvantum/kvantum.kvconfig << 'EOF'
[General]
theme=Catppuccin-Mocha-Blue
EOF
```

### Cursor Theme

```bash
# ~/.icons/default/index.theme
[Icon Theme]
Inherits=Bibata-Modern-Ice
```

```bash
# Or system-wide
xbps-install -S bibata-cursor-theme
echo "XCURSOR_THEME=Bibata-Modern-Ice" >> /etc/environment
echo "XCURSOR_SIZE=24" >> /etc/environment
```

### Font Configuration

```bash
# Install fonts
xbps-install -S noto-fonts noto-fonts-emoji noto-fonts-cjk \
    jetbrains-mono-nerd-fonts \
    fontconfig

# ~/.config/fontconfig/fonts.conf
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
    <!-- Default fonts -->
    <alias>
        <family>sans-serif</family>
        <prefer>
            <family>Noto Sans</family>
            <family>Noto Color Emoji</family>
            <family>Noto Sans CJK JP</family>
        </prefer>
    </alias>
    <alias>
        <family>monospace</family>
        <prefer>
            <family>JetBrains Mono Nerd Font</family>
            <family>Noto Sans Mono CJK JP</family>
        </prefer>
    </alias>
    
    <!-- Emoji -->
    <match target="pattern">
        <test name="family"><string>Noto Color Emoji</string></test>
        <edit name="scalable"><bool>true</bool></edit>
    </match>
    
    <!-- Subpixel rendering -->
    <match target="font">
        <edit name="rgba"><const>rgb</const></edit>
        <edit name="hinting"><bool>true</bool></edit>
        <edit name="hintstyle"><const>hintslight</const></edit>
        <edit name="antialias"><bool>true</bool></edit>
        <edit name="lcdfilter"><const>lcddefault</const></edit>
    </match>
</fontconfig>
```

---

## Applications

### Terminal

```bash
# Foot (lightweight, Wayland-native)
xbps-install -S foot

# ~/.config/foot/foot.ini
[main]
font=JetBrains Mono Nerd Font:size=11
bold-font=JetBrains Mono Nerd Font:size=11:weight=bold
italic-font=JetBrains Mono Nerd Font:size=11:italic=1
bold-italic-font=JetBrains Mono Nerd Font:size=11:weight=bold:italic=1

[colors]
# Catppuccin Mocha
foreground=#cdd6f4
background=#1e1e2e
cursor=#f5e0dc

[colors.regular]
black=#45475a
red=#f38ba8
green=#a6e3a1
yellow=#f9e2af
blue=#89b4fa
magenta=#f5c2e7
cyan=#94e2d5
white=#bac2de

[colors.bright]
black=#585b70
red=#f38ba8
green=#a6e3a1
yellow=#f9e2af
blue=#89b4fa
magenta=#f5c2e7
cyan=#94e2d5
white=#a6adc8
```

### Application Launcher

```bash
# bemenu (Wayland-native dmenu replacement)
xbps-install -S bemenu

# Usage in niri: bind "R" { spawn "bemenu-run" }

# Theme (environment variables)
export BEMENU_OPTS="--fn 'JetBrains Mono Nerd Font 11' \
    --nb '#1e1e2e' --nf '#cdd6f4' \
    --sb '#89b4fa' --sf '#1e1e2e' \
    --hb '#fab387' --hf '#1e1e2e' \
    --bdr '#313244' --line-height 30"
```

### File Manager

```bash
# Thunar (GTK, works on Wayland)
xbps-install -S thunar thunar-volman thunar-archive-plugin \
    gvfs gvfs-mtp gvfs-smb tumbler

# Or Nautilus
xbps-install -S nautilus
```

### Lock Screen

```bash
# swaylock
xbps-install -S swaylock

# ~/.config/swaylock/config
image=~/Pictures/lockscreen.png
show-failed-attempts
font=JetBrains Mono Nerd Font
font-size=24
indicator-radius=100
indicator-thickness=8
effect-blur=7x5
effect-vignette=0.5:0.5
ring-color=89b4fa
key-hl-color=a6e3a1
line-color=00000000
inside-color=1e1e2ecc
text-color=cdd6f4
separator-color=00000000
grace=5
fade-in=0.2
```

### Idle Management

```bash
# swayidle
xbps-install -S swayidle

# Autostart (in niri config or separate service)
swayidle -w \
    timeout 300 'swaylock -f -c 1e1e2e' \
    timeout 600 'wlopm --off "*"' \
    resume 'wlopm --on "*"' \
    before-sleep 'swaylock -f -c 1e1e2e'
```

### Screenshot/Recording

```bash
# grim + slurp (screenshots)
# wf-recorder (screen recording)
xbps-install -S grim slurp wf-recorder

# Screenshots (bound in niri config)
# grim -g "$(slurp)" - | wl-copy          # Region to clipboard
# grim - | wl-copy                        # Full screen to clipboard
# grim -g "$(slurp)" ~/Pictures/ss.png    # Region to file

# Recording
# wf-recorder -g "$(slurp)" -f ~/Videos/rec.mp4  # Region
# wf-recorder -f ~/Videos/rec.mp4                 # Full screen
```

---

## Troubleshooting

| Issue | Solution |
|-------|----------|
| **niri won't start** | Check `niri --help`, verify Wayland session, check `dmesg` for DRM errors |
| **waybar not showing** | Check config syntax with `waybar -c config -s style.css`, check logs |
| **yamiwall not changing wallpaper** | Check wallpaper dir exists, check IPC socket, run in foreground for logs |
| **Fonts missing** | `fc-cache -fv`, verify fontconfig, check `fc-list | grep -i jetbrains` |
| **GTK apps not themed** | Verify `GTK_THEME` env var, check `gtk3-demo`/`gtk4-demo` |
| **Qt apps not themed** | Run `qt6ct`, verify `QT_QPA_PLATFORMTHEME=qt6ct` |
| **Cursor wrong size** | Check `XCURSOR_SIZE`, verify theme in `~/.icons/default/index.theme` |
| **Audio not working** | `wpctl status`, check PipeWire: `systemctl --user status pipewire` |

---

## Quick Reference

### niri Keybindings (Default)
| Key | Action |
|-----|--------|
| Super+Return | Terminal |
| Super+R/D | App launcher |
| Super+Q | Close window |
| Super+F | Fullscreen |
| Super+Shift+F | Toggle float |
| Super+H/J/K/L | Focus left/down/up/right |
| Super+Shift+H/J/K/L | Move window |
| Super+1-0 | Workspace 1-10 |
| Super+Shift+1-0 | Move to workspace |
| Super+Scroll | Prev/Next workspace |
| Super+Print | Screenshot region |
| Super+Shift+R | Reload config |

### Useful Commands
```bash
niri msg workspaces          # List workspaces
niri msg windows             # List windows
niri msg action reload-config
waybar -c ~/.config/waybar/config -s ~/.config/waybar/style.css
yamiwall-ctl next
swaylock -f -c 1e1e2e
grim -g "$(slurp)" - | wl-copy
wf-recorder -g "$(slurp)" -f video.mp4
```

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*