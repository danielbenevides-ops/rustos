# RUSTOS Desktop Customization — Video Tutorial Script (12 min)

---

## Metadata
- **Title:** RUSTOS Desktop Customization — niri, Waybar, Themes & More
- **Duration:** 12 minutes
- **Target Audience:** RUSTOS users wanting a personalized Wayland desktop
- **Prerequisites:** RUSTOS installed with desktop profile (niri, waybar, foot, fuzzel)
- **Script Version:** 1.0

---

## Structure Overview
| Segment | Time | Content |
|---------|------|---------|
| 0:00–1:00 | Intro & Config File Locations |
| 1:00–3:00 | niri Configuration (Keybindings, Gaps, Animations) |
| 3:00–5:00 | Waybar Modules & CSS Theming |
| 5:00–6:30 | foot Terminal Configuration |
| 6:30–7:30 | yamiwall Setup (Wallpaper Daemon) |
| 7:30–9:00 | Application Launchers (fuzzel/rofi/wofi) |
| 9:00–11:00 | Theme Switching (Catppuccin, Dracula, Nord) |
| 11:00–12:00 | Dotfiles Management & Sync |

---

## Segment 1: Introduction & Config File Locations (0:00–1:00)

### Narration
> "RUSTOS ships with a curated Wayland desktop: niri compositor, Waybar status bar, foot terminal, fuzzel launcher, and yamiwall for wallpapers. All configuration lives in `~/.config/` — no system-wide edits needed. Let's tour the config tree and then customize each piece."

### Screen Recording Cues
- [ ] Show `~/.config/` directory tree
- [ ] Highlight: `niri/`, `waybar/`, `foot/`, `fuzzel/`, `yamiwall/`
- [ ] Mention `$XDG_CONFIG_HOME` standard
- [ ] Show `niri msg windows` to prove niri running

### Commands to Run
```bash
# Config directory tree
tree ~/.config -L 2

# Verify niri is running
niri msg windows

# Show current config files
ls -la ~/.config/niri/
ls -la ~/.config/waybar/
ls -la ~/.config/foot/
ls -la ~/.config/fuzzel/
ls -la ~/.config/yamiwall/
```

### Expected Output
```
# tree ~/.config -L 2
/home/user/.config
├── foot
│   └── foot.ini
├── fuzzel
│   └── fuzzel.ini
├── niri
│   ├── config.kdl
│   └── themes
│       └── catppuccin.kdl
├── waybar
│   ├── config.jsonc
│   ├── style.css
│   └── modules
│       ├── battery.jsonc
│       ├── clock.jsonc
│       └── ...
└── yamiwall
    └── config.toml
```

### Troubleshooting Tips
- **Config not loading:** Check file extension (`.kdl` for niri, `.jsonc` for waybar, `.ini` for foot/fuzzel)
- **Syntax error:** Run `niri validate` or `waybar --config ~/.config/waybar/config.jsonc --style ~/.config/waybar/style.css` to test
- **Permissions:** Configs must be readable by your user — `chmod 644 ~/.config/*/*`

---

## Segment 2: niri Configuration (1:00–3:00)

### Narration
> "niri uses KDL (a document language like JSON but cleaner). The main file is `~/.config/niri/config.kdl`. We'll cover keybindings, gaps, animations, workspaces, and input settings."

### Screen Recording Cues
- [ ] Open `config.kdl` in editor
- [ ] Show keybindings section — demonstrate Super+Return → terminal
- [ ] Show gaps: `gaps 8` → live preview
- [ ] Show animations: `animate-windows true` → open/close windows
- [ ] Show workspace config: `workspaces 10`
- [ ] Show input: `keyboard-layout "us"`, `tap-to-click true`

### Commands to Run
```bash
# Edit niri config
nvim ~/.config/niri/config.kdl

# Validate config
niri validate

# Reload config (no restart needed)
niri msg action do-screen-transition
# Or: niri msg action reload-config
```

