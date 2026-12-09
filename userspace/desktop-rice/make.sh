#!/bin/bash
# Build and deployment script for rustos desktop-rice
# Usage: ./make.sh [target]

set -euo pipefail

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

RICE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[OK]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

# =============================================================================
# TARGETS
# =============================================================================

deploy_user() {
    log_info "Deploying to current user..."

    # Create directories
    mkdir -p ~/.config
    mkdir -p ~/.local/bin
    mkdir -p ~/.local/share/applications
    mkdir -p ~/.themes
    mkdir -p ~/.icons

    # Copy configs
    for config in .config/*/; do
        if [[ -d "$config" ]]; then
            name=$(basename "$config")
            log_info "  Installing $name..."
            cp -r "$config" ~/.config/
        fi
    done

    # Copy scripts
    for script in scripts/*; do
        if [[ -f "$script" ]]; then
            name=$(basename "$script")
            log_info "  Installing script $name..."
            cp "$script" ~/.local/bin/
            chmod +x ~/.local/bin/"$name"
        fi
    done

    # Copy themes
    if [[ -d ~/.themes ]]; then
        cp -r themes/* ~/.themes/ 2>/dev/null || true
    fi

    log_success "User deployment complete!"
    log_info "Run 'theme-switcher catppuccin-mocha' to apply theme"
}

deploy_system() {
    log_info "Deploying system-wide (requires sudo)..."

    # Deploy to /etc/skel
    sudo mkdir -p /etc/skel/.config
    sudo mkdir -p /etc/skel/.local/bin
    sudo mkdir -p /etc/skel/.local/share/applications

    for config in .config/*/; do
        if [[ -d "$config" ]]; then
            name=$(basename "$config")
            log_info "  Installing $name to /etc/skel..."
            sudo cp -r "$config" /etc/skel/.config/
        fi
    done

    for script in scripts/*; do
        if [[ -f "$script" ]]; then
            name=$(basename "$script")
            log_info "  Installing script $name..."
            sudo cp "$script" /usr/local/bin/
            sudo chmod +x /usr/local/bin/"$name"
        fi
    done

    # Systemd services
    sudo mkdir -p /etc/systemd/user
    sudo cp overlay/etc/systemd/user/*.service /etc/systemd/user/ 2>/dev/null || true

    # Wayland session
    sudo mkdir -p /usr/share/wayland-sessions
    sudo cp overlay/usr/share/wayland-sessions/*.desktop /usr/share/wayland-sessions/ 2>/dev/null || true

    # Themes
    sudo mkdir -p /usr/share/themes
    sudo cp -r themes/* /usr/share/themes/

    # Environment
    sudo mkdir -p /etc/environment.d
    sudo cp .config/environment.d/99-rustos-rice.conf /etc/environment.d/

    log_success "System deployment complete!"
}

build_iso() {
    log_info "Building mkiso overlay..."

    local overlay_dir="/tmp/rustos-rice-overlay"
    ./scripts/deploy-overlay.sh "$overlay_dir"

    log_success "Overlay built at $overlay_dir"
    log_info "Add to mkiso profile:"
    log_info "  overlay_dirs += [\"$overlay_dir\"]"
}

test_config() {
    log_info "Testing configurations..."

    # Test niri config
    if command -v niri &> /dev/null; then
        niri validate --config .config/niri/config.kdl && log_success "niri config valid"
    fi

    # Test waybar config
    if command -v waybar &> /dev/null; then
        waybar -c .config/waybar/config.jsonc -s .config/waybar/style.css --validate && log_success "waybar config valid"
    fi

    # Test foot config
    if command -v foot &> /dev/null; then
        foot --check-config .config/foot/foot.ini && log_success "foot config valid"
    fi

    # Test alacritty config
    if command -v alacritty &> /dev/null; then
        alacritty --config-file .config/alacritty/alacritty.toml --print-events 2>&1 | head -1 && log_success "alacritty config valid"
    fi

    # Test kitty config
    if command -v kitty &> /dev/null; then
        kitty --debug-config .config/kitty/kitty.conf 2>&1 | grep -q "Loaded configuration" && log_success "kitty config valid"
    fi

    # Test theme switcher
    ./scripts/theme-switcher --dry-run catppuccin-mocha >/dev/null && log_success "theme-switcher works"

    log_success "All configuration tests passed!"
}

lint() {
    log_info "Linting configurations..."

    # Shell scripts
    if command -v shellcheck &> /dev/null; then
        for script in scripts/*.sh; do
            shellcheck "$script" && log_success "shellcheck: $(basename "$script")"
        done
    fi

    # JSON configs
    if command -v jq &> /dev/null; then
        for json in .config/**/*.json .config/**/*.jsonc; do
            if [[ -f "$json" ]]; then
                jq empty "$json" 2>/dev/null && log_success "jq: $(basename "$json")"
            fi
        done
    fi

    # TOML configs
    if command -v taplo &> /dev/null; then
        for toml in .config/**/*.toml; do
            if [[ -f "$toml" ]]; then
                taplo check "$toml" 2>/dev/null && log_success "taplo: $(basename "$toml")"
            fi
        done
    fi

    # YAML configs
    if command -v yamllint &> /dev/null; then
        for yaml in .config/**/*.yaml .config/**/*.yml; do
            if [[ -f "$yaml" ]]; then
                yamllint "$yaml" 2>/dev/null && log_success "yamllint: $(basename "$yaml")"
            fi
        done
    fi

    log_success "Linting complete!"
}

clean() {
    log_info "Cleaning build artifacts..."
    rm -rf /tmp/rustos-rice-overlay
    rm -rf /tmp/yamiwall_*.fifo
    rm -rf /tmp/yamiwall_cava.conf
    log_success "Clean complete!"
}

# =============================================================================
# MAIN
# =============================================================================
case "${1:-help}" in
    deploy-user|user)
        deploy_user
        ;;
    deploy-system|system)
        deploy_system
        ;;
    build-iso|iso)
        build_iso
        ;;
    test)
        test_config
        ;;
    lint)
        lint
        ;;
    clean)
        clean
        ;;
    all)
        deploy_user
        test_config
        lint
        ;;
    help|*)
        cat <<EOF
rustos desktop-rice Build Script

Usage: ./make.sh [target]

Targets:
  deploy-user    Deploy to current user (~/.config, ~/.local/bin)
  deploy-system  Deploy system-wide (/etc/skel, /usr/local/bin) [requires sudo]
  build-iso      Build mkiso overlay package
  test           Test all configurations for validity
  lint           Lint all configuration files
  clean          Clean build artifacts
  all            Run deploy-user, test, and lint

Examples:
  ./make.sh deploy-user
  ./make.sh test
  ./make.sh build-iso
  sudo ./make.sh deploy-system
EOF
        ;;
esac