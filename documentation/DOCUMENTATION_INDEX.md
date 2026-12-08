# RUSTOS Documentation Index

## Overview

This document provides a complete index of all RUSTOS documentation, organized by category and audience.

---

## User Documentation (Handbook)

| Document | Description | Audience |
|----------|-------------|----------|
| `handbook/INTRODUCTION.md` | What is RUSTOS, philosophy, features | New users |
| `handbook/INSTALLATION.md` | Installation guide (UEFI/BIOS, partitioning, filesystems) | New users |
| `handbook/PACKAGE_MANAGEMENT.md` | xbps usage: install, update, search, remove, verify | All users |
| `handbook/SERVICE_MANAGEMENT.md` | runit services: enable, disable, logs, custom services | All users |
| `handbook/NETWORK_CONFIGURATION.md` | NetworkManager, dhcpcd, WiFi, firewall, DNS | All users |
| `handbook/DESKTOP_ENVIRONMENT.md` | niri, waybar, yamiwall, foot, fuzzel, themes | Desktop users |
| `handbook/DESKTOP_CUSTOMIZATION.md` | Ricing, dotfiles, GTK/Qt theming, fonts | Power users |
| `handbook/SYSTEM_ADMINISTRATION.md` | Updates, backups, logs, performance, security | Sysadmins |
| `handbook/KERNEL_DEVELOPMENT.md` | Custom kernel, modules, parameters, debugging | Developers |
| `handbook/DRIVER_DEVELOPMENT.md` | Writing kernel drivers in Rust | Kernel devs |
| `handbook/PACKAGE_DEVELOPMENT.md` | xbps-src templates, building, CI/CD | Packagers |
| `handbook/CONTAINER_DEPLOYMENT.md` | Podman, Docker, distrobox, rootless | DevOps |
| `handbook/AUDIO_CONFIGURATION.md` | PipeWire, WirePlumber, Bluetooth, JACK | Desktop users |
| `handbook/SECURITY_HARDENING.md` | AppArmor, Landlock, secure boot, audit | Security-focused |
| `handbook/APPENDIX_COMMAND_REFERENCE.md` | Quick command reference | All users |
| `handbook/APPENDIX_TROUBLESHOOTING_FLOWCHARTS.md` | Mermaid flowcharts for common issues | All users |
| `handbook/APPENDIX_CONFIG_FILES.md` | Configuration file reference | All users |

---

## Migration Guides

| Guide | Source Distribution | Key Mappings |
|-------|---------------------|--------------|
| `migrations/from-arch-linux.md` | Arch Linux | pacman→xbps, systemd→runit, AUR→void-packages |
| `migrations/from-nixos.md` | NixOS | Declarative→Imperative, nix-shell→distrobox |
| `migrations/from-debian-ubuntu.md` | Debian/Ubuntu | apt→xbps, systemd→runit, .deb→.xbps |
| `migrations/from-fedora-rhel.md` | Fedora/RHEL | dnf→xbps, systemd→runit, SELinux→AppArmor |
| `migrations/from-alpine-linux.md` | Alpine Linux | apk→xbps, OpenRC→runit, BusyBox→GNU |
| `migrations/from-void-linux.md` | Void Linux | Compatible, additions only |
| `migrations/dual-boot-guide.md` | All | Windows/Linux dual-boot procedures |

---

## Reference Documentation

| Document | Type | Description |
|----------|------|-------------|
| `FAQ.md` | FAQ | 100+ common questions with solutions |
| `API_REFERENCE.md` | API | xbps-rs, runit-rs, udev-rs, niri IPC, waybar, yamiwall |
| `API_DOC_GENERATION.md` | Guide | Generating API docs from Rust doc comments |
| `mkiso-profile-guide.md` | Guide | Creating custom ISO profiles |
| `PACKAGE_DEVELOPMENT.md` | Guide | xbps template writing (in handbook) |
| `template.5.md` | Man page | xbps template format reference |
| `xbps.d.5.md` | Man page | Repository configuration format |

---

## Man Pages (xbps tools)

| Man Page | Section | Tool |
|----------|---------|------|
| `xbps-install.1.md` | 1 | Install/update packages |
| `xbps-remove.1.md` | 1 | Remove packages |
| `xbps-query.1.md` | 1 | Query package database |
| `xbps-rindex.1.md` | 1 | Repository index management |
| `xbps-create.1.md` | 1 | Create .xbps packages |
| `xbps-pkgdb.1.md` | 1 | Package database management |
| `xbps-reconfigure.1.md` | 1 | Reconfigure packages |
| `xbps-fetch.1.md` | 1 | Fetch package sources |
| `xbps-fbulk.1.md` | 1 | Bulk package building |
| `xbps-digest.1.md` | 1 | Package checksums |
| `xbps-dgraph.1.md` | 1 | Dependency graph |
| `xbps-checkvers.1.md` | 1 | Check upstream versions |
| `xbps-alternatives.1.md` | 1 | Alternatives system |
| `xbps-uchroot.1.md` | 1 | User chroot |
| `xbps-uhelper.1.md` | 1 | User helper |
| `xbps-uunshare.1.md` | 1 | User namespace unshare |

---

## Video Tutorial Scripts

