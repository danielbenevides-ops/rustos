# rustOS Development Container
# Multi-stage build for minimal final image

ARG UBUNTU_VERSION=24.04
ARG RUST_VERSION=1.79
ARG XBPS_VERSION=0.60.5

# =============================================================================
# Base Stage
# =============================================================================
FROM ubuntu:${UBUNTU_VERSION} AS base

ENV DEBIAN_FRONTEND=noninteractive
ENV LANG=C.UTF-8
ENV LC_ALL=C.UTF-8
ENV TERM=xterm-256color

# Install base packages
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    wget \
    git \
    gnupg2 \
    lsb-release \
    software-properties-common \
    sudo \
    vim \
    less \
    htop \
    btop \
    jq \
    yq \
    unzip \
    tar \
    gzip \
    bzip2 \
    xz-utils \
    zstd \
    lz4 \
    pkg-config \
    build-essential \
    cmake \
    ninja-build \
    meson \
    autopoint \
    gettext \
    && rm -rf /var/lib/apt/lists/*

# Create developer user
ARG USERNAME=developer
ARG USER_UID=1000
ARG USER_GID=1000

RUN groupadd --gid ${USER_GID} ${USERNAME} \
    && useradd --uid ${USER_UID} --gid ${USER_GID} -m ${USERNAME} \
    && echo "${USERNAME} ALL=(ALL) NOPASSWD:ALL" > /etc/sudoers.d/${USERNAME} \
    && chmod 0440 /etc/sudoers.d/${USERNAME}

# =============================================================================
# Rust Stage
# =============================================================================
FROM base AS rust

ARG RUST_VERSION=1.79

USER ${USERNAME}
WORKDIR /home/${USERNAME}

# Install Rust via rustup
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain ${RUST_VERSION} --profile complete
ENV PATH="/home/${USERNAME}/.cargo/bin:${PATH}"

# Install common Rust tools
RUN rustup component add rustfmt clippy llvm-tools-preview rust-src rust-analysis \
    && cargo install --locked \
    cargo-audit \
    cargo-outdated \
    cargo-llvm-cov \
    cargo-nextest \
    cargo-hack \
    cargo-machete \
    cargo-udeps \
    cargo-tree \
    cargo-edit \
    cargo-watch \
    cargo-expand \
    cargo-bloat \
    flamegraph \
    binstall

# =============================================================================
# C/C++ Stage
# =============================================================================
FROM rust AS cpp

USER root

# Install C/C++ tools
RUN apt-get update && apt-get install -y --no-install-recommends \
    gcc \
    g++ \
    clang \
    clang-tools \
    clang-format \
    clang-tidy \
    clangd \
    lldb \
    lld \
    libclang-dev \
    gdb \
    valgrind \
    cppcheck \
    include-what-you-use \
    bear \
    ccache \
    distcc \
    && rm -rf /var/lib/apt/lists/*

# Configure ccache
RUN mkdir -p /home/${USERNAME}/.ccache && chown ${USERNAME}:${USERNAME} /home/${USERNAME}/.ccache
ENV CCACHE_DIR=/home/${USERNAME}/.ccache
ENV CCACHE_MAXSIZE=5G

USER ${USERNAME}

# =============================================================================
# Go Stage
# =============================================================================
FROM cpp AS go

USER root

# Install Go
ARG GO_VERSION=1.22
RUN wget -q https://go.dev/dl/go${GO_VERSION}.linux-amd64.tar.gz -O /tmp/go.tar.gz \
    && tar -C /usr/local -xzf /tmp/go.tar.gz \
    && rm /tmp/go.tar.gz
ENV PATH="/usr/local/go/bin:${PATH}"

USER ${USERNAME}

# Install Go tools
RUN go install golang.org/x/tools/gopls@latest \
    && go install golang.org/x/tools/cmd/goimports@latest \
    && go install github.com/go-delve/delve/cmd/dlv@latest \
    && go install honnef.co/go/tools/cmd/staticcheck@latest \
    && go install github.com/golangci/golangci-lint/cmd/golangci-lint@latest

# =============================================================================
# Python Stage
# =============================================================================
FROM go AS python

USER root

# Install Python and tools
RUN apt-get update && apt-get install -y --no-install-recommends \
    python3 \
    python3-pip \
    python3-venv \
    python3-dev \
    && rm -rf /var/lib/apt/lists/*

USER ${USERNAME}

# Install Python tools
RUN pip3 install --user --no-cache-dir \
    black \
    ruff \
    mypy \
    pytest \
    pytest-cov \
    debugpy \
    pynvim \
    neovim

# =============================================================================
# XBPS Stage
# =============================================================================
FROM python AS xbps

USER root

ARG XBPS_VERSION=0.60.5

# Install XBPS tools from Void Linux repository
RUN apt-get update && apt-get install -y --no-install-recommends \
    gnupg2 \
    && echo "deb http://repo.voidlinux.org/current current" > /etc/apt/sources.list.d/void.list \
    && wget -qO- https://repo.voidlinux.org/current/voidlinux.gpg | gpg --dearmor > /etc/apt/trusted.gpg.d/voidlinux.gpg \
    && apt-get update && apt-get install -y --no-install-recommends \
    xbps \
    xbps-src \
    && rm -rf /var/lib/apt/lists/*

# Create xbps-src directory structure
RUN mkdir -p /home/${USERNAME}/void-packages \
    && chown -R ${USERNAME}:${USERNAME} /home/${USERNAME}/void-packages

USER ${USERNAME}

# =============================================================================
# Desktop Environment Stage
# =============================================================================
FROM xbps AS desktop

USER root

# Install Wayland/desktop dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    wayland-protocols \
    libwayland-dev \
    libwayland-client0 \
    libwayland-server0 \
    libwayland-egl1 \
    libxkbcommon-dev \
    libxkbcommon0 \
    libinput-dev \
    libinput10 \
    libdrm-dev \
    libdrm2 \
    libgbm-dev \
    libgbm1 \
    libepoxy-dev \
    libepoxy0 \
    mesa-common-dev \
    libgl1-mesa-dev \
    libgl1-mesa-dri \
    libegl1-mesa-dev \
    libegl1-mesa \
    libglvnd-dev \
    libglvnd0 \
    libx11-dev \
    libx11-6 \
    libxcb-dev \
    libxcb1 \
    libxkbcommon-x11-dev \
    libxkbcommon-x11-0 \
    seatd \
    dbus \
    polkitd \
    && rm -rf /var/lib/apt/lists/*

# Install niri dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    libpango1.0-dev \
    libcairo2-dev \
    libgdk-pixbuf-2.0-dev \
    libgtk-3-dev \
    libgtk-4-dev \
    libadwaita-1-dev \
    libpipewire-0.3-dev \
    libwireplumber-dev \
    && rm -rf /var/lib/apt/lists/*

USER ${USERNAME}

# =============================================================================
# Tools Stage
# =============================================================================
FROM desktop AS tools

USER root

# Install additional development tools
RUN apt-get update && apt-get install -y --no-install-recommends \
    ripgrep \
    fd-find \
    bat \
    eza \
    zoxide \
    starship \
    fish \
    zsh \
    tmux \
    neovim \
    helix \
    micro \
    git-delta \
    gitui \
    lazygit \
    bottom \
    zenith \
    procs \
    dust \
    duf \
    hyperfine \
    tokei \
    sd \
    choose \
    fzf \
    sk \
    jq \
    yq \
    gron \
    miller \
    xsv \
    qsv \
    && rm -rf /var/lib/apt/lists/*

# Install Node.js for tooling
RUN curl -fsSL https://deb.nodesource.com/setup_20.x | bash - \
    && apt-get install -y nodejs \
    && rm -rf /var/lib/apt/lists/*

USER ${USERNAME}

# Install Node tools
RUN npm install -g \
    @vscode/vsce \
    @vscode/vscode-languageserver-node \
    typescript \
    typescript-language-server \
    vscode-langservers-extracted \
    yaml-language-server \
    dockerfile-language-server-nodejs \
    @babel/cli \
    @babel/core \
    eslint \
    prettier \
    stylelint

# =============================================================================
# Final Stage
# =============================================================================
FROM tools AS final

USER root

# Clean up
RUN apt-get autoremove -y && apt-get clean && rm -rf /var/lib/apt/lists/* /tmp/* /var/tmp/*

# Set up default shell
RUN chsh -s /usr/bin/fish ${USERNAME}

# Create workspace directory
RUN mkdir -p /workspaces/rustos && chown ${USERNAME}:${USERNAME} /workspaces/rustos

USER ${USERNAME}
WORKDIR /workspaces/rustos

# Configure git
RUN git config --global user.name "rustOS Developer" \
    && git config --global user.email "developer@rustos.org" \
    && git config --global init.defaultBranch main \
    && git config --global pull.rebase false \
    && git config --global core.autocrlf input

# Configure cargo
RUN mkdir -p /home/${USERNAME}/.cargo \
    && echo '[registry]' > /home/${USERNAME}/.cargo/config.toml \
    && echo 'index = "sparse+https://github.com/rust-lang/crates.io-index"' >> /home/${USERNAME}/.cargo/config.toml

# Configure starship
RUN echo 'eval "$(starship init fish)"' >> /home/${USERNAME}/.config/fish/config.fish

# Configure zoxide
RUN echo 'zoxide init fish | source' >> /home/${USERNAME}/.config/fish/config.fish

# Default command
CMD ["fish"]