### Expected Output — Key Config Sections
```kdl
// ~/.config/niri/config.kdl

// Keybindings
keybind "Super+Return" { spawn "foot" }
keybind "Super+Q" { close-window }
keybind "Super+Shift+Q" { close-window }
keybind "Super+F" { toggle-fullscreen }
keybind "Super+Shift+F" { toggle-floating }
keybind "Super+Space" { toggle-overview }
keybind "Super+Tab" { focus-workspace-previous }
keybind "Super+1" { focus-workspace 1 }
keybind "Super+2" { focus-workspace 2 }
// ... up to 10
keybind "Super+Shift+1" { move-to-workspace 1 }
keybind "Super+Shift+2" { move-to-workspace 2 }

// Gaps & borders
gaps 8
border-width 2
border-color focused "#cba6f7"    // Catppuccin mauve
border-color unfocused "#313244"  // Catppuccin surface0

// Animations
animate-windows true
animation-duration 150

// Workspaces
workspaces 10
workspace-names ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]

// Input
keyboard-layout "us"
keyboard-options "ctrl:nocaps"
tap-to-click true
natural-scroll false
accel-profile "flat"

// Output (monitor)
output "eDP-1" {
    scale 1.0
    resolution "1920x1080"
    transform "normal"
}
```

### Expected Output — Validation
```
# niri validate
Config OK
```

### Troubleshooting Tips
- **Keybind not working:** Check for conflicts — `niri msg action debug-keybinds` shows all bound keys
- **Gaps not applying:** Restart niri: `niri msg action quit` (logs you out) or reboot
- **Border color wrong:** Use hex with `#` prefix, check `niri msg windows` for focused window ID
- **Monitor not detected:** Run `wlr-randr` to list outputs, match exact name in config

---

## Segment 3: Waybar Modules & CSS Theming (3:00–5:00)

### Narration
> "Waybar is highly modular — each widget is a module. Configuration splits into `config.jsonc` (structure, modules) and `style.css` (appearance). We'll build a custom bar with workspaces, window title, system stats, and a Catppuccin theme."

### Screen Recording Cues
- [ ] Show `config.jsonc` — `modules-left`, `modules-center`, `modules-right`
- [ ] Show module config: `workspaces`, `window`, `cpu`, `memory`, `network`, `battery`, `clock`
- [ ] Show `style.css` — import Catppuccin colors, style each module
- [ ] Live reload: `waybar &` → edit CSS → see instant update

### Commands to Run
```bash
# Edit configs
nvim ~/.config/waybar/config.jsonc
nvim ~/.config/waybar/style.css

# Test config
waybar --config ~/.config/waybar/config.jsonc --style ~/.config/waybar/style.css

# Reload (send SIGUSR2)
pkill -SIGUSR2 waybar
```

### Expected Output — config.jsonc
```jsonc
// ~/.config/waybar/config.jsonc
{
    "layer": "top",
    "position": "top",
    "height": 32,
    "modules-left": ["niri/workspaces", "window"],
    "modules-center": [],
    "modules-right": ["cpu", "memory", "network", "battery", "clock", "tray"],

    "niri/workspaces": {
        "format": "{name}",
        "format-icons": {
            "1": "1", "2": "2", "3": "3", "4": "4", "5": "5",
            "6": "6", "7": "7", "8": "8", "9": "9", "10": "10"
        },
        "on-click": "focus-workspace",
        "on-scroll-up": "focus-workspace-previous",
        "on-scroll-down": "focus-workspace-next"
    },

    "window": {
        "format": "{}",
        "max-length": 50,
        "tooltip": true
    },

    "cpu": {
        "format": "🖥 {usage}%",
        "interval": 2
    },

    "memory": {
        "format": "💾 {}%",
        "interval": 5
    },

    "network": {
        "interface": "wlan0",
        "format-wifi": "📶 {essid} ({signalStrength}%)",
        "format-ethernet": "🌐 {ipaddr}",
        "format-disconnected": "❌ Offline"
    },

    "battery": {
        "bat": "BAT0",
        "format": "🔋 {capacity}% {icon}",
        "format-charging": "⚡ {capacity}%",
        "format-full": "✅ Full",
        "threshold": 15
    },

    "clock": {
        "format": "🕐 {:%H:%M}",
        "format-alt": "📅 {:%Y-%m-%d}",
        "tooltip-format": "🕐 {:%A, %B %d, %H:%M:%S}",
        "interval": 1
    },

    "tray": {
        "icon-size": 16,
        "spacing": 4
    }
}
```

