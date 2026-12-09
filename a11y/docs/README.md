# RustOS Accessibility Subsystem

Comprehensive accessibility support for RustOS, integrated with Niri/Wayland.

## Features

### 1. Screen Reader (Orca, Speech Dispatcher)
- Full Orca integration with AT-SPI
- Speech Dispatcher for text-to-speech
- Multiple voice engines (espeak-ng, Piper, Festival, Flite)
- Braille output support
- Focus/caret tracking and announcement
- Say-all functionality

### 2. Magnifier (magnus, wl-magnifier)
- Fullscreen, lens, and docked modes
- Configurable zoom levels (1x - 16x)
- Follow mouse, focus, or caret
- Color enhancement (invert, high contrast, grayscale)
- Crosshair and lens overlays
- Smooth panning and transitions

### 3. On-Screen Keyboard (squeekboard, maliit)
- Multiple layouts (QWERTY, DVORAK, custom)
- Word prediction and swipe typing
- Emoji, clipboard, and shortcuts panels
- Haptic and sound feedback
- Customizable themes and sizes
- Voice input integration

### 4. High Contrast Themes (GTK, Qt, Wayland)
- Multiple built-in themes (Standard, Inverse, Large Print, Yellow/Black, Green/Black)
- Custom color configuration
- Per-application targeting (GTK, Qt, Wayland, X11, Terminal, Browser, Office)
- Automatic detection and switching

### 5. Large Cursor / Cursor Themes
- Adjustable cursor size (16-128px)
- Large cursor toggle
- Custom cursor colors
- Animation control (blink rate, timeout)
- Theme switching

### 6. Sticky Keys, Slow Keys, Bounce Keys
- Sticky keys with double-press locking
- Slow keys with configurable delay
- Bounce keys with repeat filtering
- Mouse keys (numpad navigation)
- Toggle keys audio feedback
- 5x Shift/Alt activation

### 7. Voice Control (Talon, Simon)
- Multiple engines (Talon, Simon, Vosk, Whisper)
- Wake word detection
- Custom voice commands
- Dictation with auto-punctuation
- Push-to-talk and continuous modes
- Noise suppression and VAD

### 8. Braille Display (BRLTTY)
- Auto-detection of USB/Serial devices
- Multiple translation tables and grades
- Configurable display parameters (cells, dots, firmness)
- Backlight and vibration support
- Pan/navigation controls

### 9. Sign Language Avatar (Jester)
- 3D animated avatar
- Multiple skin tones and clothing styles
- ASL and other sign languages
- Fingerspelling, numbers, punctuation
- Adjustable speed and replay
- Text overlay support

### 10. Testing Tools (accerciser, at-spi2-core)
- Automated accessibility testing
- WCAG compliance checking
- Multiple test suites (WCAG, Screen Reader, Magnifier, Keyboard)
- HTML/JSON/Markdown reports
- Integration with Dogtail and LDTP

### 11. WCAG Compliance Checklist
- WCAG 2.1/2.2 guidelines (A, AA, AAA)
- Automatic and manual checks
- Exemption management
- Scheduled compliance scans
- Detailed violation reporting

### 12. Niri/Wayland Integration
- Native Niri IPC communication
- Accessibility keybindings
- Workspace/window focus announcements
- Per-workspace accessibility settings
- Layer shell overlays for a11y UI
- Virtual keyboard and pointer support

## Architecture

```
a11y-core/          # Core library with traits, types, events, config
├── screen-reader/  # Orca + Speech Dispatcher
├── magnifier/      # magnus + wl-magnifier
├── onscreen-keyboard/  # squeekboard + maliit
├── high-contrast/  # GTK/Qt/Wayland themes
├── cursor-themes/  # Cursor management
├── sticky-keys/    # AccessX features
├── voice-control/  # Talon/Simon/Vosk/Whisper
├── braille/        # BRLTTY
├── sign-language/  # Jester avatar
├── testing-tools/  # accerciser, at-spi-inspector
├── wcag/           # Compliance checker
├── niri-integration/  # Niri compositor IPC
└── a11y-daemon/    # Main daemon binary
```

## Configuration

Configuration file: `~/.config/rustos/a11y.toml`

See [Configuration Guide](CONFIGURATION.md) for details.

## Quick Start

```bash
# Build
cargo build --release --workspace

# Run daemon
cargo run --bin a11y-daemon -- start --foreground

# Or install and run as service
sudo cargo install --path a11y-daemon
systemctl --user enable --now a11y-daemon
```

## Keybindings (Default)

| Action | Binding |
|--------|---------|
| Toggle Screen Reader | `Super+Alt+S` |
| Toggle Magnifier | `Super+Alt+M` |
| Toggle On-Screen Keyboard | `Super+Alt+K` |
| Toggle High Contrast | `Super+Alt+H` |
| Toggle Large Cursor | `Super+Alt+L` |
| Toggle Sticky Keys | `Super+Alt+Shift+S` |
| Toggle Voice Control | `Super+Alt+V` |
| Toggle Braille | `Super+Alt+R` |
| Toggle Sign Language | `Super+Alt+J` |
| Open A11y Settings | `Super+Alt+,` |
| A11y Quick Menu | `Super+Alt+/` |

## Requirements

- Linux with Wayland (Niri, Hyprland, Sway, KWin, Mutter, Weston)
- AT-SPI2 (at-spi2-core, at-spi2-atk)
- Speech Dispatcher or espeak-ng
- GTK4 + libadwaita
- BRLTTY (for braille)
- Orca (for screen reader)
- magnus or wl-magnifier
- squeekboard or maliit
- Talon or Simon (for voice control)

## Development

```bash
# Run tests
cargo test --workspace

# Check formatting
cargo fmt --check

# Lint
cargo clippy --workspace -- -D warnings
```

## License

MIT OR Apache-2.0