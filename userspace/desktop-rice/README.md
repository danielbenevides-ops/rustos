# yamiwall Rice Configuration

A complete desktop rice for **niri** (Wayland compositor) with glass/transparency effects, inspired by the [yamiwall](https://github.com/yami) animated wallpaper's "espectro" scene.

![Desktop Preview](screenshots/desktop-preview.png)

## Color Palette (from yamiwall)

| Role | Hex | Preview |
|------|-----|---------|
| **Accent (sakura)** | `#d9577c` | ![#d9577c](https://via.placeholder.com/15/d9577c/000000?text=+) |
| **Background** | `#07060c` | ![#07060c](https://via.placeholder.com/15/07060c/000000?text=+) |
| **Surface** | `#0d0b18` | ![#0d0b18](https://via.placeholder.com/15/0d0b18/000000?text=+) |
| **Overlay** | `#161229` | ![#161229](https://via.placeholder.com/15/161229/000000?text=+) |
| **Text** | `#ece6ff` | ![#ece6ff](https://via.placeholder.com/15/ece6ff/000000?text=+) |
| **Subtle** | `#56304f` | ![#56304f](https://via.placeholder.com/15/56304f/000000?text=+) |

## Components

### 1. niri (Wayland Compositor)
- **Glass/blur effects** on windows with rounded corners
- **Animations**: workspace switch, window open/close, overview
- **Gaps & borders**: inner 8px, outer 12px
- **Vim-like keybindings** (Super+H/J/K/L navigation)

### 2. Waybar
- **Glassmorphism panels** with `backdrop-filter: blur(20px)`
- **Custom modules**: workspaces, window title, clock, system stats
- **Audio visualizer** (PipeWire reactive bars)
- **yamiwall color scheme** throughout

### 3. Terminals
| Terminal | Config | Features |
|----------|--------|----------|
| **foot** | `~/.config/foot/foot.ini` | Native Wayland, fast |
| **alacritty** | `~/.config/alacritty/alacritty.toml` | GPU accelerated, blur support |
| **kitty** | `~/.config/kitty/kitty.conf` | Ligatures, tabs, GPU |

All terminals use **Catppuccin Mocha**-inspired theme matching yamiwall palette.

### 4. Application Launchers
| Launcher | Config | Features |
|----------|--------|----------|
| **fuzzel** | `~/.config/fuzzel/fuzzel.ini` | Lightweight, fuzzy search |
| **wofi** | `~/.config/wofi/` | GTK-based, CSS themable |
| **rofi** | `~/.config/rofi/` | Feature-rich, multiple themes |

All with glass/transparent windows and blur backgrounds.

### 5. Notifications
| Daemon | Config | Features |
|--------|--------|----------|
| **mako** | `~/.config/mako/config` | Lightweight, layer-shell |
| **swaync** | `~/.config/swaync/config.json` | Center with widgets (MPRIS, volume, etc.) |

Glass notifications with rounded corners.

### 6. Lock Screen
- **swaylock-effects** with blur background
- **yamiwall-inspired** lock screen image (generated)
- Sakura accent ring indicator

### 7. yamiwall Integration
- **Ported "espectro" scene** to Wayland (Python + Rust)
- **Audio-reactive** spectrogram using PipeWire loopback
- **Layer-shell** wallpaper at BACKGROUND layer
- **Headless mode** for frame generation

## Installation

```bash
# Clone or copy to desired location
cd /h/rustos/userspace/desktop-rice

# Run installer
./install.sh

# Or dry-run first
./install.sh --dry-run
```

### Required Packages

**Arch Linux:**
```bash
sudo pacman -S niri waybar foot alacritty kitty fuzzel wofi rofi \
    mako swaync swaylock-effects grim slurp wl-clipboard \
    brightnessctl pipewire wireplumber pavucontrol playerctl \
    polkit-gnome swayidle imagemagick \
    jetbrains-mono-nerd-font noto-fonts-emoji papirus-icon-theme
```

**Fedora:**
```bash
sudo dnf install niri waybar foot alacritty kitty fuzzel wofi rofi \
    mako swaync swaylock-effects grim slurp wl-clipboard \
    brightnessctl pipewire wireplumber pavucontrol playerctl \
    polkit-gnome swayidle ImageMagick \
    jetbrains-mono-nerd-fonts google-noto-emoji-fonts papirus-icon-theme
```

**NixOS (using Home Manager):**
See `nix/homemanager.nix` (optional flake)

### Build yamiwall-wayland (Rust)

```bash
cd yamiwall_port
cargo build --release
# Binary at target/release/yamiwall-wayland
```

### Build yamiwall-wayland (Python)

```bash
pip install gi numpy pillow
# Run with: python3 yamiwall_wayland.py
```

## Key Bindings (niri)

| Key | Action |
|-----|--------|
| `Super+Return` | Terminal |
| `Super+D` | App launcher (fuzzel) |
| `Super+Shift+D` | App launcher (rofi) |
| `Super+H/J/K/L` | Focus left/down/up/right |
| `Super+Shift+H/J/K/L` | Move window |
| `Super+Ctrl+H/J/K/L` | Resize window |
| `Super+1-0` | Switch workspace |
| `Super+Shift+1-0` | Move window to workspace |
| `Super+Tab` | Next workspace |
| `Super+O` | Overview |
| `Super+F` | Fullscreen |
| `Super+Shift+Q` | Close window |
| `Super+L` | Lock screen |
| `Super+Shift+R` | Reload config |
| `Super+Grave` | Scratchpad |

## Screenshots

> **Note**: Screenshots are placeholders. Run the configuration to see the actual result.

| Component | Preview |
|-----------|---------|
| **Desktop Overview** | ![Desktop](screenshots/desktop-preview.png) |
| **Waybar** | ![Waybar](screenshots/waybar.png) |
| **Terminal (kitty)** | ![Terminal](screenshots/terminal.png) |
| **Launcher (fuzzel)** | ![Fuzzel](screenshots/fuzzel.png) |
| **Notifications (swaync)** | ![Notifications](screenshots/notifications.png) |
| **Lock Screen** | ![Lock](screenshots/lock.png) |
| **yamiwall espectro** | ![Espectro](screenshots/espectro.png) |

## yamiwall espectro Scene

The "espectro" scene is a 3D audio spectrogram point cloud:
- **Horizontal axis**: Frequency (log scale, 30Hz–16kHz)
- **Depth axis**: Time (newest at back, flows toward camera)
- **Height**: Amplitude
- **Audio source**: PipeWire loopback (system audio)
- **Fallback**: Synthetic terrain when no audio

### Running as Wallpaper

```bash
# Start animated wallpaper
yamiwall-wayland

# With options
yamiwall-wayland --scale 3 --fps 30 --width 1920 --height 1080

# Generate frames (headless)
yamiwall-wayland --headless --output-dir ~/frames --frames 300
```

### niri Window Rule for Wallpaper

Add to `~/.config/niri/config.kdl`:

```kdl
window-rule "yamiwall-wayland" {
    layer "background"
    blur false
    opacity 1.0
}
```

## Nix Flake (Optional)

```nix
# flake.nix
{
  description = "yamiwall rice configuration";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    home-manager.url = "github:nix-community/home-manager";
    home-manager.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { self, nixpkgs, home-manager, ... }@inputs: {
    homeConfigurations."user" = home-manager.lib.homeManagerConfiguration {
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      modules = [ ./nix/homemanager.nix ];
    };
  };
}
```

## Credits

- **yamiwall** by [yami](https://github.com/yami) - Original Windows wallpaper with "lago", "espectro", and "anim" scenes
- **niri** - Scrollable-tiling Wayland compositor
- **Catppuccin** - Color palette inspiration
- **smithay-client-toolkit** - Wayland client library for Rust

## License

MIT License - Feel free to use, modify, and share.

---

*Generated with ❤️ using yamiwall's color palette and aesthetic*