### Expected Output — style.css (Catppuccin Mocha)
```css
/* ~/.config/waybar/style.css */
/* Catppuccin Mocha palette */
@define-color rosewater #f5e0dc;
@define-color flamingo #f2cdcd;
@define-color pink #f5c2e7;
@define-color mauve #cba6f7;
@define-color red #f38ba8;
@define-color maroon #eba0ac;
@define-color peach #fab387;
@define-color yellow #f9e2af;
@define-color green #a6e3a1;
@define-color teal #94e2d5;
@define-color sky #89dceb;
@define-color sapphire #74c7ec;
@define-color blue #89b4fa;
@define-color lavender #b4befe;
@define-color text #cdd6f4;
@define-color subtext1 #bac2de;
@define-color subtext0 #a6adc8;
@define-color overlay2 #9399b2;
@define-color overlay1 #7f849c;
@define-color overlay0 #6c7086;
@define-color surface2 #585b70;
@define-color surface1 #45475a;
@define-color surface0 #313244;
@define-color base #1e1e2e;
@define-color mantle #181825;
@define-color crust #11111b;

* {
    font-family: "JetBrains Mono Nerd Font", "Noto Sans";
    font-size: 13px;
    color: @text;
    background-color: @base;
    border: none;
    border-radius: 0;
}

window#waybar {
    background-color: @base;
    border-bottom: 2px solid @surface0;
}

#workspaces {
    background-color: @mantle;
    margin: 4px 8px;
    padding: 0 8px;
    border-radius: 8px;
}

#workspaces button {
    color: @overlay0;
    padding: 0 8px;
    transition: all 0.2s;
}

#workspaces button.focused {
    color: @mauve;
    background-color: @surface0;
    font-weight: bold;
}

#workspaces button.urgent {
    color: @red;
}

#window {
    margin: 4px 8px;
    padding: 0 12px;
    background-color: @mantle;
    border-radius: 8px;
}

#cpu, #memory, #network, #battery, #clock {
    margin: 4px 4px;
    padding: 0 12px;
    background-color: @mantle;
    border-radius: 8px;
}

#cpu { color: @peach; }
#memory { color: @green; }
#network { color: @blue; }
#battery { color: @yellow; }
#clock { color: @lavender; }

#tray {
    margin: 4px 8px 4px 4px;
    padding: 0 8px;
    background-color: @mantle;
    border-radius: 8px;
}

#tray > .needs-attention {
    background-color: @red;
}
```

### Troubleshooting Tips
- **Waybar not starting:** Run `waybar` in terminal to see errors — usually JSONC syntax or missing module
- **Module not showing:** Check module name matches exactly (e.g., `niri/workspaces` not `workspaces`)
- **Icons not rendering:** Install Nerd Font: `sudo xbps-install nerd-fonts-jetbrains-mono`
- **CSS not applying:** `pkill -SIGUSR2 waybar` or restart waybar
- **High CPU:** Reduce `interval` on polling modules (cpu, memory, network)

---

## Segment 4: foot Terminal Configuration (5:00–6:30)

### Narration
> "foot is a fast, lightweight Wayland terminal. Config is INI-style at `~/.config/foot/foot.ini`. We'll set font, colors (Catppuccin), scrollback, keybindings, and shell integration."

### Screen Recording Cues
- [ ] Open `foot.ini`
- [ ] Show font: `font=JetBrainsMono Nerd Font:size=11`
- [ ] Show colors section — paste Catppuccin palette
- [ ] Show scrollback: `scrollback-lines=10000`
- [ ] Show keybindings: `bind=ctrl+shift+c=copy`, `bind=ctrl+shift+v=paste`
- [ ] Show `shell=/bin/zsh` or `fish`
- [ ] Launch foot, demonstrate ligatures, colors

### Commands to Run
```bash
nvim ~/.config/foot/foot.ini

# Test config
foot --check-config

# Launch foot
foot
```

