#!/usr/bin/env bash
# rustOS devcontainer post-create script
# Runs once when the container is created

set -euo pipefail

echo "🔧 Running rustOS devcontainer post-create setup..."

# Setup xbps-src if not already configured
if [ ! -d "/workspaces/rustos/hostdir" ]; then
    echo "Setting up xbps-src..."
    cd /workspaces/rustos
    if [ -f "./xbps-src" ]; then
        ./xbps-src binary-bootstrap
    fi
fi

# Setup git hooks
if [ -f "/workspaces/rustos/dev/git-hooks/husky.sh" ]; then
    echo "Installing git hooks..."
    cd /workspaces/rustos && bash dev/git-hooks/husky.sh
fi

# Generate language server configs
if [ -f "/workspaces/rustos/dev/language-server/generate-config.js" ]; then
    echo "Generating language server configurations..."
    cd /workspaces/rustos/dev/language-server && node generate-config.js
fi

# Generate debug configurations
if [ -f "/workspaces/rustos/dev/debug-adapter/generate-launch.js" ]; then
    echo "Generating debug configurations..."
    cd /workspaces/rustos/dev/debug-adapter && node generate-launch.js
fi

# Setup cargo config for local development
mkdir -p /home/developer/.cargo
if [ ! -f /home/developer/.cargo/config.toml ]; then
    cat > /home/developer/.cargo/config.toml << 'EOF'
[registry]
index = "sparse+https://github.com/rust-lang/crates.io-index"

[target.x86_64-unknown-linux-gnu]
linker = "clang"

[target.aarch64-unknown-linux-gnu]
linker = "aarch64-linux-gnu-clang"

[build]
rustflags = ["-C", "link-arg=-fuse-ld=lld"]
EOF
fi

# Setup starship config
mkdir -p /home/developer/.config
if [ ! -f /home/developer/.config/starship.toml ]; then
    cat > /home/developer/.config/starship.toml << 'EOF'
# rustOS starship configuration
add_newline = true
format = """
$os$username@$hostname $directory$git_branch$git_status$rust$nodejs$golang$python$cmd_duration$line_break$character"""

[os]
style = "bold blue"
format = "[$symbol ]($style)"

[username]
style_user = "bold green"
style_root = "bold red"
format = "[$user]($style) "
show_always = true

[hostname]
ssh_only = false
format = "[$hostname]($style) "
style = "bold yellow"

[directory]
truncation_length = 3
truncation_symbol = "…/"

[git_branch]
symbol = "🌱 "
style = "bold purple"

[git_status]
conflicted = "🏳"
ahead = "⬆${count}"
behind = "⬇${count}"
diverged = "⬍${count}"
untracked = "🤷${count}"
stashed = "📦${count}"
modified = "📝${count}"
deleted = "🗑${count}"
renamed = "📛${count}"

[rust]
symbol = "🦀 "
style = "bold red"

[nodejs]
symbol = "📦 "
style = "bold green"

[golang]
symbol = "🐹 "
style = "bold cyan"

[python]
symbol = "🐍 "
style = "bold yellow"

[cmd_duration]
min_time = 2000
format = "took [$duration]($style) "
style = "bold yellow"

[character]
success_symbol = "[❯](bold green)"
error_symbol = "[❯](bold red)"
vicmd_symbol = "[❮](bold green)"
EOF
fi

# Setup fish config
mkdir -p /home/developer/.config/fish
if [ ! -f /home/developer/.config/fish/config.fish ]; then
    cat > /home/developer/.config/fish/config.fish << 'EOF'
# rustOS fish configuration

# Starship prompt
starship init fish | source

# Zoxide
zoxide init fish | source

# Aliases
alias ls="eza --icons --group-directories-first"
alias ll="eza -l --icons --group-directories-first --git"
alias la="eza -la --icons --group-directories-first --git"
alias lt="eza --tree --icons --group-directories-first"
alias cat="bat --style=plain --paging=never"
alias grep="rg"
alias find="fd"
alias ps="procs"
alias top="btop"
alias df="duf"
alias du="dust"
alias diff="delta"
alias vim="nvim"
alias vi="nvim"
alias edit="micro"

