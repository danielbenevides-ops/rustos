# NulaOS desktop-rice

A complete, production-ready desktop environment configuration for **nulaos** featuring glassmorphism aesthetics, vim-style keybindings, and multi-theme support (Catppuccin, Dracula, Nord).

## ✨ Features

### 🎨 Visual Design
- **Glassmorphism/Blur effects** across all components
- **Catppuccin Mocha** as default theme (with Latte, Frappe, Macchiato variants)
- **Dracula** and **Nord** alternative themes
- Consistent theming across all applications
- Smooth animations and transitions

### ⌨️ Vim-Style Keybindings
- System-wide vim navigation (h/j/k/l)
- Modal editing in terminal, editors, and launchers
- Consistent muscle memory across tools

### 🚀 Component Suite

| Component | Technology | Features |
|-----------|------------|----------|
| **Compositor** | niri | Scrollable tiling, animations, glass effects |
| **Status Bar** | waybar | Glassmorphism CSS, audio visualizer, workspace indicators |
| **Terminal** | foot / alacritty / kitty / ghostty / wezterm | Ligatures, GPU acceleration, Catppuccin themes |
| **Launchers** | fuzzel / wofi / rofi | Fuzzy search, glassmorphism, drun/run/window modes |
| **Notifications** | mako / swaync | Glassmorphism, grouping, actions |
| **Lock Screen** | swaylock-effects | Blur, clock, ring indicator, themes |
| **File Managers** | thunar / yazi / nnn | Custom actions, previews, vim keys |
| **Editors** | neovim / helix / vscode / lapce | LSP, treesitter, themes, vim modes |
| **System Monitors** | btop / bottom / zenith | Graphs, process tree, GPU/container monitoring |
| **Audio Visualizer** | yamiwall (port) | PipeWire/Wayland native, wallpaper mode |

### 🔧 Theme Switcher
Instantly switch between all themes with a single command:
```bash
theme-switcher catppuccin-mocha
theme-switcher dracula
theme-switcher nord
```

### 📦 Deployment
- **mkiso overlay system** ready
- **systemd user services** for all daemons
- **/etc/skel** integration for new users
- Automated deployment script

## 📁 Directory Structure

```
desktop-rice/
├── .config/
│   ├── niri/              # Compositor config
│   ├── waybar/            # Status bar (config + CSS + scripts)
│   ├── foot/              # Terminal config
│   ├── alacritty/         # Terminal config
│   ├── kitty/             # Terminal config
│   ├── ghostty/           # Terminal config
│   ├── wezterm/           # Terminal config
│   ├── fuzzel/            # Launcher config
│   ├── wofi/              # Launcher config + CSS
│   ├── rofi/              # Launcher config (RASI)
│   ├── mako/              # Notification daemon
│   ├── swaync/            # Notification center
│   ├── swaylock/          # Lock screen
│   ├── yazi/              # File manager
│   ├── nnn/               # File manager
│   ├── thunar/            # Custom actions
│   ├── btop/              # System monitor
│   ├── bottom/            # System monitor
│   ├── zenith/            # System monitor
│   ├── nvim/              # Neovim config (Lazy.nvim)
│   ├── helix/             # Helix config
│   ├── vscode/            # VSCode settings
│   ├── lapce/             # Lapce config
│   ├── gtk-3.0/           # GTK3 theme
│   ├── gtk-4.0/           # GTK4 theme
│   ├── fontconfig/        # Font configuration
│   ├── environment.d/     # Systemd environment
│   └── systemd/user/      # User services
├── themes/
│   ├── catppuccin/        # All 4 variants
│   ├── dracula/
│   └── nord/
├── scripts/
│   ├── theme-switcher.sh  # Main theme switcher
│   ├── deploy-overlay.sh  # mkiso deployment
│   └── yamiwall           # Audio visualizer
├── overlay/
│   ├── etc/               # System overlay (/etc/skel, services)
│   └── usr/               # User overlay (themes, binaries)
└── README.md
```

## 🚀 Quick Start

### 1. Install Dependencies

