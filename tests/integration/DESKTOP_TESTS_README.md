# RUSTOS Desktop Environment Integration Tests

## Overview

This directory contains integration tests for the RUSTOS desktop environment, verifying that all desktop components work together correctly.

## Components Tested

1. **niri compositor** - Window manager and compositor
2. **waybar** - Status bar with modules (CPU, memory, network, audio, clock)
3. **foot** - Wayland terminal emulator
4. **yamiwall** - Animated wallpaper
5. **Audio Visualizer** - Waybar audio visualizer with PipeWire
6. **Transparency/Blur** - foot terminal and niri window transparency
7. **Keyboard Shortcuts** - Super+Return (terminal), Super+D (launcher)
8. **Workspace Switching** - Super+1-9
9. **Window Management** - Tiling, floating, fullscreen

## Test Methods

### 1. Rust Integration Tests (Automated)

Run via the integration test framework:

```bash
cd tests/integration
cargo run --bin rustos-integration-tests Desktop
```

This will:
- Boot RUSTOS ISO in QEMU
- Log in and start the desktop
- Run all desktop tests automatically
- Generate JUnit XML report and screenshots

### 2. Standalone Shell Script (Manual/Quick Testing)

Run inside QEMU after boot:

```bash
# Copy script to QEMU (or run from shared directory)
chmod +x desktop-test.sh
./desktop-test.sh
```

The script checks:
- Process existence (pidof/pgrep)
- Configuration files for keybindings and modules
- PipeWire audio server status
- Script existence for custom modules

## Test Details

### test_niri_starts
- Verifies niri process is running via `pidof niri`

### test_waybar_renders
- Verifies waybar process is running
- Checks for active modules: CPU, memory, network, pulseaudio, clock

### test_foot_opens
- Launches `foot -e true` in background
- Verifies foot process starts
- Cleans up after test

### test_yamiwall_displays
- Checks for yamiwall or yamiwall-wayland process

### test_waybar_audio_visualizer
- Verifies PipeWire/PulseAudio is running (`pactl info`)
- Checks waybar is running
- Verifies audio-visualizer module in waybar config
- Checks for `~/.local/bin/waybar-audio-visualizer` script

### test_foot_transparency
- Checks foot config for `background-alpha` or `alpha` setting
- Falls back to checking niri config for window blur/transparency
- Launches foot to verify it runs

### test_keyboard_shortcuts
- Checks niri config for `Super+Return` (spawn foot)
- Checks niri config for `Super+D` (spawn fuzzel)
- Verifies fuzzel config exists

### test_workspace_switching
- Checks niri config for `Super+1` through `Super+9` bindings
- Requires all 9 bindings to be present

### test_window_management
- Checks for `toggle-floating` binding (Super+Shift+Space)
- Checks for `toggle-fullscreen` binding (Super+F)
- Checks for tiling controls (`toggle-split`, `focus-column`, `move-column`)

## Configuration Files Referenced

- `~/.config/niri/config.kdl` - niri keybindings and window settings
- `~/.config/waybar/config.jsonc` - waybar modules and layout
- `~/.config/foot/foot.ini` - foot terminal settings
- `~/.config/fuzzel/fuzzel.ini` - fuzzel launcher settings
- `~/.local/bin/waybar-audio-visualizer` - audio visualizer script
- `~/.local/bin/yamiwall-wayland` - yamiwall launcher script

## Expected Keybindings (from niri config)

| Key | Action |
|-----|--------|
| Super+Return | Spawn foot terminal |
| Super+D | Spawn fuzzel launcher |
| Super+F | Toggle fullscreen |
| Super+Shift+Space | Toggle floating |
| Super+1-9 | Switch to workspace 1-9 |
| Super+Shift+1-9 | Move window to workspace 1-9 |
| Super+H/J/K/L | Focus movement (vim-like) |
| Super+Ctrl+H/J/K/L | Resize windows |
| Super+Space | Toggle split direction |
| Super+O | Toggle overview |

## CI/CD Integration

The Rust integration tests can be run in CI:

```yaml
# .github/workflows/integration-tests.yml
- name: Run Desktop Tests
  run: |
    cd tests/integration
    cargo run --bin rustos-integration-tests Desktop
```

## Troubleshooting

### Tests fail with "process not found"
- Ensure desktop is started: `setup-desktop` command should be run after login
- Check autostart entries in niri config

### Audio visualizer test fails
- Ensure PipeWire is running: `systemctl --user status pipewire`
- Check waybar-audio-visualizer script is executable
- Verify GStreamer and Python dependencies are installed

### Transparency test fails
- Check niri is built with blur support
- Verify `background-alpha` and `blur-radius` in niri window config are uncommented

### Keyboard shortcuts test fails
- Verify niri config.kdl has correct bind syntax
- Check for conflicts with other keybindings

## Adding New Tests

1. Add test function to `src/desktop.rs` following existing patterns
2. Register test in `run_desktop_tests()` in `src/main.rs`
3. Add corresponding check to `desktop-test.sh`
4. Update this README