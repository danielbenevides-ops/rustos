# RUSTOS Gaming Packages Summary

## Overview

This document lists all gaming packages created for RUSTOS, organized by category.

## xbps Package Templates

### Core Gaming Meta Package

| Package | Version | Description |
|---------|---------|-------------|
| `gaming-meta` | 1.0.0 | Meta package installing all gaming components |

### Steam & Game Launchers

| Package | Version | Description |
|---------|---------|-------------|
| `steam` | 1.0.0.80 | Valve's Steam client with native Linux and Proton support |
| `lutris` | 0.5.18 | Open gaming platform for Linux |
| `wine` | 9.21 | Windows compatibility layer |
| `proton-ge-custom` | 9-21 | Proton-GE custom builds with additional patches |

### Performance & Monitoring

| Package | Version | Description |
|---------|---------|-------------|
| `gamemode` | 1.8.2 | Feral GameMode daemon for performance optimization |
| `mangohud` | 0.7.1 | Vulkan/OpenGL overlay for FPS, temps, CPU/GPU monitoring |
| `cpupower` | 6.11 | CPU frequency and power management tools |

### Controller Support

| Package | Version | Description |
|---------|---------|-------------|
| `steam-input` | 1.0.0 | Steam Input controller support (udev rules, kernel modules, userspace tools) |

### Vulkan Translation Layers

| Package | Version | Description |
|---------|---------|-------------|
| `dxvk` | 2.4.1 | Vulkan-based D3D9/10/11 translation layer |
| `vkd3d-proton` | 2.13 | Vulkan-based D3D12 translation layer (Valve fork) |

### Graphics Stack

| Package | Version | Description |
|---------|---------|-------------|
| `mesa` | 24.2.3 | Open-source OpenGL/Vulkan implementation |
| `zink` | 24.2.3 | OpenGL on Vulkan (Mesa Zink driver) |

### Anti-Cheat Support (Userspace)

| Package | Version | Description |
|---------|---------|-------------|
| `anti-cheat-eac` | 1.0.0 | Easy Anti-Cheat userspace support for Wine/Proton |
| `anti-cheat-battleye` | 1.0.0 | BattlEye userspace support for Wine/Proton |

### Desktop Integration

| Package | Version | Description |
|---------|---------|-------------|
| `xdg-desktop-portal` | 1.18.4 | Portal frontend service for Flatpak/sandboxed apps |

## Flatpak Fallback References

### Applications

| Flatpak ID | Description |
|------------|-------------|
| `com.valvesoftware.Steam` | Steam client |
| `net.lutris.Lutris` | Lutris game manager |
| `org.winehq.Wine` | Wine compatibility layer |

### Runtimes / Extensions

| Flatpak ID | Description |
|------------|-------------|
| `org.freedesktop.Platform.VulkanLayer.ProtonGE` | Proton-GE custom builds |
| `com.feralinteractive.GameMode` | GameMode daemon |
| `org.freedesktop.Platform.VulkanLayer.MangoHud` | MangoHud overlay |
| `com.valvesoftware.Steam.UdevRules` | Steam Input udev rules (EAC support) |
| `org.freedesktop.Platform.VulkanLayer.dxvk` | DXVK translation layer |
| `org.freedesktop.Platform.VulkanLayer.VKD3D-Proton` | VKD3D-Proton translation layer |
| `org.freedesktop.Platform.GL.default` | Mesa 3D graphics (64-bit) |
| `org.freedesktop.Platform.GL32.default` | Mesa 3D graphics (32-bit/Zink) |
| `org.freedesktop.Platform.VulkanLayer.BattlEye` | BattlEye support |
| `org.freedesktop.portal.Desktop` | xdg-desktop-portal |
| `org.freedesktop.Platform.CPUPOWER` | CPU power management |

## Installation Commands

### xbps (Recommended)

```bash
# Install everything
xbps-install -S gaming-meta

# Or install selectively
xbps-install -S steam lutris wine proton-ge-custom
xbps-install -S gamemode mangohud steam-input
xbps-install -S dxvk vkd3d-proton mesa zink
xbps-install -S anti-cheat-eac anti-cheat-battleye
xbps-install -S xdg-desktop-portal-gtk xdg-desktop-portal-kde
xbps-install -S cpupower thermald tlp auto-cpufreq
```