```bash
# Arch-based
sudo pacman -S niri waybar foot alacritty kitty ghostty wezterm \
    fuzzel wofi rofi mako swaync swaylock-effects \
    thunar yazi nnn btop bottom zenith \
    neovim helix code lapce \
    pipewire wireplumber pw-dump cava \
    grim slurp wl-clipboard \
    brightnessctl playerctl \
    imagemagick ffmpeg \
    jq bc

# Fonts
sudo pacman -S ttf-jetbrains-mono-nerd ttf-symbols-nerd ttf-twemoji \
    noto-fonts noto-fonts-emoji \
    bibata-cursor-theme
```

### 2. Deploy Configuration

```bash
# For current user
cp -r .config/* ~/.config/
cp -r scripts/* ~/.local/bin/
chmod +x ~/.local/bin/*

# For system-wide (mkiso overlay)
sudo ./scripts/deploy-overlay.sh /path/to/iso/overlay
```

### Nula Light: ultra-light classic taskbar

The optional `profiles/nula-light` profile leaves the existing desktop/dev rice
unchanged. It provides three persistent niri workspaces, vim-like keys, and a
36px bottom Waybar with a Start button/menu, three pinned launchers, native
window task buttons/titles, tray, and clock. Animations, blur, shadows,
yamiwall, and polling-based bar modules are disabled or omitted.

It uses only components already referenced by this rice: niri, Waybar, foot,
fuzzel, mako, and the existing thunar/firefox launchers. Nothing is built or
installed by the profile itself.

The installer only stages an ISO-style overlay in a deliberately marked
fixture; it never targets the live host:

```bash
fixture="$(mktemp -d)"
touch "$fixture/.nula-light-fixture-root"
./profiles/nula-light/install.sh --root "$fixture" --dry-run
./profiles/nula-light/install.sh --root "$fixture"
# Staged user config: $fixture/etc/skel/.config
./tests/test-nula-light.sh
rm -rf "$fixture"
```

For ISO integration, use `profiles/nula-light/overlay/etc/skel/.config` as the
source for an mkiso `/etc/skel/.config` overlay. `Super+D` opens the Start menu,
`Super+Return` opens foot, and `Super+1` through `Super+3` select workspaces.

### 3. Enable Services

```bash
systemctl --user enable waybar mako swaync niri yamiwall
systemctl --user start waybar mako swaync niri
```

### 4. Set Theme

```bash
theme-switcher catppuccin-mocha  # Default
# theme-switcher catppuccin-latte
# theme-switcher dracula
# theme-switcher nord
```

## ⌨️ Keybindings Cheatsheet

### niri (Compositor)
| Key | Action |
|-----|--------|
| `Super + h/j/k/l` | Focus left/down/up/right |
| `Super + Shift + h/j/k/l` | Move window |
| `Super + Ctrl + h/j/k/l` | Resize window |
| `Super + 1-0` | Switch workspace |
| `Super + Shift + 1-0` | Move to workspace |
| `Super + Space` | Toggle layout |
| `Super + d` | Launch fuzzel |
| `Super + e` | Open thunar |
| `Super + Return` | Open terminal |
| `Super + q` | Close window |
| `Super + f` | Fullscreen |
| `Super + Shift + r` | Reload config |

### waybar
| Click | Action |
|-------|--------|
| Workspace | Switch |
| Clock | Toggle format |
| Audio | Open pavucontrol |
| Network | Open nm-connection-editor |
| Battery | Toggle format |
| Power | Open wlogout |

### Terminal (all)
| Key | Action |
|-----|--------|
| `Ctrl+Shift+C/V` | Copy/Paste |
| `Ctrl+Plus/Minus` | Font size |
| `Ctrl+Shift+T` | New tab |
| `Ctrl+Shift+W` | Close tab |
| `F11` | Fullscreen |

### Launchers
| Key | Action |
|-----|--------|
| `Ctrl+N/P` | Next/Previous |
| `Ctrl+J/K` | Next/Previous |
| `Enter` | Execute |
| `Ctrl+Enter` | Execute in terminal |
| `Escape` | Close |

## 🎨 Theming

