# RUSTOS Gaming Support

Complete gaming environment for RUSTOS with xbps packages and Flatpak fallback.

## Overview

This directory contains xbps package templates for a complete gaming stack on RUSTOS, including:

1. **Steam** (native + Proton)
2. **Lutris/Wine/Proton-GE**
3. **GameMode** (Feral)
4. **MangoHud** (overlay)
5. **Steam Input** (controller support)
6. **Vulkan** (DXVK, VKD3D-Proton)
7. **OpenGL** (Mesa, Zink)
8. **Anti-cheat** (EAC, BattlEye - userspace)
9. **Game portals** (xdg-desktop-portal)
10. **Performance tools** (gamemode, cpupower)

All packages are designed as xbps templates with Flatpak fallback support.

## Directory Structure

```
gaming/
├── README.md                    # This file
├── xbps-packages/               # xbps package templates
│   ├── gaming-meta/             # Meta package (installs all)
│   ├── steam/                   # Steam client
│   ├── lutris/                  # Lutris game manager
│   ├── wine/                    # Wine compatibility layer
│   ├── proton-ge-custom/        # Proton-GE custom builds
│   ├── gamemode/                # GameMode daemon
│   ├── mangohud/                # MangoHud overlay
│   ├── steam-input/             # Steam Input controller support
│   ├── dxvk/                    # DXVK Vulkan translation
│   ├── vkd3d-proton/            # VKD3D-Proton Vulkan translation
│   ├── mesa/                    # Mesa 3D graphics library
│   ├── zink/                    # Zink OpenGL on Vulkan
│   ├── anti-cheat-eac/          # Easy Anti-Cheat userspace
│   ├── anti-cheat-battleye/     # BattlEye userspace
│   ├── xdg-desktop-portal/      # Desktop portals
│   └── cpupower/                # CPU power management
└── flatpak/                     # Flatpak fallback configurations
    ├── steam.flatpakref
    ├── lutris.flatpakref
    ├── wine.flatpakref
    ├── gamemode.flatpakref
    ├── mangohud.flatpakref
    ├── dxvk.flatpakref
    ├── vkd3d-proton.flatpakref
    ├── mesa.flatpakref
    ├── zink.flatpakref
    ├── anti-cheat-eac.flatpakref
    ├── anti-cheat-battleye.flatpakref
    ├── xdg-desktop-portal.flatpakref
    └── cpupower.flatpakref
```

## Installation

### Using xbps (Recommended)

```bash
# Install the meta package (installs all gaming components)
xbps-install -S gaming-meta

# Or install individual packages
xbps-install -S steam lutris wine proton-ge-custom
xbps-install -S gamemode mangohud steam-input
xbps-install -S dxvk vkd3d-proton mesa zink
xbps-install -S anti-cheat-eac anti-cheat-battleye
xbps-install -S xdg-desktop-portal-gtk xdg-desktop-portal-kde
xbps-install -S cpupower thermald tlp
```

### Using Flatpak (Fallback)

```bash
# Install Flatpak if not present
xbps-install -S flatpak

# Add Flathub repository
flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo

# Install gaming applications via Flatpak
flatpak install flathub com.valvesoftware.Steam
flatpak install flathub net.lutris.Lutris
flatpak install flathub org.winehq.Wine
flatpak install flathub com.feralinteractive.GameMode
flatpak install flathub org.freedesktop.Platform.VulkanLayer.MangoHud
flatpak install flathub com.valvesoftware.Steam.UdevRules
flatpak install flathub org.freedesktop.Platform.VulkanLayer.dxvk
flatpak install flathub org.freedesktop.Platform.VulkanLayer.VKD3D-Proton
flatpak install flathub org.freedesktop.Platform.GL.default
flatpak install flathub org.freedesktop.Platform.GL32.default
flatpak install flathub org.freedesktop.portal.Desktop
```

## Configuration

### Steam Launch Options

For optimal gaming performance, add these to Steam launch options:

```
# For all games
DXVK_ASYNC=1 VKD3D_CONFIG=dxr11,multi_queue GAME_MODE=1 MANGOHUD=1 %command%

# For specific games with EAC
eac-wrapper %command%

# For specific games with BattlEye
be-wrapper %command%
```

### Environment Variables

Add to `~/.bashrc` or `~/.profile`:

```bash
# Gaming environment
export DXVK_ASYNC=1
export VKD3D_CONFIG=dxr11,multi_queue
export GAME_MODE=1
export MANGOHUD=1
export MANGOHUD_CONFIG=font_size=24,position=top-right,gpu_stats,vram,ram,fps,cpu_stats
export PROTON_ENABLE_NVAPI=1
export PROTON_DXVK_ASYNC=1
export MESA_GL_VERSION_OVERRIDE=4.6
export MESA_GLSL_VERSION_OVERRIDE=460

# AMD GPU optimizations
export RADV_PERFTEST=aco,ngg,nggc,mesh,rt
export RADV_DEBUG=novrsflatshading
export AMD_DEBUG=useaco

# Intel GPU optimizations
export INTEL_DEBUG=vec4,vs,fs,gs,cs,cl

# NVIDIA GPU (NVK) optimizations
export NVK_DEBUG=push,submit
```

