#!/usr/bin/env bash
# rustOS devcontainer post-start script
# Runs every time the container starts

set -euo pipefail

echo "🚀 Starting rustOS development environment..."

# Update cargo registry
echo "Updating cargo registry..."
cargo fetch --locked 2>/dev/null || true

# Update git remotes
if [ -d "/workspaces/rustos/.git" ]; then
    echo "Fetching git remotes..."
    cd /workspaces/rustos && git fetch --all --prune 2>/dev/null || true
fi

# Check for updates
if command -v rustup &> /dev/null; then
    echo "Checking for Rust updates..."
    rustup check 2>/dev/null || true
fi

# Start services if needed
if command -v dbus-daemon &> /dev/null; then
    if ! pgrep -x "dbus-daemon" > /dev/null; then
        echo "Starting D-Bus..."
        sudo dbus-daemon --system --fork 2>/dev/null || true
    fi
fi

if command -v seatd &> /dev/null; then
    if ! pgrep -x "seatd" > /dev/null; then
        echo "Starting seatd..."
        sudo seatd -g video 2>/dev/null || true
    fi
fi

# Display system info
echo ""
echo "📋 Environment Info:"
echo "   Rust: $(rustc --version 2>/dev/null || echo 'not installed')"
echo "   Cargo: $(cargo --version 2>/dev/null || echo 'not installed')"
echo "   Git: $(git --version 2>/dev/null || echo 'not installed')"
echo "   Clang: $(clang --version 2>/dev/null | head -1 || echo 'not installed')"
echo "   Go: $(go version 2>/dev/null || echo 'not installed')"
echo "   Python: $(python3 --version 2>/dev/null || echo 'not installed')"
echo "   Node: $(node --version 2>/dev/null || echo 'not installed')"

if [ -f "/workspaces/rustos/xbps-src" ]; then
    echo "   xbps-src: Available"
else
    echo "   xbps-src: Not found (run ./xbps-src binary-bootstrap)"
fi

echo ""
echo "✅ Environment ready!"
echo "   Workspace: /workspaces/rustos"
echo "   Run 'ws' to navigate to workspace"