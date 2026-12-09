# RustOS Accessibility Subsystem

This directory contains the complete accessibility subsystem for RustOS, providing comprehensive accessibility support integrated with Niri/Wayland.

## Directory Structure

```
a11y/
├── a11y-core/           # Core library (traits, types, events, config)
├── a11y-daemon/         # Main daemon binary
├── screen-reader/       # Orca + Speech Dispatcher
├── magnifier/           # magnus + wl-magnifier
├── onscreen-keyboard/   # squeekboard + maliit
├── high-contrast/       # GTK/Qt/Wayland themes
├── cursor-themes/       # Cursor management
├── sticky-keys/         # AccessX (sticky, slow, bounce, mouse, toggle keys)
├── voice-control/       # Talon, Simon, Vosk, Whisper
├── braille/             # BRLTTY
├── sign-language/       # Jester avatar
├── testing-tools/       # accerciser, at-spi-inspector
├── wcag/                # WCAG compliance checker
├── niri-integration/    # Niri compositor IPC
├── docs/                # Documentation
├── a11y.toml.example    # Example configuration
└── a11y-daemon.service  # Systemd service file
```

## Quick Start

### Building

```bash
# Build entire workspace
cargo build --release --workspace

# Or build individual components
cargo build --release -p a11y-daemon
```

### Running

```bash
# Run daemon in foreground (for testing)
cargo run --bin a11y-daemon -- start --foreground

# Install and run as systemd service
sudo cp a11y-daemon.service /etc/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now a11y-daemon
```

### Configuration

Copy the example configuration:

```bash
mkdir -p ~/.config/rustos
cp a11y.toml.example ~/.config/rustos/a11y.toml
# Edit ~/.config/rustos/a11y.toml as needed
```

## Components

### 1. Screen Reader (`screen-reader/`)
- Orca integration via AT-SPI
- Speech Dispatcher for TTS
- Multiple voice engines
- Braille output support

### 2. Magnifier (`magnifier/`)
- Fullscreen, lens, docked modes
- Configurable zoom (1x-16x)
- Follow mouse/focus/caret
- Color enhancement

### 3. On-Screen Keyboard (`onscreen-keyboard/`)
- squeekboard/maliit backends
- Word prediction, swipe typing
- Emoji/clipboard panels
- Customizable themes

### 4. High Contrast (`high-contrast/`)
- Multiple built-in themes
- Custom color configuration
- GTK/Qt/Wayland/X11 support

### 5. Cursor Themes (`cursor-themes/`)
- Size adjustment (16-128px)
- Large cursor toggle
- Custom colors and animation

### 6. Sticky Keys (`sticky-keys/`)
- Sticky/Slow/Bounce/Mouse/Toggle keys
- XKB AccessX integration
- 5x Shift/Alt activation

### 7. Voice Control (`voice-control/`)
- Talon, Simon, Vosk, Whisper
- Wake word detection
- Custom commands
- Dictation support

### 8. Braille (`braille/`)
- BRLTTY integration
- Auto device detection
- Multiple translation tables
- Pan/navigation controls

### 9. Sign Language (`sign-language/`)
- Jester 3D avatar
- ASL and other languages
- Adjustable speed/replay
- Text overlay

### 10. Testing Tools (`testing-tools/`)
- Automated accessibility testing
- WCAG compliance checks
- Multiple report formats

### 11. WCAG (`wcag/`)
- WCAG 2.1/2.2 guidelines
- Auto and manual checks
- Exemption management
- Scheduled scans

### 12. Niri Integration (`niri-integration/`)
- Native Niri IPC
- Accessibility keybindings
- Per-workspace settings
- Layer shell overlays

## Keybindings (Defaults)

| Feature | Binding |
|---------|---------|
| Screen Reader | `Super+Alt+S` |
| Magnifier | `Super+Alt+M` |
| On-Screen Keyboard | `Super+Alt+K` |
| High Contrast | `Super+Alt+H` |
| Large Cursor | `Super+Alt+L` |
| Sticky Keys | `Super+Alt+Shift+S` |
| Voice Control | `Super+Alt+V` |
| Braille | `Super+Alt+R` |
| Sign Language | `Super+Alt+J` |
| A11y Settings | `Super+Alt+,` |
| Quick Menu | `Super+Alt+/` |

## Requirements

- Linux with Wayland compositor (Niri, Hyprland, Sway, KWin, Mutter, Weston)
- AT-SPI2 (at-spi2-core, at-spi2-atk)
- Speech Dispatcher or espeak-ng
- GTK4 + libadwaita
- BRLTTY (braille)
- Orca (screen reader)
- magnus or wl-magnifier
- squeekboard or maliit
- Talon or Simon (voice control)

## Documentation

- [Configuration Guide](docs/CONFIGURATION.md)
- [WCAG Checklist](docs/WCAG_CHECKLIST.md)
- [API Reference](docs/README.md)

## Testing

```bash
# Run all tests
cargo test --workspace

# Run specific component tests
cargo test -p screen-reader
cargo test -p magnifier
# etc.

# Accessibility testing
a11y-daemon test run --suite wcag
a11y-daemon test wcag
```

## Contributing

1. Follow Rust style guidelines (`cargo fmt`, `cargo clippy`)
2. Add tests for new functionality
3. Update documentation
4. Ensure WCAG compliance for UI changes

## License

MIT OR Apache-2.0