### Flatpak (Fallback)

```bash
# Install Flatpak
xbps-install -S flatpak

# Add Flathub
flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo

# Install all gaming flatpaks
./flatpak/install-all-flatpaks.sh

# Or install individually
flatpak install flathub com.valvesoftware.Steam
flatpak install flathub net.lutris.Lutris
flatpak install flathub org.winehq.Wine
flatpak install flathub org.freedesktop.Platform.VulkanLayer.ProtonGE
flatpak install flathub com.feralinteractive.GameMode
flatpak install flathub org.freedesktop.Platform.VulkanLayer.MangoHud
flatpak install flathub com.valvesoftware.Steam.UdevRules
flatpak install flathub org.freedesktop.Platform.VulkanLayer.dxvk
flatpak install flathub org.freedesktop.Platform.VulkanLayer.VKD3D-Proton
flatpak install flathub org.freedesktop.Platform.GL.default
flatpak install flathub org.freedesktop.Platform.GL32.default
flatpak install flathub org.freedesktop.Platform.VulkanLayer.BattlEye
flatpak install flathub org.freedesktop.portal.Desktop
flatpak install flathub org.freedesktop.Platform.CPUPOWER
```

## Dependencies

### Build Dependencies (makedepends)

Common build dependencies across packages:
- `meson`, `ninja`, `pkg-config`
- `python3`, `python3-*` (mako, ply, packaging, etc.)
- `gcc`, `make`, `flex`, `bison`
- `vulkan-headers`, `vulkan-loader-devel`
- `libdrm-devel`, `libwayland-devel`, `libx11-devel`, etc.
- `llvm-devel`, `clang-devel`, `lld-devel`
- `spirv-tools-devel`, `spirv-cross-devel`, `shaderc-devel`, `glslang-devel`

### Runtime Dependencies (depends)

Key runtime dependencies:
- `glibc`, `libstdc++`, `libgcc-s1`
- `vulkan-icd-loader`, `lib32-vulkan-icd-loader`
- `mesa`, `lib32-mesa`
- `libdrm`, `libwayland-*`, `libx11`, `libxext`, etc.
- `systemd`, `dbus`, `glib2`
- `pipewire`, `libpipewire-0.3`
- `fontconfig`, `freetype2`, `libpng`, `libjpeg-turbo`
- `zlib`, `openssl`, `curl`

### 32-bit Support

All gaming packages include 32-bit variants (`lib32-*`) for Wine/Proton compatibility.

## Configuration Files

Each package installs configuration files:

| Package | Config Files |
|---------|-------------|
| `steam` | `/usr/share/steam/proton-env.sh`, `/etc/udev/rules.d/70-steam-*.rules` |
| `lutris` | `/usr/share/applications/lutris.desktop`, `/usr/share/mime/packages/lutris.xml` |
| `wine` | `/usr/share/applications/wine*.desktop`, `/usr/share/mime/packages/wine.xml` |
| `proton-ge-custom` | `/usr/share/steam/compatibilitytools.d/GE-Proton*/proton-env.sh` |
| `gamemode` | `/usr/lib/systemd/user/gamemoded.service`, `/etc/dbus-1/system.d/org.freedesktop.GameMode.conf` |
| `mangohud` | `/etc/MangoHud.conf`, `/usr/share/vulkan/implicit_layer.d/mangohud*.json` |
| `steam-input` | `/usr/lib/udev/rules.d/70-*.rules`, `/etc/modules-load.d/steam-input.conf` |
| `dxvk` | `/etc/dxvk.conf`, `/usr/share/vulkan/implicit_layer.d/dxvk*.json` |
| `vkd3d-proton` | `/etc/vkd3d-proton.conf`, `/usr/share/vulkan/implicit_layer.d/vkd3d-proton*.json` |
| `mesa` | `/etc/drirc`, `/usr/share/vulkan/icd.d/*_icd.*.json` |
| `zink` | `/etc/drirc.d/99-zink.conf` |
| `anti-cheat-eac` | `/etc/eac.conf`, `/usr/lib/udev/rules.d/70-eac.rules` |
| `anti-cheat-battleye` | `/etc/battleye.conf`, `/usr/lib/udev/rules.d/70-battleye.rules` |
| `xdg-desktop-portal` | `/etc/xdg-desktop-portal.conf`, `/usr/lib/systemd/user/xdg-desktop-portal.service` |
| `cpupower` | `/etc/default/cpupower`, `/usr/lib/systemd/system/cpupower*.service` |