# Rust aliases
alias cb="cargo build"
alias cbr="cargo build --release"
alias ct="cargo test"
alias ctc="cargo test -- --nocapture"
alias ccl="cargo clippy --all-targets --all-features -- -D warnings"
alias cft="cargo fmt --all"
alias cck="cargo check --all-targets --all-features"
alias cdc="cargo doc --all-features --no-deps --document-private-items"
alias ca="cargo audit"
alias cou="cargo outdated"
alias ctc="cargo tree -d"

# XBPS aliases
alias xsrc="./xbps-src"
alias xpkg="./xbps-src pkg"
alias xlint="./xbps-src lint"
alias xbootstrap="./xbps-src binary-bootstrap"
alias xclean="./xbps-src clean"
alias xchroot="./xbps-src chroot"

# Git aliases
alias gs="git status"
alias ga="git add"
alias gc="git commit"
alias gp="git push"
alias gpl="git pull"
alias gl="git log --oneline -20"
alias gb="git branch"
alias gco="git checkout"
alias gd="git diff"
alias gds="git diff --staged"

# Directory aliases
alias ..="cd .."
alias ...="cd ../.."
alias ....="cd ../../.."
alias ~="cd ~"
alias ws="cd /workspaces/rustos"

# Functions
function cargo-new-bin
    cargo new --bin $argv
    cd $argv
end

function cargo-new-lib
    cargo new --lib $argv
    cd $argv
end

function meson-new
    mkdir -p $argv
    cd $argv
    cat > meson.build << 'MESON'
project('$argv', 'c',
  version: '0.1.0',
  default_options: ['warning_level=3', 'werror=true', 'c_std=c11']
)

executable('$argv', 'src/main.c',
  install: true
)

test('basic', executable('test', 'tests/test_main.c'))
MESON
    mkdir -p src tests
    cat > src/main.c << 'MAIN'
#include <stdio.h>

int main(void) {
    printf("Hello from %s!\n", "PROJECT_NAME");
    return 0;
}
MAIN
    sed -i "s/PROJECT_NAME/$argv/g" src/main.c
    cat > tests/test_main.c << 'TEST'
#include <assert.h>

int main(void) {
    assert(1 == 1);
    return 0;
}
TEST
end

# Environment
set -gx RUST_BACKTRACE 1
set -gx CARGO_TERM_COLOR always
set -gx XBPS_DISTDIR /workspaces/rustos
set -gx XBPS_HOSTDIR /workspaces/rustos/hostdir

# Welcome message
echo "🦀 Welcome to rustOS Development Container!"
echo "   Workspace: /workspaces/rustos"
echo "   Run 'ws' to go to workspace"
echo "   Run 'xsrc' for xbps-src commands"
echo "   Run 'cb' for cargo build"
EOF
fi

# Setup neovim config
mkdir -p /home/developer/.config/nvim
if [ ! -f /home/developer/.config/nvim/init.lua ]; then
    cat > /home/developer/.config/nvim/init.lua << 'EOF'
-- rustOS neovim configuration
-- Minimal, fast, modern

-- Leader key
vim.g.mapleader = " "
vim.g.maplocalleader = " "

-- Basic settings
vim.opt.number = true
vim.opt.relativenumber = true
vim.opt.tabstop = 4
vim.opt.shiftwidth = 4
vim.opt.expandtab = true
vim.opt.smartindent = true
vim.opt.wrap = false
vim.opt.swapfile = false
vim.opt.backup = false
vim.opt.undofile = true
vim.opt.hlsearch = false
vim.opt.incsearch = true
vim.opt.termguicolors = true
vim.opt.scrolloff = 8
vim.opt.signcolumn = "yes"
vim.opt.updatetime = 50
vim.opt.colorcolumn = "100"

-- Bootstrap lazy.nvim
local lazypath = vim.fn.stdpath("data") .. "/lazy/lazy.nvim"
if not vim.loop.fs_stat(lazypath) then
  vim.fn.system({
    "git", "clone", "--filter=blob:none",
    "https://github.com/folke/lazy.nvim.git",
    "--branch=stable", lazypath,
  })