### Expected Output — foot.ini
```ini
# ~/.config/foot/foot.ini

[main]
font=JetBrainsMono Nerd Font:size=11:antialias=true:autohint=true
bold-font=JetBrainsMono Nerd Font:size=11:weight=bold:antialias=true:autohint=true
italic-font=JetBrainsMono Nerd Font:size=11:slant=italic:antialias=true:autohint=true

# Catppuccin Mocha colors
[colors]
foreground=cdd6f4
background=1e1e2e
cursor=cdd6f4
cursor-text=1e1e2e

# Normal colors
black=181825
red=f38ba8
green=a6e3a1
yellow=f9e2af
blue=89b4fa
magenta=f5c2e7
cyan=94e2d5
white=bac2de

# Bright colors
bright-black=585b70
bright-red=f38ba8
bright-green=a6e3a1
bright-yellow=f9e2af
bright-blue=89b4fa
bright-magenta=f5c2e7
bright-cyan=94e2d5
bright-white=a6adc8

# Dim colors
dim-black=11111b
dim-red=eba0ac
dim-green=a6e3a1
dim-yellow=f9e2af
dim-blue=89b4fa
dim-magenta=f5c2e7
dim-cyan=94e2d5
dim-white=7f849c

# Selection
selection-foreground=1e1e2e
selection-background=f5e0dc

# Scrollback
scrollback-lines=10000
scrollback-lines-multiplier=2.0

# Shell
shell=/bin/zsh
login-shell=true

# Keybindings
[bindings]
# Copy/paste
ctrl+shift+c=copy
ctrl+shift+v=paste
# New tab/window
ctrl+shift+t=spawn_new_terminal
ctrl+shift+n=spawn_new_window
# Zoom
ctrl+plus=increase-font-size
ctrl+minus=decrease-font-size
ctrl+0=reset-font-size
# Search
ctrl+shift+f=search
# Scroll
ctrl+shift+up=scroll_up_page
ctrl+shift+down=scroll_down_page
```

### Troubleshooting Tips
- **Font not found:** Install `nerd-fonts-jetbrains-mono` package
- **Ligatures not working:** Ensure font supports them (JetBrains Mono does), check `font=` line
- **Colors wrong:** Verify `foot --check-config` — no errors means syntax OK
- **Shell not changing:** Use full path `/bin/zsh`, ensure zsh installed: `xbps-install zsh`
- **Performance:** Reduce `scrollback-lines` if memory constrained

---

## Segment 5: yamiwall Setup (6:30–7:30)

### Narration
> "yamiwall is a Wayland-native wallpaper daemon with slideshow, blur, and color extraction. Config at `~/.config/yamiwall/config.toml`. We'll set a directory, enable blur, and hook into niri for workspace-specific walls."

### Screen Recording Cues
- [ ] Show config.toml
- [ ] Set `path = "~/Pictures/wallpapers"`
- [ ] Enable `blur = true`, `blur-radius = 20`
- [ ] Set `interval = 300` (5 min slideshow)
- [ ] Show `yamiwall --daemon` start
- [ ] Demo: `niri msg action do-screen-transition` triggers wallpaper change

### Commands to Run
```bash
mkdir -p ~/Pictures/wallpapers
# Add some images there...

nvim ~/.config/yamiwall/config.toml

# Test
yamiwall --once

# Run as daemon (add to niri autostart)
yamiwall --daemon
```

### Expected Output — config.toml
```toml
# ~/.config/yamiwall/config.toml

[general]
path = "~/Pictures/wallpapers"
recursive = true
interval = 300          # seconds between changes (0 = disabled)
shuffle = true
follow-symlinks = true

[output."eDP-1"]
# Per-output config (matches niri output name)
mode = "fill"           # fill, fit, stretch, center, tile
anchor = "center"
blur = true
blur-radius = 20
blur-passes = 3
color-extraction = true # extract colors for Waybar, etc.

[daemon]
enabled = true
ipc = true              # allow yamiwall-msg control
```