| Video | Topic | Duration | Script |
|-------|-------|----------|--------|
| 1 | Installation Walkthrough | 15-20 min | `video-tutorial-scripts.md` |
| 2 | Package Management (xbps) | 10-12 min | `video-tutorial-scripts.md` |
| 3 | Service Management (runit) | 8-10 min | `video-tutorial-scripts.md` |
| 4 | Desktop Setup (niri/waybar) | 12-15 min | `video-tutorial-scripts.md` |
| 5 | Building Packages (xbps-src) | 15-20 min | `video-tutorial-scripts.md` |
| 6 | Kernel Development | 10-12 min | `video-tutorial-scripts.md` |
| 7 | Container Deployment | 8-10 min | `video-tutorial-scripts.md` |
| 8 | System Administration | 10-12 min | `video-tutorial-scripts.md` |

### Recording Pipeline

```
tutorials/
├── scripts/
│   ├── templates/          # Jinja2 script templates
│   └── *.j2                # Per-video scripts
├── recording/
│   ├── obs_setup.py        # OBS automation
│   └── post_process.py     # Video editing
├── narration/
│   └── tts_generator.py    # Text-to-speech narration
└── config/
    └── pipeline.yaml       # Pipeline configuration
```

---

## Development Documentation

| Document | Description |
|----------|-------------|
| `CONTRIBUTING.md` | RUSTOS contribution guide (new) |
| `CHANGELOG_GENERATOR.md` | Automated changelog generation (new) |
| `API_DOC_GENERATION.md` | API doc generation from Rust (new) |
| `METHODOLOGY.md` | Development methodology |
| `RUSTOS_1.0_SPEC.md` | 1.0 specification |

---

## Building Documentation

### Handbook (mdBook)

```bash
cd documentation/handbook

# Install mdBook and mermaid
cargo install mdbook mdbook-mermaid

# Build
mdbook build

# Serve with live reload
mdbook serve --open

# Output: book/
```

### Man Pages

```bash
# Convert markdown to roff (requires pandoc)
pandoc -s -t man man/man1/xbps-install.1.md -o xbps-install.1
pandoc -s -t man man/man5/template.5.md -o template.5

# Install
sudo cp *.1 /usr/share/man/man1/
sudo cp *.5 /usr/share/man/man5/
mandb
```

### API Documentation

```bash
# Generate from Rust source
cd xbps-rs
cargo doc --workspace --all-features --document-private-items

# Open
cargo doc --open

# Deploy (GitHub Pages)
# See API_DOC_GENERATION.md for CI/CD setup
```

---

## Documentation Standards

### Writing Style

- **Audience**: Intermediate Linux users (assume CLI familiarity)
- **Tone**: Direct, practical, command-focused
- **Structure**: Problem → Solution → Explanation
- **Formatting**:
  - Code blocks for all commands
  - Tables for comparisons
  - Mermaid for flowcharts
  - Bold for emphasis, `code` for inline commands

### Markdown Conventions

```markdown
# H1: Page title only once

## H2: Major sections

### H3: Subsections

**Bold** for UI elements, key terms
`code` for inline commands, paths, packages
`code blocks` for multi-line commands

| Tables | for | comparisons |
|--------|-----|-------------|

> **Note**: Important information
> 
> **Warning**: Potential issues
```

### Mermaid Flowcharts

```mermaid
flowchart TD
    A[Problem] --> B{Decision}
    B -->|Yes| C[Solution 1]
    B -->|No| D[Solution 2]
    C --> E[Success]
    D --> E
    
    style A fill:#f99
    style E fill:#9f9
```

---

## Maintenance Checklist

### Per Release

- [ ] Update version numbers in all docs
- [ ] Generate new API docs
- [ ] Update migration guides for new features
- [ ] Verify all man pages render correctly
- [ ] Update video scripts for new installer
- [ ] Generate changelog (see CHANGELOG_GENERATOR.md)

### Ongoing

- [ ] Review FAQ for new common issues
- [ ] Update package management for xbps changes
- [ ] Keep migration guides current with upstream
- [ ] Validate troubleshooting flowcharts
- [ ] Check external links (use link checker)

---

## Contributing to Documentation

See [CONTRIBUTING.md](CONTRIBUTING.md#documentation-contributions) for guidelines.

### Quick Start

```bash
# 1. Fork and clone
gh repo fork rustos/rustos --clone
cd rustos

# 2. Edit documentation
$EDITOR documentation/handbook/INSTALLATION.md

# 3. Build and verify
cd documentation/handbook
mdbook build
mdbook serve --open

# 4. Submit PR
git add .
git commit -m "docs(handbook): clarify UEFI partitioning"
git push origin my-branch
gh pr create
```

---

## Statistics

| Category | Files | Lines (approx) |
|----------|-------|----------------|
| Handbook chapters | 16 | 15,000+ |
| Migration guides | 7 | 10,000+ |
| Man pages | 17 | 5,000+ |
| Video scripts | 8 | 8,000+ |
| API reference | 1 | 3,000+ |
| FAQ | 1 | 2,000+ |
| Guides (mkiso, etc.) | 3 | 5,000+ |
| **Total** | **53+** | **48,000+** |

---

*Last Updated: 2026-12-08*
*Version: 1.0*