end
vim.opt.rtp:prepend(lazypath)

-- Plugins
require("lazy").setup({
  -- LSP
  {
    "neovim/nvim-lspconfig",
    dependencies = {
      "williamboman/mason.nvim",
      "williamboman/mason-lspconfig.nvim",
      "hrsh7th/nvim-cmp",
      "hrsh7th/cmp-nvim-lsp",
      "hrsh7th/cmp-buffer",
      "hrsh7th/cmp-path",
      "L3MON4D3/LuaSnip",
      "saadparwaiz1/cmp_luasnip",
    },
    config = function()
      require("mason").setup()
      require("mason-lspconfig").setup({
        ensure_installed = { "rust_analyzer", "clangd", "lua_ls", "taplo", "yamlls", "jsonls" },
      })

      local lspconfig = require("lspconfig")
      local capabilities = require("cmp_nvim_lsp").default_capabilities()

      lspconfig.rust_analyzer.setup({
        capabilities = capabilities,
        settings = {
          ["rust-analyzer"] = {
            checkOnSave = { command = "clippy" },
            cargo = { allFeatures = true },
            procMacro = { enable = true },
          },
        },
      })

      lspconfig.clangd.setup({
        capabilities = capabilities,
        cmd = { "clangd", "--background-index", "--clang-tidy", "--completion-style=detailed" },
      })

      lspconfig.lua_ls.setup({
        capabilities = capabilities,
        settings = {
          Lua = {
            runtime = { version = "Lua 5.4" },
            workspace = { checkThirdParty = false },
            diagnostics = { globals = { "vim" } },
          },
        },
      })

      lspconfig.taplo.setup({ capabilities = capabilities })
      lspconfig.yamlls.setup({ capabilities = capabilities })
      lspconfig.jsonls.setup({ capabilities = capabilities })
    end,
  },

  -- Treesitter
  {
    "nvim-treesitter/nvim-treesitter",
    build = ":TSUpdate",
    config = function()
      require("nvim-treesitter.configs").setup({
        ensure_installed = { "rust", "c", "cpp", "lua", "toml", "yaml", "json", "kdl", "markdown", "bash", "fish" },
        highlight = { enable = true },
        indent = { enable = true },
      })
    end,
  },

  -- File explorer
  {
    "nvim-tree/nvim-tree.lua",
    dependencies = { "nvim-tree/nvim-web-devicons" },
    config = function()
      require("nvim-tree").setup({
        view = { width = 30 },
        renderer = { group_empty = true },
        filters = { dotfiles = false },
      })
      vim.keymap.set("n", "<leader>e", ":NvimTreeToggle<CR>", { silent = true })
    end,
  },

  -- Fuzzy finder
  {
    "nvim-telescope/telescope.nvim",
    dependencies = { "nvim-lua/plenary.nvim" },
    config = function()
      local builtin = require("telescope.builtin")
      vim.keymap.set("n", "<leader>ff", builtin.find_files, {})
      vim.keymap.set("n", "<leader>fg", builtin.live_grep, {})
      vim.keymap.set("n", "<leader>fb", builtin.buffers, {})
      vim.keymap.set("n", "<leader>fh", builtin.help_tags, {})
    end,
  },

  -- Status line
  {
    "nvim-lualine/lualine.nvim",
    dependencies = { "nvim-tree/nvim-web-devicons" },
    config = function()
      require("lualine").setup({
        options = { theme = "auto", component_separators = "", section_separators = "" },
        sections = {
          lualine_a = { "mode" },
          lualine_b = { "branch", "diff", "diagnostics" },
          lualine_c = { "filename" },
          lualine_x = { "encoding", "fileformat", "filetype" },
          lualine_y = { "progress" },
          lualine_z = { "location" },
        },
      })
    end,
  },

  -- Git signs
  {
    "lewis6991/gitsigns.nvim",
    config = function()
      require("gitsigns").setup()
    end,
  },

  -- Comment
  {
    "numToStr/Comment.nvim",
    config = function()
      require("Comment").setup()
    end,
  },

  -- Auto pairs
  {
    "windwp/nvim-autopairs",
    config = function()
      require("nvim-autopairs").setup()
    end,
  },

  -- Which key
  {
    "folke/which-key.nvim",
    config = function()
      require("which-key").setup()
    end,
  },
})