### Troubleshooting Tips
- **Wallpaper not changing:** Check `path` exists and has images (`ls ~/Pictures/wallpapers`)
- **Blur not working:** Requires wlroots with blur support — RUSTOS includes it
- **High CPU:** Reduce `blur-radius` and `blur-passes`, increase `interval`
- **Multiple monitors:** Add `[output."HDMI-A-1"]` sections for each
- **Colors not extracting:** Ensure `color-extraction = true`, check `yamiwall-msg get-colors`

---

## Segment 6: Application Launchers (7:30–9:00)

### Narration
> "RUSTOS includes fuzzel (default), plus rofi and wofi in repos. fuzzel is minimal, rofi is feature-rich, wofi is GTK-based. We'll configure fuzzel as primary and show rofi as alternative."

### Screen Recording Cues
- [ ] Show `fuzzel.ini` — font, colors, prompt, keybindings
- [ ] Demo: Super+Space → fuzzel opens → type "fire" → Firefox launches
- [ ] Show rofi config: `~/.config/rofi/config.rasi`
- [ ] Show wofi config: `~/.config/wofi/config`, `style.css`
- [ ] Switch default in niri: `keybind "Super+Space" { spawn "fuzzel" }`

### Commands to Run
```bash
# fuzzel config
nvim ~/.config/fuzzel/fuzzel.ini

# rofi config
mkdir -p ~/.config/rofi
nvim ~/.config/rofi/config.rasi

# wofi config
mkdir -p ~/.config/wofi
nvim ~/.config/wofi/config
nvim ~/.config/wofi/style.css

# Test launchers
fuzzel
rofi -show drun
wofi --show drun
```

### Expected Output — fuzzel.ini
```ini
# ~/.config/fuzzel/fuzzel.ini

[main]
font=JetBrainsMono Nerd Font:size=11
prompt="❯ "
width=50
lines=10
anchor=top-left
margin=8,8
padding=12,8
layer=overlay
dmenu=false
fuzzy=true
case-insensitive=true
match-fields=name,generic,exec,comment

[colors]
background=1e1e2eee
text=cdd6f4
match=89b4fa
selection=313244
selection-text=cdd6f4
input=181825
input-text=cdd6f4
border=585b70

[keybindings]
# Default: Esc=close, Enter=select, Tab=complete
close=Escape
select=Return
complete=Tab
```

### Expected Output — rofi config.rasi (Catppuccin)
```rasi
/* ~/.config/rofi/config.rasi */
configuration {
    modi: "drun,run,window";
    show-icons: true;
    icon-theme: "Papirus-Dark";
    font: "JetBrains Mono Nerd Font 11";
    theme: "catppuccin";
}

@theme "catppuccin-mocha.rasi"

/* Catppuccin Mocha theme for rofi */
* {
    background: #1e1e2e;
    foreground: #cdd6f4;
    selected: #313244;
    active: #cba6f7;
    urgent: #f38ba8;
}

window {
    border: 2px;
    border-color: #cba6f7;
    border-radius: 12px;
    padding: 16px;
}

listview {
    lines: 10;
    columns: 1;
    spacing: 8px;
}

element {
    padding: 8px 12px;
    border-radius: 8px;
}

element selected {
    background: #313244;
}

element-icon {
    size: 24px;
    margin-right: 12px;
}

entry {
    placeholder: "Search applications...";
    placeholder-color: #6c7086;
    border-radius: 8px;
    padding: 8px 12px;
}
```

### Troubleshooting Tips
- **fuzzel not showing apps:** Ensure `.desktop` files in `/usr/share/applications/` or `~/.local/share/applications/`
- **rofi theme not loading:** Check `@theme` path — use absolute or install theme package
- **wofi GTK errors:** Install `gtk3` and `librsvg` packages
- **Keybind not launching:** Verify niri config has correct spawn command

---

## Segment 7: Theme Switching (9:00–11:00)

### Narration
> "RUSTOS supports theme switching across all components. We'll use a theme switcher script that applies Catppuccin, Dracula, or Nord to niri, Waybar, foot, fuzzel, and yamiwall simultaneously. Themes live in `~/.config/themes/`."

