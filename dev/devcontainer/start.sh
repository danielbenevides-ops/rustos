#!/bin/bash
# rustOS devcontainer start script
# Runs every time the container starts

set -e

echo "Starting rustOS development environment..."

# Update package database
sudo xbps-install -Sy >/dev/null 2>&1 &

# Check for updates to installed tools
if command -v cargo &> /dev/null; then
    # Update cargo tools in background
    cargo install --list | grep -E '^(cargo-audit|cargo-outdated|cargo-tree|cargo-watch|cargo-expand|cargo-llvm-cov|cargo-nextest|flamegraph)' | while read -r line; do
        tool=$(echo "$line" | awk '{print $1}')
        cargo install "$tool" >/dev/null 2>&1 &
    done
fi

# Print welcome message
cat << 'EOF'

┌─────────────────────────────────────────────────────────────┐
│                    rustOS Development                        │
├─────────────────────────────────────────────────────────────┤
│  Language Support:                                           │
│    • Rust (rust-analyzer, clippy, rustfmt)                  │
│    • C/C++ (clangd, clang-format, clang-tidy)               │
│    • Go (gopls, golangci-lint)                              │
│    • Python (pylance, ruff, mypy, pytest)                   │
│    • Zig (zig, zls)                                         │
│    • Lua (lua-language-server)                              │
│                                                              │
│  Build Systems:                                              │
│    • Cargo, Meson, CMake, Make, Zig, Go                     │
│                                                              │
│  Package Management:                                         │
│    • xbps-src (Void Linux package builder)                  │
│                                                              │
│  Development Tools:                                          │
│    • Git hooks (pre-commit, commitlint, conventional)       │
│    • Debugging (CodeLLDB, GDB, Delve)                       │
│    • Shell (starship, zoxide, direnv, fzf)                  │
│                                                              │
│  Quick Commands:                                             │
│    cb, cbr, ct, cc, cf  - Cargo build/test/lint/fmt         │
│    mb, mt               - Meson build/test                  │
│    gb, gt, gv           - Go build/test/vet                 │
│    pb, pt               - Python build/test                 │
│    zb, zt               - Zig build/test                    │
│    xbps-build           - Build XBPS package                │
│                                                              │
│  Configuration:                                              │
│    ~/.config/niri/config.kdl    - Niri compositor           │
│    ~/.config/waybar/config.jsonc - Waybar status bar        │
│    /etc/runit/                - Runit services              │
│                                                              │
└─────────────────────────────────────────────────────────────┘

EOF

# Source bashrc to get aliases
source ~/.bashrc 2>/dev/null || true

echo "Ready to develop! 🦀"