-- Keymaps
local map = vim.keymap.set
map("n", "<leader>w", ":w<CR>", { silent = true })
map("n", "<leader>q", ":q<CR>", { silent = true })
map("n", "<leader>h", ":nohlsearch<CR>", { silent = true })
map("n", "<C-h>", "<C-w>h", { silent = true })
map("n", "<C-j>", "<C-w>j", { silent = true })
map("n", "<C-k>", "<C-w>k", { silent = true })
map("n", "<C-l>", "<C-w>l", { silent = true })

-- LSP keymaps
map("n", "gd", vim.lsp.buf.definition, { silent = true })
map("n", "gr", vim.lsp.buf.references, { silent = true })
map("n", "K", vim.lsp.buf.hover, { silent = true })
map("n", "<leader>rn", vim.lsp.buf.rename, { silent = true })
map("n", "<leader>ca", vim.lsp.buf.code_action, { silent = true })
map("n", "<leader>f", function() vim.lsp.buf.format({ async = true }) end, { silent = true })

-- Diagnostic keymaps
map("n", "[d", vim.diagnostic.goto_prev, { silent = true })
map("n", "]d", vim.diagnostic.goto_next, { silent = true })
map("n", "<leader>d", vim.diagnostic.open_float, { silent = true })

-- Colorscheme
vim.cmd("colorscheme default")
EOF
fi

# Setup helix config
mkdir -p /home/developer/.config/helix
if [ ! -f /home/developer/.config/helix/config.toml ]; then
    cat > /home/developer/.config/helix/config.toml << 'EOF'
# rustOS helix configuration
theme = "catppuccin_mocha"

[editor]
line-number = "relative"
mouse = true
auto-save = true
tab-indent-width = 4
indent-width = 4

[editor.cursor-shape]
insert = "bar"
normal = "block"
select = "underline"

[editor.lsp]
display-inlay-hints = true
display-messages = true

[editor.completion]
auto-insert = false

[editor.statusline]
left = ["mode", "spinner", "file-name", "file-type", "diagnostics"]
right = ["position", "selections", "git-branch", "git-diff"]

[keys.normal]
space = ":"
"C-h" = "move_char_left"
"C-j" = "move_line_down"
"C-k" = "move_line_up"
"C-l" = "move_char_right"

[keys.normal.space]
w = ":w<CR>"
q = ":q<CR>"
e = ":explorer<CR>"
f = ":format<CR>"
h = ":nohl<CR>"

# LSP
"gd" = "lsp_goto_definition"
"gr" = "lsp_goto_references"
"K" = "lsp_hover"
"<space>rn" = "lsp_rename"
"<space>ca" = "lsp_code_actions"
"<space>f" = "lsp_format"

# Diagnostics
"[d" = "diagnostic_prev"
"]d" = "diagnostic_next"
"<space>d" = "diagnostic_open"

# Git
"<space>gs" = ":git status<CR>"
"<space>gc" = ":git commit<CR>"
"<space>gp" = ":git push<CR>"
"<space>gl" = ":git log<CR>"

# Cargo
"<space>cb" = ":cargo build<CR>"
"<space>ct" = ":cargo test<CR>"
"<space>ccl" = ":cargo clippy<CR>"
"<space>cft" = ":cargo fmt<CR>"

# XBPS
"<space>xb" = ":xbps-src pkg<CR>"
"<space>xl" = ":xbps-src lint<CR>"
EOF
fi

echo "✅ Post-create setup complete!"
echo ""
echo "Available commands:"
echo "  ws          - Go to workspace"
echo "  xsrc        - Run xbps-src"
echo "  xpkg        - Build XBPS package"
echo "  cb/cbr/ct   - Cargo build/release/test"
echo "  ccl/cft     - Cargo clippy/fmt"
echo "  nvim        - Neovim with rustOS config"
echo "  hx          - Helix with rustOS config"