### Screen Recording Cues
- [ ] Show theme directory structure
- [ ] Show `theme-switch.sh` script
- [ ] Run `./theme-switch.sh catppuccin` → live demo
- [ ] Run `./theme-switch.sh dracula` → live demo
- [ ] Run `./theme-switch.sh nord` → live demo
- [ ] Show integration with yamiwall color extraction

### Commands to Run
```bash
mkdir -p ~/.config/themes
# Create theme files...

nvim ~/.config/themes/catppuccin.kdl
nvim ~/.config/themes/dracula.kdl
nvim ~/.config/themes/nord.kdl

nvim ~/theme-switch.sh
chmod +x ~/theme-switch.sh

# Test
~/theme-switch.sh catppuccin
~/theme-switch.sh dracula
~/theme-switch.sh nord
```

### Expected Output — theme-switch.sh
```bash
#!/bin/bash
# ~/theme-switch.sh — Apply theme across all RUSTOS desktop components
# Usage: theme-switch.sh <catppuccin|dracula|nord>

set -euo pipefail

THEME="${1:-catppuccin}"
CONFIG_DIR="$HOME/.config"
THEMES_DIR="$CONFIG_DIR/themes"

# Theme color palettes (abbreviated — full in theme files)
declare -A THEMES=(
    [catppuccin]="catppuccin"
    [dracula]="dracula"
    [nord]="nord"
)

if [[ ! "${THEMES[$THEME]+isset}" ]]; then
    echo "Unknown theme: $THEME"
    echo "Available: ${!THEMES[@]}"
    exit 1
fi

echo "Applying $THEME theme..."

# 1. niri — symlink theme file
ln -sf "$THEMES_DIR/$THEME.kdl" "$CONFIG_DIR/niri/theme.kdl"
niri msg action reload-config

# 2. Waybar — symlink CSS
ln -sf "$THEMES_DIR/waybar-$THEME.css" "$CONFIG_DIR/waybar/colors.css"
pkill -SIGUSR2 waybar

# 3. foot — symlink ini fragment
ln -sf "$THEMES_DIR/foot-$THEME.ini" "$CONFIG_DIR/foot/colors.ini"
# foot picks up on new window; notify user
notify-send "Theme Switch" "Opened foot windows need restart for new colors"

# 4. fuzzel — symlink ini fragment
ln -sf "$THEMES_DIR/fuzzel-$THEME.ini" "$CONFIG_DIR/fuzzel/colors.ini"

# 5. yamiwall — regenerate with extracted colors (optional)
if command -v yamiwall-msg &> /dev/null; then
    yamiwall-msg reload
fi

echo "Theme $THEME applied!"
echo "Note: Restart foot terminals for full color change."
```

### Expected Output — Theme KDL (niri)
```kdl
// ~/.config/themes/catppuccin.kdl
// Include in config.kdl: include "theme.kdl"

border-color focused "#cba6f7"
border-color unfocused "#313244"
gaps 8
```

```kdl
// ~/.config/themes/dracula.kdl
border-color focused "#bd93f9"
border-color unfocused "#44475a"
gaps 8
```

```kdl
// ~/.config/themes/nord.kdl
border-color focused "#88c0d0"
border-color unfocused "#3b4252"
gaps 8
```

### Expected Output — Waybar CSS Fragments
```css
/* ~/.config/themes/waybar-catppuccin.css */
@define-color accent #cba6f7;
@define-color accent-bg #313244;
@define-color warning #f9e2af;
@define-color error #f38ba8;
@define-color success #a6e3a1;
```

```css
/* ~/.config/themes/waybar-dracula.css */
@define-color accent #bd93f9;
@define-color accent-bg #44475a;
@define-color warning #f1fa8c;
@define-color error #ff5555;
@define-color success #50fa7b;
```

```css
/* ~/.config/themes/waybar-nord.css */
@define-color accent #88c0d0;
@define-color accent-bg #3b4252;
@define-color warning #ebcb8b;
@define-color error #bf616a;
@define-color success #a3be8c;
```