## Systemd Services

| Package | Services |
|---------|----------|
| `gamemode` | `gamemoded.service` (user & system) |
| `mangohud` | `mangohud.service` (user) |
| `steam-input` | `steam-controller-daemon.service` (system), `steam-input.service` (user) |
| `anti-cheat-eac` | `eac-daemon.service` (system) |
| `anti-cheat-battleye` | `battleye-daemon.service` (system) |
| `xdg-desktop-portal` | `xdg-desktop-portal.service` (user) |
| `cpupower` | `cpupower.service`, `cpupower-config.service` (system) |

## Udev Rules

| Package | Rules Files |
|---------|-------------|
| `steam` | `70-steam-controller.rules`, `70-steam-deck.rules` |
| `steam-input` | `70-steam-controller*.rules`, `70-steam-deck*.rules`, `70-valve-index.rules`, `70-game-controllers.rules` |
| `anti-cheat-eac` | `70-eac.rules` |
| `anti-cheat-battleye` | `70-battleye.rules` |

## Shell Completions

All packages install bash, zsh, and fish completions:
- `/usr/share/bash-completion/completions/`
- `/usr/share/zsh/site-functions/_`
- `/usr/share/fish/vendor_completions.d/*.fish`

## Man Pages

All packages install man pages in `/usr/share/man/man1/`

## Testing

### Smoke Tests

Each package includes basic smoke tests:

```bash
# Test Steam
steam --version

# Test Lutris
lutris --version

# Test Wine
wine --version

# Test Proton-GE
proton --version

# Test GameMode
gamemoded -s

# Test MangoHud
mangohud --version

# Test Steam Input
steam-controller-test

# Test DXVK
setup_dxvk --help

# Test VKD3D-Proton
setup_vkd3d_proton --help

# Test Mesa
glxinfo | grep "OpenGL renderer"

# Test Zink
MESA_LOADER_DRIVER_OVERRIDE=zink glxinfo | grep "OpenGL renderer"

# Test Anti-Cheat EAC
eac-wrapper --help

# Test Anti-Cheat BattlEye
be-wrapper --help

# Test xdg-desktop-portal
xdg-desktop-portal --help

# Test cpupower
cpupower frequency-info
```

## Known Issues

1. **Anti-cheat kernel modules**: EAC and BattlEye require kernel modules (DKMS) for full functionality. Userspace only provides partial support.

2. **Steam Controller on Windows**: The `steam-input` package udev rules require Linux kernel. On Windows, use native Steam Input.

3. **32-bit libraries**: Ensure `lib32-*` packages are installed for 32-bit game support.

4. **NVIDIA proprietary drivers**: For best performance with NVIDIA GPUs, install proprietary drivers instead of Nouveau.

5. **Flatpak permissions**: Some Flatpak applications may need additional permissions via Flatseal.

## Updating Packages

To update package versions:

1. Update `version` in template
2. Update `checksum` (download and verify)
3. Update any version-specific paths in `do_install()`
4. Test build with `xbps-src pkg <package>`
5. Update this document

## License Compliance

All packages use their upstream licenses. See individual package templates for details.

## Resources

- [RUSTOS Gaming README](README.md)
- [xbps-src Documentation](https://github.com/void-linux/void-packages/blob/master/Manual.md)
- [Flatpak Documentation](https://docs.flatpak.org/)
- [Steam Linux Runtime](https://github.com/ValveSoftware/steam-runtime)
- [Proton-GE Releases](https://github.com/GloriousEggroll/proton-ge-custom/releases)
- [DXVK Releases](https://github.com/doitsujin/dxvk/releases)
- [VKD3D-Proton Releases](https://github.com/HansKristian-Work/vkd3d-proton/releases)
- [Mesa Releases](https://www.mesa3d.org/relnotes.html)
- [GameMode Releases](https://github.com/FeralInteractive/gamemode/releases)
- [MangoHud Releases](https://github.com/flightlessmango/MangoHud/releases)