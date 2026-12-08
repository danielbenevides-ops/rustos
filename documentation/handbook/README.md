# RUSTOS Handbook

Comprehensive documentation for RUSTOS - a progressive Rust reconstruction of Void Linux.

## Contents

| File | Description |
|------|-------------|
| `INTRODUCTION.md` | Project overview, goals, architecture, methodology |
| `INSTALLATION.md` | ISO creation, installation methods, post-install |
| `PACKAGE_MANAGEMENT.md` | XBPS usage, repositories, templates, xbps-src |
| `SYSTEM_ADMINISTRATION.md` | runit services, udevd, dhcpcd, networking |
| `DESKTOP_ENVIRONMENT.md` | niri, waybar, yamiwall, theming |
| `DEVELOPMENT.md` | Building from source, contributing, kernel development |
| `KERNEL_DEVELOPMENT.md` | Rust-for-Linux, kernel modules, configuration |
| `API_REFERENCE.md` | XBPS library API, internal interfaces |
| `TROUBLESHOOTING.md` | Common issues, debug procedures |
| `MIGRATION.md` | From Void Linux, Arch, Debian, Fedora, NixOS, Alpine |

## Building Documentation

### Prerequisites

```bash
# Rust tools
cargo install mdbook
cargo install mdbook-mermaid

# Pandoc + LaTeX (for PDF)
# Ubuntu/Debian:
sudo apt install pandoc texlive-xetex texlive-fonts-recommended texlive-latex-extra

# Arch:
sudo pacman -S pandoc texlive-xetex texlive-fonts-recommended

# Fedora:
sudo dnf install pandoc texlive-xetex texlive-fonts-recommended

# Mermaid CLI (for diagrams in PDF)
npm install -g @mermaid-js/mermaid-cli
```

### Build Commands

```bash
# Build HTML (default)
./build.sh html

# Build PDF
./build.sh pdf

# Build both
./build.sh all

# Serve locally with live reload
./build.sh serve

# Clean build artifacts
./build.sh clean

# Check dependencies
./build.sh deps
```

### Output Locations

- **HTML**: `../book/` (open `index.html` in browser)
- **PDF**: `../pdf/rustos-handbook.pdf`

## Documentation Structure

```
handbook/
├── book.toml              # mdbook configuration
├── SUMMARY.md             # Table of contents for mdbook
├── custom.css             # Custom styles for HTML output
├── pandoc-template.latex  # LaTeX template for PDF output
├── build.sh               # Build script
├── favicon.svg            # Favicon
├── INTRODUCTION.md
├── INSTALLATION.md
├── PACKAGE_MANAGEMENT.md
├── SYSTEM_ADMINISTRATION.md
├── DESKTOP_ENVIRONMENT.md
├── DEVELOPMENT.md
├── KERNEL_DEVELOPMENT.md
├── API_REFERENCE.md
├── TROUBLESHOOTING.md
└── MIGRATION.md
```

## Features

- **Mermaid Diagrams**: Architecture diagrams rendered in both HTML and PDF
- **Syntax Highlighting**: Code blocks with Rust, KDL, TOML, JSON, Bash highlighting
- **Tables**: Formatted command references, package mappings, configuration tables
- **Cross-references**: Internal links between chapters
- **Responsive HTML**: Works on desktop and mobile
- **Print-ready PDF**: Professional layout with TOC, LOF, LOL, glossary

## Contributing

1. Edit the relevant `.md` file
2. Follow the existing style and formatting
3. Run `./build.sh html` to preview changes
4. Submit PR

### Style Guide

- Use **Mermaid** for architecture diagrams
- Use **tables** for command references and mappings
- Use **code blocks** with language tags for all code
- Use **admonition-style** notes for important information
- Keep lines under 120 characters where possible

## License

Documentation: CC-BY-SA 4.0
Code examples: MIT OR Apache-2.0

---

*Part of the RUSTOS project - Progressive Rust reconstruction of Void Linux*