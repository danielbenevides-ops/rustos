# RUSTOS Desktop Environment Integration

This directory contains scripts and configurations for integrating the RUSTOS desktop environment into the ISO build system.

## Components

### 1. `setup-desktop.sh` - Main Setup Script
Runs during ISO build (in chroot) to configure:
- **Desktop configs** → `/etc/skel/.config/` (niri, waybar, foot, fuzzel, wofi, swaylock, etc.)
- **User creation** → `rustos` user with groups: `wheel, video, audio, seat, input, render, kvm`
- **seatd** → Seat management for Wayland
- **PipeWire/WirePlumber** → Audio server configuration
- **Theme switcher** → Catppuccin/Dracula/Nord with mkiso overlay
- **QEMU test script** → `/usr/local/bin/rustos-qemu-test`

### 2. `mkiso-overlay-desktop.sh` - mkiso Overlay Hook
Called by mkiso during ISO build to install desktop environment into the target rootfs.

### 3. `rustos-theme-switcher` - Theme Switcher
Installed to `/usr/local/bin/rustos-theme-switcher`. Switches between:
- `catppuccin-mocha` (default)
- `dracula`
- `nord`

Applies theme to: foot, alacritty, kitty, fuzzel, wofi, swaylock, GTK, Qt, waybar.

### 4. `rustos-qemu-test` - QEMU Test Script
Installed to `/usr/local/bin/rustos-qemu-test`. Tests ISO with various GPU modes:
- `virtio-gpu` (default) - VirGL 3D acceleration
- `virtio-gpu-native` - Native contexts
- `host-passthrough` - VFIO GPU passthrough
- `none` - Headless

### 5. `generate-wallpaper.py` - Wallpaper Generator
Generates yamiwall-style animated wallpapers for all themes.

### 6. `systemd-user/` - User Session Services
Systemd user units for desktop components:
- `graphical-session.target` - Main session target
- `niri.service` - Wayland compositor
- `waybar.service` - Status bar
- `swaylock.service` - Screen locker
- `swayidle.service` - Idle management
- `mako.service` - Notifications
- `yamiwall.service` - Animated wallpaper

## Usage

### During ISO Build
The `mkiso-overlay-desktop.sh` is automatically called by mkiso. To manually test:

```bash
# In chroot/ISO build environment
/scripts/desktop/setup-desktop.sh
```

### After Installation
```bash
# Switch theme
rustos-theme-switcher catppuccin-mocha
rustos-theme-switcher dracula
rustos-theme-switcher nord

# List themes
rustos-theme-switcher list

# Show current theme
rustos-theme-switcher current

# Test ISO in QEMU
rustos-qemu-test rustos-desktop.iso

# Test with host GPU passthrough
GPU_MODE=host-passthrough GPU_PCI=0000:01:00.0 rustos-qemu-test rustos-desktop.iso

# Headless CI test
GPU_MODE=none rustos-qemu-test rustos-desktop.iso
```

## Configuration Files

All desktop configs are sourced from `../userspace/desktop-rice/.config/`:
- `niri/config.kdl` - Glass/blur, animations, vim keys
- `waybar/config.jsonc` + `style.css` - Glassmorphism, audio visualizer
- `foot/foot.ini` - Catppuccin terminal theme
- `fuzzel/fuzzel.ini` - Glassmorphism launcher
- `wofi/config` - Application launcher
- `swaylock/config` - Lock screen
- `mako/config` - Notifications
- `swaync/config` - Notification center

## Required Packages

The following packages must be available in the target system:
- `niri` - Wayland compositor
- `waybar` - Status bar
- `foot` - Terminal
- `fuzzel` - Application launcher
- `wofi` - Alternative launcher
- `swaylock-effects` - Screen locker
- `swayidle` - Idle management
- `mako` - Notifications
- `swaync` - Notification center
- `seatd` - Seat management
- `pipewire` + `wireplumber` - Audio
- `polkit` - Authentication
- `xdg-desktop-portal-wlr` - Portal
- `gtk3` `gtk4` - Theming
- `qt5ct` `qt6ct` - Qt theming
- `papirus-icon-theme` - Icons
- `bibata-cursor-theme` - Cursor
- `jetbrains-mono-nerd-fonts` - Font

## Theme System

### Built-in Themes
1. **Catppuccin Mocha** (default) - Warm, modern dark theme
2. **Dracula** - Popular dark theme with purple accents
3. **Nord** - Arctic, north-bluish clean theme

### Theme Structure
Each theme defines:
- Terminal colors (16-color palette)
- Waybar CSS variables
- Launcher colors (fuzzel/wofi)
- Swaylock colors
- GTK/Qt theme names

### Adding Custom Themes
Create `.conf` files in `~/.local/share/rustos/themes/` with the same variables as built-in themes.

## QEMU GPU Testing

### virtio-gpu (VirGL) - Default
Best for general testing. Requires:
- Host: `mesa`, `virglrenderer`
- Guest: `mesa`, `virgl` driver

```bash
rustos-qemu-test rustos-desktop.iso
```

### virtio-gpu (Native Contexts)
For testing native Wayland contexts without VirGL.

```bash
GPU_MODE=virtio-gpu-native rustos-qemu-test rustos-desktop.iso
```

### Host GPU Passthrough (VFIO)
Requires:
- IOMMU enabled in kernel (`intel_iommu=on` or `amd_iommu=on`)
- GPU bound to `vfio-pci` driver
- Root privileges

```bash
GPU_MODE=host-passthrough GPU_PCI=0000:01:00.0 sudo rustos-qemu-test rustos-desktop.iso
```

### Headless (CI)
For automated testing without display.

```bash
GPU_MODE=none DISPLAY=none rustos-qemu-test rustos-desktop.iso
```

## Directory Structure

```
/scripts/desktop/
├── setup-desktop.sh              # Main setup (runs in chroot)
├── mkiso-overlay-desktop.sh      # mkiso overlay hook
├── rustos-theme-switcher         # Theme switcher binary
├── rustos-qemu-test              # QEMU test script
├── generate-wallpaper.py         # Wallpaper generator
├── seatd.service                 # System seatd service
├── rustos-desktop.target         # System desktop target
├── README.md                     # This file
└── systemd-user/                 # User session services
    ├── graphical-session.target
    ├── niri.service
    ├── waybar.service
    ├── swaylock.service
    ├── swayidle.service
    ├── mako.service
    └── yamiwall.service
```

## Integration with mkiso

Add to mkiso profile:
```bash
# In mkiso profile
overlay_scripts+=("/scripts/desktop/mkiso-overlay-desktop.sh")
```

Or run manually during build:
```bash
./scripts/desktop/mkiso-overlay-desktop.sh /mnt/target-rootfs
```

## Troubleshooting

### niri doesn't start
- Check `seatd` is running: `systemctl status seatd`
- Verify user in `seat` group: `groups rustos`
- Check Wayland socket: `ls -la /run/user/1000/wayland-0`

### Audio not working
- Check PipeWire: `systemctl --user status pipewire wireplumber`
- Verify user in `audio` group
- Check `wpctl status`

### Theme not applying
- Run `rustos-theme-switcher list` to verify themes
- Check config directories exist in `~/.config/`
- Restart applications: `pkill -SIGUSR2 waybar && niri msg action reload-config`

### QEMU GPU issues
- Verify KVM: `ls -la /dev/kvm`
- For VirGL: `glxinfo | grep -i virgl`
- For VFIO: `lspci -nnk | grep -A3 VGA`