### Troubleshooting Tips
- **Theme not applying:** Check symlinks with `ls -l ~/.config/niri/theme.kdl`
- **Waybar colors wrong:** Ensure `@import "colors.css";` in main `style.css`
- **foot colors not updating:** foot only reads config on startup — open new window
- **yamiwall colors:** Run `yamiwall-msg get-colors` to see extracted palette

---

## Segment 8: Dotfiles Management & Sync (11:00–12:00)

### Narration
> "Now you have a beautiful custom desktop. Let's make it portable with a dotfiles repository. We'll use `stow` for symlink management and git for version control — sync across machines in seconds."

### Screen Recording Cues
- [ ] Show `~/dotfiles/` structure
- [ ] Show `stow` command: `stow -t ~ niri waybar foot fuzzel yamiwall`
- [ ] Show git commit/push
- [ ] Show restore on new machine: `git clone ... && cd dotfiles && stow -t ~ *`

### Commands to Run
```bash
# Install stow
sudo xbps-install stow

# Create dotfiles repo
mkdir -p ~/dotfiles
cd ~/dotfiles

# Move configs (or symlink from existing)
mv ~/.config/niri .
mv ~/.config/waybar .
mv ~/.config/foot .
mv ~/.config/fuzzel .
mv ~/.config/yamiwall .

# Stow them
stow -t ~ niri waybar foot fuzzel yamiwall

# Git init
git init
git add .
git commit -m "Initial RUSTOS dotfiles"
git remote add origin https://github.com/user/dotfiles.git
git push -u origin main

# On new machine:
# git clone https://github.com/user/dotfiles.git ~/dotfiles
# cd ~/dotfiles && stow -t ~ *
```

### Expected Output
```
# stow -t ~ niri waybar foot fuzzel yamiwall
# (no output = success)

# ls -l ~/.config/niri
lrwxrwxrwx 1 user user 28 Jan 15 14:30 /home/user/.config/niri -> ../dotfiles/niri
```

### Troubleshooting Tips
- **Stow conflicts:** `stow -t ~ --adopt niri` to adopt existing files into repo
- **Broken symlinks:** `stow -t ~ -D niri` to unstow, then re-stow
- **Private configs:** Use `.gitignore` for machine-specific files (e.g., `waybar/modules/network.jsonc`)
- **Secrets:** Never commit secrets — use `sops` or `age` for encrypted files

---

## Post-Video Resources

### Links to Show in Description
- niri Config Reference: https://github.com/YaLTeR/niri/blob/main/docs/config.md
- Waybar Module Docs: https://github.com/Alexays/Waybar/wiki/Module-Reference
- foot INI Reference: https://codeberg.org/dnkl/foot/src/branch/master/doc/foot.ini.5.scd
- fuzzel Config: https://codeberg.org/dnkl/fuzzel/src/branch/master/fuzzel.ini.5.scd
- yamiwall: https://github.com/MaxVerevkin/yamiwall
- Catppuccin Palette: https://github.com/catppuccin/catppuccin
- Dracula Theme: https://draculatheme.com
- Nord Theme: https://www.nordtheme.com
- Dotfiles with stow: https://www.gnu.org/software/stow/manual/stow.html

### Theme Pack Download
- RUSTOS Theme Pack: https://github.com/rustos/theme-pack (pre-made configs for all 3 themes)

### Common Issues FAQ
1. **"niri config validation failed"** — Run `niri validate` for exact line number
2. **Waybar modules missing** — Check module name spelling, ensure required packages installed (`networkmanager`, `upower`)
3. **foot font fallback** — Add multiple fonts: `font=JetBrainsMono:11, Noto Color Emoji:11`
4. **fuzzel no icons** — Install `hicolor-icon-theme` and `adwaita-icon-theme`
5. **Theme switch incomplete** — Some apps (VS Code, Firefox) need separate theme settings

---

## Production Notes
- **B-roll:** Split-screen before/after theme switch
- **Graphics:** Color palette cards for each theme
- **Callouts:** "💡 Pro tip: Use `niri msg action reload-config` for instant niri updates"
- **Chapters:** YouTube timestamps per component
- **Thumbnail:** "Customize Your RUSTOS Desktop" + split screens of 3 themes