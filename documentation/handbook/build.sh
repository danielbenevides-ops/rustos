#!/bin/bash
# Build script for RUSTOS Handbook
# Generates HTML (via mdbook) and PDF (via pandoc)

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
HANDBOOK_DIR="$SCRIPT_DIR"
BOOK_DIR="$SCRIPT_DIR/../book"
PDF_DIR="$SCRIPT_DIR/../pdf"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warning() { echo -e "${YELLOW}[WARNING]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

# Check dependencies
check_deps() {
    local missing=()
    
    command -v mdbook >/dev/null 2>&1 || missing+=("mdbook")
    command -v pandoc >/dev/null 2>&1 || missing+=("pandoc")
    command -v mmdc >/dev/null 2>&1 || missing+=("mermaid-cli (mmdc)")
    command -v xelatex >/dev/null 2>&1 || missing+=("xelatex (TeX Live)")
    
    if [ ${#missing[@]} -gt 0 ]; then
        log_error "Missing dependencies: ${missing[*]}"
        echo "Install with:"
        echo "  cargo install mdbook"
        echo "  cargo install mdbook-mermaid"
        echo "  sudo apt/pacman/dnf install pandoc texlive-xetex texlive-fonts-recommended"
        echo "  npm install -g @mermaid-js/mermaid-cli"
        return 1
    fi
    
    log_success "All dependencies found"
    return 0
}

# Build HTML with mdbook
build_html() {
    log_info "Building HTML with mdbook..."
    
    cd "$HANDBOOK_DIR"
    
    # Clean previous build
    rm -rf "$BOOK_DIR"
    
    # Build
    mdbook build
    
    if [ -d "$BOOK_DIR" ]; then
        log_success "HTML built at $BOOK_DIR"
        
        # Copy custom assets
        cp custom.css "$BOOK_DIR/" 2>/dev/null || true
        cp favicon.ico "$BOOK_DIR/" 2>/dev/null || true
        
        # Show size
        du -sh "$BOOK_DIR"
    else
        log_error "HTML build failed"
        return 1
    fi
}

# Generate mermaid SVGs for PDF
generate_mermaid_svgs() {
    log_info "Generating mermaid diagrams for PDF..."
    
    local mmd_dir="$HANDBOOK_DIR/mermaid-svgs"
    mkdir -p "$mmd_dir"
    
    # Extract mermaid blocks from markdown files
    for md_file in "$HANDBOOK_DIR"/*.md; do
        local base=$(basename "$md_file" .md)
        local count=0
        
        # Use awk to extract mermaid blocks
        awk '
            /^```mermaid/ { in_block=1; count++; next }
            /^```/ && in_block { in_block=0; next }
            in_block { print > "'"$mmd_dir"'/'"$base"'_" count ".mmd" }
        ' "$md_file"
    done
    
    # Convert each .mmd to .svg
    for mmd_file in "$mmd_dir"/*.mmd; do
        [ -f "$mmd_file" ] || continue
        
        local svg_file="${mmd_file%.mmd}.svg"
        log_info "  Converting $(basename "$mmd_file")"
        
        if mmdc -i "$mmd_file" -o "$svg_file" -b transparent -t dark 2>/dev/null; then
            log_success "    -> $(basename "$svg_file")"
        else
            log_warning "    Failed to convert $(basename "$mmd_file")"
        fi
    done
}

# Build PDF with pandoc
build_pdf() {
    log_info "Building PDF with pandoc..."
    
    cd "$HANDBOOK_DIR"
    
    # Generate mermaid SVGs first
    generate_mermaid_svgs
    
    # Create combined markdown for pandoc
    local combined_md="$HANDBOOK_DIR/combined.md"
    log_info "Creating combined markdown..."
    
    # Start with title page content
    cat > "$combined_md" << 'EOF'
---
title: "RUSTOS Handbook"
subtitle: "Progressive Rust Reconstruction of Void Linux"
author: "RUSTOS Team"
date: "2026-12-07"
version: "1.0 (Draft)"
geometry: "top=25mm,bottom=25mm,left=20mm,right=20mm"
fontsize: 11pt
documentclass: book
classoption: a4paper
toc: true
toc-depth: 2
lof: true
lot: true
lol: true
numbersections: true
linkcolor: "#E06C75"
urlcolor: "#61AFEF"
citecolor: "#98C379"
---

\frontmatter

\title{RUSTOS Handbook}
\subtitle{Progressive Rust Reconstruction of Void Linux}
\author{RUSTOS Team}
\date{2026-12-07}
\maketitle

\cleardoublepage
\tableofcontents
\cleardoublepage

\lstlistoflistings
\cleardoublepage

\mainmatter
EOF
    
    # Append each chapter in order
    local chapters=(
        "INTRODUCTION.md"
        "INSTALLATION.md"
        "PACKAGE_MANAGEMENT.md"
        "SYSTEM_ADMINISTRATION.md"
        "DESKTOP_ENVIRONMENT.md"
        "DEVELOPMENT.md"
        "KERNEL_DEVELOPMENT.md"
        "DRIVER_DEVELOPMENT.md"
        "PACKAGE_DEVELOPMENT.md"
        "DESKTOP_CUSTOMIZATION.md"
        "CONTAINER_DEPLOYMENT.md"
        "NETWORK_CONFIGURATION.md"
        "AUDIO_CONFIGURATION.md"
        "SECURITY_HARDENING.md"
        "API_REFERENCE.md"
        "TROUBLESHOOTING.md"
        "MIGRATION.md"
    )
    
    for chapter in "${chapters[@]}"; do
        if [ -f "$HANDBOOK_DIR/$chapter" ]; then
            log_info "  Adding $chapter"
            
            # Add chapter break
            echo "" >> "$combined_md"
            echo "\\cleardoublepage" >> "$combined_md"
            echo "" >> "$combined_md"
            
            # Process file: replace mermaid blocks with SVG includes
            awk '
                /^```mermaid/ {
                    in_block=1
                    count++
                    gsub(/```mermaid/, "", $0)
                    print "\\begin{figure}[H]"
                    print "\\centering"
                    print "\\includesvg[width=\\textwidth]{mermaid-svgs/'$(basename "$chapter" .md)'_" count ".svg}"
                    print "\\caption{Architecture diagram}"
                    print "\\end{figure}"
                    next
                }
                /^```/ && in_block {
                    in_block=0
                    next
                }
                in_block { next }
                { print }
            ' "$HANDBOOK_DIR/$chapter" >> "$combined_md"
        fi
    done
    
    # Add appendix chapters (process through same pipeline as main chapters)
    local appendices=(
        "APPENDIX_COMMAND_REFERENCE.md"
        "APPENDIX_CONFIG_FILES.md"
        "APPENDIX_TROUBLESHOOTING_FLOWCHARTS.md"
    )
    
    for appendix in "${appendices[@]}"; do
        if [ -f "$HANDBOOK_DIR/$appendix" ]; then
            log_info "  Adding appendix $appendix"
            
            echo "" >> "$combined_md"
            echo "\\cleardoublepage" >> "$combined_md"
            echo "" >> "$combined_md"
            
            awk '
                /^```mermaid/ {
                    in_block=1
                    count++
                    gsub(/```mermaid/, "", $0)
                    print "\\begin{figure}[H]"
                    print "\\centering"
                    print "\\includesvg[width=\\textwidth]{mermaid-svgs/'$(basename "$appendix" .md)'_" count ".svg}"
                    print "\\caption{Diagram}"
                    print "\\end{figure}"
                    next
                }
                /^```/ && in_block {
                    in_block=0
                    next
                }
                in_block { next }
                { print }
            ' "$HANDBOOK_DIR/$appendix" >> "$combined_md"
        fi
    done
    
    # Add static appendix content
    cat >> "$combined_md" << 'EOF'

\appendix
\chapter{References}
\section{RUSTOS Specifications}
\begin{itemize}
    \item RUSTOS 1.0 Specification
    \item Architecture Document
    \item Methodology (Evolution Engine)
    \item Reconstruction Status
    \item Component Inventory
\end{itemize}

\section{External References}
\begin{itemize}
    \item Rust-for-Linux: \url{https://github.com/Rust-for-Linux/linux}
    \item XBPS Manual: \url{https://github.com/void-linux/xbps}
    \item runit Documentation: \url{http://smarden.org/runit/}
    \item niri Documentation: \url{https://github.com/YaLTeR/niri}
    \item waybar Wiki: \url{https://github.com/Alexays/Waybar/wiki}
\end{itemize}

\chapter{Glossary}
\begin{description}
    \item[XBPS] X Binary Package System - Void Linux package manager
    \item[runit] Supervision-based init system (PID 1)
    \item[eudev] Gentoo fork of udev for device management
    \item[dracut] Initramfs generation tool
    \item[niri] Scrollable-tiling Wayland compositor
    \item[waybar] Highly customizable Wayland status bar
    \item[yamiwall] Wallpaper daemon for Wayland
    \item[Rust-for-Linux] Project adding Rust support to Linux kernel
    \item[CalVer] Calendar Versioning (YYYY.MM.MICRO)
    \item[REA] Reverse Engineering Assistant
    \item[NIM] NVIDIA Inference Microservices
\end{description}
EOF
    
    # Build PDF
    mkdir -p "$PDF_DIR"
    
    log_info "Running pandoc (this may take a while)..."
    
    pandoc "$combined_md" \
        --from markdown+raw_tex+fenced_code_blocks+fenced_code_attributes+tables \
        --to pdf \
        --template=pandoc-template.latex \
        --pdf-engine=xelatex \
        --resource-path="$HANDBOOK_DIR:$HANDBOOK_DIR/mermaid-svgs" \
        --listings \
        --number-sections \
        --toc \
        --toc-depth=2 \
        -o "$PDF_DIR/rustos-handbook.pdf" \
        2>&1 | tail -20
    
    if [ -f "$PDF_DIR/rustos-handbook.pdf" ]; then
        log_success "PDF built at $PDF_DIR/rustos-handbook.pdf"
        ls -lh "$PDF_DIR/rustos-handbook.pdf"
    else
        log_error "PDF build failed"
        return 1
    fi
    
    # Cleanup
    rm -f "$combined_md"
}

# Serve HTML locally
serve_html() {
    log_info "Starting mdbook serve on http://localhost:3000"
    cd "$HANDBOOK_DIR"
    mdbook serve --open
}

# Clean build artifacts
clean() {
    log_info "Cleaning build artifacts..."
    rm -rf "$BOOK_DIR"
    rm -rf "$PDF_DIR"
    rm -rf "$HANDBOOK_DIR/mermaid-svgs"
    rm -f "$HANDBOOK_DIR/combined.md"
    log_success "Cleaned"
}

# Main
main() {
    case "${1:-html}" in
        html)
            check_deps && build_html
            ;;
        pdf)
            check_deps && build_pdf
            ;;
        all)
            check_deps && build_html && build_pdf
            ;;
        serve)
            check_deps && serve_html
            ;;
        clean)
            clean
            ;;
        deps)
            check_deps
            ;;
        *)
            echo "Usage: $0 {html|pdf|all|serve|clean|deps}"
            echo ""
            echo "  html  - Build HTML with mdbook (default)"
            echo "  pdf   - Build PDF with pandoc"
            echo "  all   - Build both HTML and PDF"
            echo "  serve - Serve HTML locally with live reload"
            echo "  clean - Remove build artifacts"
            echo "  deps  - Check dependencies"
            exit 1
            ;;
    esac
}

main "$@"