#!/usr/bin/env bash
# rustOS husky install script
# Sets up git hooks for the project

set -euo pipefail

HOOKS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"

echo "Installing rustOS git hooks..."

# Create .husky directory if it doesn't exist
mkdir -p "$PROJECT_ROOT/.husky"

# Install pre-commit hook
cat > "$PROJECT_ROOT/.husky/pre-commit" << 'EOF'
#!/usr/bin/env sh
. "$(dirname -- "$0")/_/husky.sh"

# Run rustOS pre-commit hook
if [ -f "$PROJECT_ROOT/dev/git-hooks/pre-commit" ]; then
    bash "$PROJECT_ROOT/dev/git-hooks/pre-commit"
else
    echo "rustOS pre-commit hook not found"
    exit 1
fi
EOF

chmod +x "$PROJECT_ROOT/.husky/pre-commit"

# Install commit-msg hook for commitlint
cat > "$PROJECT_ROOT/.husky/commit-msg" << 'EOF'
#!/usr/bin/env sh
. "$(dirname -- "$0")/_/husky.sh"

# Run commitlint
if command -v npx &> /dev/null; then
    npx --no-install commitlint --edit "$1"
else
    echo "commitlint not found, skipping commit message validation"
fi
EOF

chmod +x "$PROJECT_ROOT/.husky/commit-msg"

# Install prepare-commit-msg hook for conventional commits helper
cat > "$PROJECT_ROOT/.husky/prepare-commit-msg" << 'EOF'
#!/usr/bin/env sh
. "$(dirname -- "$0")/_/husky.sh"

# Add conventional commits template if commit message is empty
COMMIT_MSG_FILE="$1"
COMMIT_SOURCE="$2"

if [ "$COMMIT_SOURCE" = "" ] || [ "$COMMIT_SOURCE" = "message" ]; then
    if [ ! -s "$COMMIT_MSG_FILE" ]; then
        cat > "$COMMIT_MSG_FILE" << 'TEMPLATE'
# Conventional Commits format:
# type(scope): subject
#
# Types: feat, fix, docs, style, refactor, perf, test, chore, build, ci, revert, security, deps, release
# Scopes: xbps, runit, niri, waybar, kernel, initramfs, udev, dhcpcd, iso, repo, desktop, docs, ci, dev, tools, security, tests, release
#
# Example: feat(xbps): add support for zstd compression
#
# Body (optional):
# Longer description of the change
#
# Footer (optional):
# Closes #123
TEMPLATE
    fi
fi
EOF

chmod +x "$PROJECT_ROOT/.husky/prepare-commit-msg"

# Create _/husky.sh if it doesn't exist
mkdir -p "$PROJECT_ROOT/.husky/_"
if [ ! -f "$PROJECT_ROOT/.husky/_/husky.sh" ]; then
    cat > "$PROJECT_ROOT/.husky/_/husky.sh" << 'EOF'
#!/usr/bin/env sh
# Husky helper script

command_exists () {
  command -v "$1" >/dev/null 2>&1
}

# Load nvm if available
if [ -z "$NVM_DIR" ] && [ -d "$HOME/.nvm" ]; then
  export NVM_DIR="$HOME/.nvm"
fi

if [ -s "$NVM_DIR/nvm.sh" ]; then
  . "$NVM_DIR/nvm.sh"
fi

# Load fnm if available
if command_exists fnm; then
  eval "$(fnm env)"
fi

# Load volta if available
if command_exists volta; then
  export PATH="$VOLTA_HOME/bin:$PATH"
fi
EOF
    chmod +x "$PROJECT_ROOT/.husky/_/husky.sh"
fi

echo "Git hooks installed successfully!"
echo ""
echo "Hooks installed:"
echo "  - pre-commit: Runs formatting, clippy, tests, and validation"
echo "  - commit-msg: Validates commit message format (conventional commits)"
echo "  - prepare-commit-msg: Adds conventional commits template"
echo ""
echo "To uninstall: rm -rf .husky"