#!/bin/bash
# rustOS devcontainer setup script
# Runs once after container creation

set -e

echo "Setting up rustOS development environment..."

# Update package database
echo "Updating package database..."
sudo xbps-install -Sy

# Install essential build tools
echo "Installing build tools..."
sudo xbps-install -y \
    base-devel \
    pkg-config \
    meson \
    ninja \
    cmake \
    zig \
    git \
    curl \
    wget \
    jq \
    tree \
    htop \
    bat \
    fd \
    ripgrep \
    fzf \
    zoxide \
    starship \
    direnv \
    shellcheck \
    shfmt \
    kdl

# Install language servers
echo "Installing language servers..."
# rust-analyzer is installed via rust feature
# clangd is installed via llvm feature
# gopls
go install golang.org/x/tools/gopls@latest
# python-lsp
pip install python-lsp-server python-lsp-ruff python-lsp-black
# lua-language-server
# lua-language-server is available in void packages

# Install development tools
echo "Installing development tools..."
# cargo tools
cargo install \
    cargo-audit \
    cargo-outdated \
    cargo-tree \
    cargo-watch \
    cargo-expand \
    cargo-llvm-cov \
    cargo-nextest \
    flamegraph

# go tools
go install github.com/golangci/golangci-lint/cmd/golangci-lint@latest
go install github.com/securego/gosec/v2/cmd/gosec@latest
go install golang.org/x/vuln/cmd/govulncheck@latest

# python tools
pip install pre-commit ruff mypy pytest pytest-cov black isort

# Install xbps-src for package building
echo "Setting up xbps-src..."
if [ ! -d "/tmp/void-packages" ]; then
    git clone https://github.com/void-linux/void-packages.git /tmp/void-packages
    cd /tmp/void-packages
    ./xbps-src binary-bootstrap
fi

# Configure git
echo "Configuring git..."
git config --global init.defaultBranch main
git config --global pull.rebase false
git config --global core.autocrlf input

# Install git hooks
echo "Installing git hooks..."
if [ -f "package.json" ] && [ -f "node_modules/.bin/husky" ]; then
    npx husky install
fi

# Setup shell
echo "Setting up shell..."
# starship
echo 'eval "$(starship init bash)"' >> ~/.bashrc
# zoxide
echo 'eval "$(zoxide init bash)"' >> ~/.bashrc
# direnv
echo 'eval "$(direnv hook bash)"' >> ~/.bashrc

# Create useful aliases
cat >> ~/.bashrc << 'EOF'

# rustOS aliases
alias cb='cargo build'
alias cbr='cargo build --release'
alias ct='cargo test'
alias ctn='cargo nextest run'
alias cc='cargo clippy --workspace --all-targets -- -D warnings'
alias cf='cargo fmt --all'
alias ccheck='cargo check --workspace'

alias mb='meson compile -C build'
alias mt='meson test -C build'

alias gb='go build'
alias gt='go test ./...'
alias gv='go vet ./...'

alias pb='python -m build'
alias pt='pytest'

alias zb='zig build'
alias zt='zig build test'

# XBPS aliases
alias xbps-build='cd /tmp/void-packages && ./xbps-src pkg'
alias xbps-shell='cd /tmp/void-packages && ./xbps-src chroot'

# Git aliases
alias gs='git status'
alias ga='git add'
alias gc='git commit'
alias gp='git push'
alias gl='git pull'
alias gd='git diff'
alias gco='git checkout'
alias gb='git branch'
alias glog='git log --oneline --graph --decorate'

# Directory aliases
alias ..='cd ..'
alias ...='cd ../..'
alias ll='ls -la'
alias la='ls -A'
alias l='ls -CF'

# Safety
alias rm='rm -i'
alias cp='cp -i'
alias mv='mv -i'

EOF

echo "Setup complete! Please restart your shell or run 'source ~/.bashrc'"