### GameMode

Enable GameMode daemon:

```bash
# User service
systemctl --user enable --now gamemoded

# System service (requires root)
sudo systemctl enable --now gamemoded
```

Usage:
```bash
gamemoderun <game-command>
```

### MangoHud

Enable MangoHud overlay:

```bash
# Per game
mangohud <game-command>

# Global (via environment)
export MANGOHUD=1
```

Configuration: `/etc/MangoHud.conf` or `~/.config/MangoHud/MangoHud.conf`

GUI: Install `goverlay` for graphical configuration.

### CPU Performance

Set performance governor for gaming:

```bash
# Temporary
sudo cpupower frequency-set -g performance

# Permanent (edit /etc/default/cpupower)
CPUPOWER_GOVERNOR="performance"
CPUPOWER_FREQUENCY_SET_OPTS="-g performance"

# Enable service
sudo systemctl enable --now cpupower
```

### Anti-Cheat

For games with Easy Anti-Cheat:

```bash
# Setup Wine prefix
setup_eac_wineprefix ~/.wine-eac

# Run game
eac-wrapper <game-executable>
```

For games with BattlEye:

```bash
# Setup Wine prefix
setup_be_wineprefix ~/.wine-battleye

# Run game
be-wrapper <game-executable>
```

### Controllers

Steam Input is automatically configured via udev rules. For additional controller support:

```bash
# Install game-devices-udev for generic controller support
xbps-install -S game-devices-udev

# Reload udev rules
sudo udevadm control --reload-rules && sudo udevadm trigger
```

### Desktop Portals

Enable xdg-desktop-portal for Flatpak/sandboxed applications:

```bash
# Install backend for your desktop
xbps-install -S xdg-desktop-portal-gtk    # GTK/GNOME
xbps-install -S xdg-desktop-portal-kde    # KDE Plasma
xbps-install -S xdg-desktop-portal-wlr    # wlroots (Sway, Hyprland, etc.)
xbps-install -S xdg-desktop-portal-hyprland  # Hyprland
xbps-install -S xdg-desktop-portal-sway   # Sway

# Enable service
systemctl --user enable --now xdg-desktop-portal
```

### Vulkan Drivers

Install appropriate Vulkan driver for your GPU:

```bash
# AMD
xbps-install -S mesa vulkan-icd-loader lib32-vulkan-icd-loader

# NVIDIA (proprietary)
xbps-install -S nvidia vulkan-icd-loader lib32-vulkan-icd-loader

# NVIDIA (open source NVK)
xbps-install -S mesa vulkan-icd-loader lib32-vulkan-icd-loader

# Intel
xbps-install -S mesa vulkan-icd-loader lib32-vulkan-icd-loader
```

### 32-bit Support

For 32-bit games, ensure 32-bit libraries are installed:

```bash
xbps-install -S lib32-mesa lib32-vulkan-icd-loader lib32-gamemode lib32-mangohud lib32-dxvk lib32-vkd3d-proton lib32-wine
```

## Building Packages

To build these packages with xbps-src:

```bash
# Clone void-packages
git clone https://github.com/void-linux/void-packages.git
cd void-packages

# Copy gaming templates
cp -r /path/to/rustos/gaming/xbps-packages/* srcpkgs/

# Build individual packages
./xbps-src pkg gaming-meta
./xbps-src pkg steam
./xbps-src pkg lutris
# ... etc

# Or build all gaming packages
for pkg in gaming-meta steam lutris wine proton-ge-custom gamemode mangohud steam-input dxvk vkd3d-proton mesa zink anti-cheat-eac anti-cheat-battleye xdg-desktop-portal cpupower; do
    ./xbps-src pkg $pkg
done
```

## Flatpak Fallback

If xbps packages are unavailable or you prefer Flatpak, use the `.flatpakref` files in `flatpak/`:

```bash
# Install from flatpakref
flatpak install gaming/flatpak/steam.flatpakref
flatpak install gaming/flatpak/lutris.flatpakref
# ... etc

# Or install all at once
for ref in gaming/flatpak/*.flatpakref; do
    flatpak install "$ref"
done
```

## Troubleshooting

### Steam Not Starting

```bash
# Check Steam runtime
steam --reset
steam --verbose

# Clear Steam cache
rm -rf ~/.steam/steam/appcache
```

### Games Not Launching

```bash
# Check Proton version
ls ~/.steam/steam/compatibilitytools.d/

# Verify DXVK/VKD3D installation
setup_dxvk ~/.wine-game
setup_vkd3d_proton ~/.wine-game

# Check Vulkan
vulkaninfo | grep -E "(deviceName|driverVersion)"

# Check MangoHud
mangohud --version

# Check GameMode
gamemoded -s
```

