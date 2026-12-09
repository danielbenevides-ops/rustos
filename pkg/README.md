# Portable Package Format

A comprehensive, portable package format system for Linux with support for multiple formats, sandboxing, atomic updates, and desktop integration.

## Features

### Package Formats
- **AppImage-like** - SquashFS-based single-file executables with desktop integration
- **Flatpak-like** - OSTree-based runtime with bubblewrap sandboxing
- **Snap-like** - SquashFS with Landlock + seccomp confinement
- **XBPS** - Native Void Linux package format with conversion tools
- **Portable** - Unified format combining best features

### Core Capabilities
- **Repository Index** - SHA256/Blake3 hashes with Ed25519 signatures
- **Delta Updates** - bsdiff/courgette binary diffs for efficient updates
- **Atomic Updates** - A/B partition layout with bootloader integration
- **Rollback Support** - Automatic and manual rollback with health checks
- **Sandbox Profiles** - Network, filesystem, and IPC isolation
- **Desktop Integration** - .desktop files, MIME types, icons, themes
- **Single Binary Installer** - No root required for user installations

## Architecture

```
portable-pkg/
├── portable-core          # Shared types, traits, and utilities
├── portable-appimage      # AppImage format support
├── portable-flatpak       # Flatpak/OSTree format support
├── portable-snap          # Snap format with Landlock/seccomp
├── portable-xbps          # XBPS format and conversion
├── portable-repo          # Repository management
├── portable-delta         # Delta updates (bsdiff/courgette)
├── portable-atomic        # Atomic A/B updates
├── portable-sandbox       # Sandbox profiles and runners
├── portable-desktop       # Desktop integration
├── portable-installer     # High-level installer
└── portable-cli           # Command-line interface
```

## Building

```bash
cd portable-pkg
cargo build --release --workspace
```

## Usage

### Install a package
```bash
portable install myapp.portable
portable install myapp.flatpak
portable install myapp.snap
portable install myapp.appimage
```

### Repository management
```bash
portable repo add myrepo https://example.com/repo
portable repo update
portable repo sync myrepo
```

### Delta updates
```bash
portable delta old.appimage new.appimage -o update.delta
portable apply-delta old.appimage update.delta -o new.appimage
```

### Sandboxing
```bash
portable sandbox run desktop ./myapp --arg1 --arg2
portable sandbox create myprofile --preset development
```

### Desktop integration
```bash
portable desktop install myapp
portable desktop generate "My App" "./myapp" --icon myicon --categories "Utility;"
```

## Sandbox Profiles

- **minimal** - No network, read-only system dirs
- **desktop** - Standard desktop app (network, X11/Wayland, home)
- **network-only** - Network access, minimal filesystem
- **development** - Broad access for development tools
- **gaming** - GPU access, input devices, networking

## Security

- All packages signed with Ed25519
- Repository indexes signed
- Sandbox enforcement via Landlock (filesystem) + seccomp (syscalls)
- Capability dropping
- Namespace isolation (user, pid, net, ipc, uts, cgroup)

## License

MIT OR Apache-2.0