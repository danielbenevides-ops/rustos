#!/usr/bin/env bash
# rustOS devcontainer post-attach script
# Runs every time VS Code attaches to the container

set -euo pipefail

# Quick status check
echo "🔗 Attached to rustOS devcontainer"

# Show current directory
pwd

# Show git status if in repo
if [ -d "/workspaces/rustos/.git" ]; then
    cd /workspaces/rustos
    echo ""
    echo "📊 Git Status:"
    git status --short --branch 2>/dev/null | head -20
fi

# Show cargo workspace if exists
if [ -f "/workspaces/rustos/Cargo.toml" ]; then
    echo ""
    echo "📦 Cargo Workspace:"
    cargo metadata --format-version=1 2>/dev/null | jq -r '.packages[] | "\(.name) \(.version)"' 2>/dev/null | head -20 || true
fi

# Show XBPS templates if exist
if [ -d "/workspaces/rustos/xbps" ]; then
    echo ""
    echo "📋 XBPS Templates:"
    ls -1 /workspaces/rustos/xbps/*.template 2>/dev/null | xargs -n1 basename | head -20 || echo "   No templates found"
fi