### Catppuccin Variants
```bash
theme-switcher catppuccin-mocha    # Dark (default)
theme-switcher catppuccin-macchiato # Dark, warmer
theme-switcher catppuccin-frappe    # Dark, cooler
theme-switcher catppuccin-latte     # Light
```

### Other Themes
```bash
theme-switcher dracula
theme-switcher nord
```

### Per-Component Theme Override
Each component can be themed independently:
```bash
theme-switcher --only waybar dracula
theme-switcher --only nvim nord
```

## 🔊 Audio Visualizer (yamiwall)

The included `yamiwall` port provides a Wayland-native audio visualizer using PipeWire:

```bash
# Run as wallpaper
yamiwall &

# JSON output for waybar
yamiwall --output-format=json

# Cava-compatible output
yamiwall --output-format=cava
```

Features:
- **PipeWire native** (no PulseAudio dependency)
- **Multiple output formats** (raw, JSON, cava)
- **Configurable bars, colors, physics**
- **Systemd service** for auto-start
- **Low resource usage** (~10MB RAM, <5% CPU)

## 📦 mkiso Integration

Add to your nulaos profile:

```lua
-- profiles/nulaos-desktop.lua
overlay_dirs = {
    "userspace/desktop-rice/overlay"
}

packages = {
    -- Core
    "niri", "waybar", "foot", "alacritty", "kitty",
    "fuzzel", "wofi", "rofi", "mako", "swaync", "swaylock-effects",
    "thunar", "yazi", "nnn", "btop", "bottom", "zenith",
    "neovim", "helix", "code", "lapce",
    -- Dependencies
    "pipewire", "wireplumber", "cava", "pw-dump",
    "grim", "slurp", "wl-clipboard", "brightnessctl", "playerctl",
    "imagemagick", "ffmpeg", "jq", "bc",
    -- Fonts
    "ttf-jetbrains-mono-nerd", "ttf-symbols-nerd", "noto-fonts-emoji",
    "bibata-cursor-theme",
}
```

Then build:
```bash
mkiso build nulaos-desktop
```

## 🛠️ Customization

### Adding New Themes
1. Create theme JSON in `themes/<name>/<variant>.json`
2. Add color definitions following Catppuccin format
3. Run `theme-switcher --list` to verify

### Modifying Keybindings
Edit the respective config files:
- niri: `.config/niri/config.kdl`
- waybar: `.config/waybar/config.jsonc`
- Terminals: `.config/<term>/config*`
- Launchers: `.config/<launcher>/config*`

### Custom Audio Visualizer
Modify `scripts/yamiwall`:
- Adjust `BARS`, `FRAMERATE`, `SENSITIVITY`
- Change `BAR_COLORS` array
- Add new output formats

## 🐛 Troubleshooting

### Waybar not showing
```bash
# Check logs
journalctl --user -u waybar -f

# Test config
waybar -c ~/.config/waybar/config.jsonc -s ~/.config/waybar/style.css
```

### Audio visualizer not working
```bash
# Check PipeWire
pw-dump | jq '.[] | select(.info.props."media.class"=="Audio/Source")'

# Test cava
cava -p ~/.config/cava/config
```

### Theme not applying
```bash
# Force reload
theme-switcher --dry-run catppuccin-mocha
pkill -SIGUSR2 waybar
makoctl reload
swaync-client -R
```

### Niri not starting
```bash
# Check seatd
systemctl status seatd

# Check log
journalctl --user -u niri -f
```

## 📚 Resources

- [niri Documentation](https://github.com/YaLTeR/niri)
- [waybar Configuration](https://github.com/Alexays/Waybar/wiki/Configuration)
- [Catppuccin Theme](https://github.com/catppuccin/catppuccin)
- [PipeWire Documentation](https://pipewire.org/docs/)
- [mkiso Tool](https://github.com/rustos/mkiso)

## 🤝 Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Test with `theme-switcher --dry-run`
5. Submit a pull request

## 📄 License

MIT License - See LICENSE file for details.

---

**Built with ❤️ for nulaos** - A modern, secure, and beautiful desktop experience.