### Controller Issues

```bash
# Check udev rules
udevadm test /sys/class/input/js0

# Check Steam Input
steam-controller-test

# Reload rules
sudo udevadm control --reload-rules && sudo udevadm trigger
```

### Anti-Cheat Issues

```bash
# Check EAC
eac-runtime wine ~/.wine-eac/drive_c/Game/Game.exe

# Check BattlEye
be-runtime wine ~/.wine-battleye/drive_c/Game/Game.exe

# Check kernel modules
lsmod | grep -E "(hid_steam|hid_playstation|hid_xbox|hid_nintendo)"
```

### Performance Issues

```bash
# Check CPU governor
cpupower frequency-info

# Check GPU stats
radeontop  # AMD
nvtop      # NVIDIA
intel_gpu_top  # Intel

# Check thermals
sensors

# Check power
tlp-stat -c
```

## Package Versions

| Package | Version | Notes |
|---------|---------|-------|
| steam | 1.0.0.80 | Latest stable |
| lutris | 0.5.18 | Latest stable |
| wine | 9.21 | Latest stable |
| proton-ge-custom | 9-21 | GE-Proton9-21 |
| gamemode | 1.8.2 | Latest stable |
| mangohud | 0.7.1 | Latest stable |
| steam-input | 1.0.0 | Custom |
| dxvk | 2.4.1 | Latest stable |
| vkd3d-proton | 2.13 | Latest stable |
| mesa | 24.2.3 | Latest stable |
| zink | 24.2.3 | Part of Mesa |
| anti-cheat-eac | 1.0.0 | Userspace only |
| anti-cheat-battleye | 1.0.0 | Userspace only |
| xdg-desktop-portal | 1.18.4 | Latest stable |
| cpupower | 6.11 | Kernel 6.11 tools |

## Dependencies

All packages include proper xbps dependencies. Key dependency chains:

```
gaming-meta
├── steam
│   ├── wine
│   ├── proton-ge-custom
│   ├── dxvk
│   ├── vkd3d-proton
│   ├── gamemode
│   ├── mangohud
│   └── steam-input
├── lutris
│   ├── wine
│   ├── proton-ge-custom
│   ├── dxvk
│   ├── vkd3d-proton
│   ├── gamemode
│   └── mangohud
├── mesa
│   └── zink
├── anti-cheat-eac
├── anti-cheat-battleye
├── xdg-desktop-portal
│   ├── xdg-desktop-portal-gtk
│   └── xdg-desktop-portal-kde
└── cpupower
```

## License

All packages use their respective upstream licenses:
- Steam: Custom (Steam Subscriber Agreement)
- Lutris: GPL-3.0-only
- Wine: LGPL-2.1-or-later
- Proton-GE: LGPL-2.1-or-later AND GPL-3.0-or-later AND MIT AND custom
- GameMode: BSD-3-Clause
- MangoHud: MIT
- Steam Input: GPL-2.0-only AND MIT
- DXVK: zlib
- VKD3D-Proton: LGPL-2.1-or-later AND zlib
- Mesa: MIT AND GPL-3.0-or-later AND LGPL-3.0-or-later AND BSD-3-Clause AND SGI-B-2.0
- Zink: MIT (part of Mesa)
- Anti-cheat: Custom (EAC/BattlEye)
- xdg-desktop-portal: LGPL-2.1-or-later
- cpupower: GPL-2.0-only

## Contributing

To add new gaming packages or update existing ones:

1. Create/update template in `xbps-packages/<package>/template`
2. Add any required files in `xbps-packages/<package>/files/`
3. Update this README
4. Test with `xbps-src pkg <package>`
5. Submit PR

## Resources

- [RUSTOS Handbook](https://rustos.local/handbook)
- [Void Linux xbps-src](https://github.com/void-linux/void-packages)
- [Flatpak](https://flatpak.org/)
- [Steam](https://store.steampowered.com/)
- [Lutris](https://lutris.net/)
- [WineHQ](https://www.winehq.org/)
- [Proton-GE](https://github.com/GloriousEggroll/proton-ge-custom)
- [GameMode](https://github.com/FeralInteractive/gamemode)
- [MangoHud](https://github.com/flightlessmango/MangoHud)
- [DXVK](https://github.com/doitsujin/dxvk)
- [VKD3D-Proton](https://github.com/HansKristian-Work/vkd3d-proton)
- [Mesa](https://www.mesa3d.org/)
- [Zink](https://gitlab.freedesktop.org/mesa/mesa/-/tree/main/src/gallium/drivers/zink)
- [Easy Anti-Cheat](https://www.easy.ac/)
- [BattlEye](https://www.battleye.com/)
- [xdg-desktop-portal](https://github.com/flatpak/xdg-desktop-portal)
- [cpupower](https://www.kernel.org/doc/html/latest/admin-guide/pm/cpupower.html)