#!/bin/bash
# nnn Configuration - Catppuccin Mocha Theme
# Terminal file manager

# =============================================================================
# ENVIRONMENT VARIABLES
# =============================================================================

# Config file location
export NNN_CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}/nnn"

# Plugin directory
export NNN_PLUG_DIR="${NNN_CONFIG}/plugins"

# Temporary file for selection
export NNN_SEL="${XDG_CONFIG_HOME:-$HOME/.config}/nnn/.selection"

# Trash directory
export NNN_TRASH=1
export NNN_TRASH_CMD="trash-put"

# Editor
export EDITOR="nvim"
export VISUAL="nvim"

# Pager
export PAGER="less -R"

# Shell
export SHELL="bash"

# Terminal
export TERMINAL="foot"

# File opener
export NNN_OPENER="${NNN_PLUG_DIR}/nuke"

# FIFO for preview
export NNN_FIFO="/tmp/nnn.fifo"

# Preview command
export NNN_PREVIEW_CMD="${NNN_PLUG_DIR}/preview-tui"

# Preview width (percentage)
export NNN_PREVIEW_WIDTH=40

# Bookmarks
export NNN_BMS="d:~/Documents;D:~/Downloads;p:~/Pictures;v:~/Videos;m:~/Music;c:~/.config;r:/;h:~;"

# Color scheme (Catppuccin Mocha)
# Format: NNN_FCOLORS="filetype_colors"
# Each color is 2 chars: foreground, background
# 0=default, 1=red, 2=green, 3=yellow, 4=blue, 5=magenta, 6=cyan, 7=white, 8=bright black, 9=bright red, A=bright green, B=bright yellow, C=bright blue, D=bright magenta, E=bright cyan, F=bright white
export NNN_FCOLORS="c1e2272e006033f7c6d6abc4"

# Color mapping:
# c1 = directory (bright cyan on default)
# e2 = symlink (bright yellow on green)
# 27 = executable (green on white)
# 2e = hardlink (green on bright blue)
# 00 = missing (default)
# 60 = orphaned symlink (bright cyan on default)
# 33 = fifo (yellow on yellow)
# f7 = socket (white on magenta)
# c6 = block device (bright cyan on cyan)
# d6 = char device (magenta on cyan)
# ab = door (bright green on bright yellow)
# c4 = setuid (bright cyan on blue)

# Alternative: Use NNN_COLORS for 24-bit color
# export NNN_COLORS="#1e1e2e:#cdd6f4:#313244:#cba6f7:#f38ba8:#a6e3a1:#f9e2af:#89b4fa:#f5c2e7:#94e2d5:#fab387:#eba0ac:#f5e0dc:#f2cdcd:#89dceb:#74c7ec"

# Key bindings
export NNN_KEY_BINDINGS="default"

# Disable auto-enter
export NNN_AUTO_ENTER=0

# Show hidden files
export NNN_SHOW_HIDDEN=1

# Use ripgrep for search
export NNN_RG_OPTS="--smart-case --hidden --glob '!.git/'"

# Use fd for find
export NNN_FD_OPTS="--hidden --exclude .git"

# Archive handling
export NNN_ARCHIVE="\\.(7z|a|ace|alz|arc|arj|bz|bz2|cab|cpio|deb|gz|jar|lha|lz|lzh|lzma|lzo|rar|rpm|rz|t7z|tar|tbz|tbz2|tgz|tlz|txz|tZ|tzo|war|xz|z|zip|zst)$"

# Image preview
export NNN_PREVIEW_IMAGES=1

# Video preview
export NNN_PREVIEW_VIDEO=1

# Audio preview
export NNN_PREVIEW_AUDIO=1

# PDF preview
export NNN_PREVIEW_PDF=1

# Text preview
export NNN_PREVIEW_TEXT=1

# Max preview size (10MB)
export NNN_PREVIEW_MAXSIZE=10485760

# =============================================================================
# PLUGINS
# =============================================================================

# Load plugins
# Available plugins: dragdrop, fzcd, fzopen, fzfilter, preview-tui, preview-tabbed, nuke, bulknew, bulkrename, suffix, chmod, cp, mv, rm, mkdir, touch, editor, shell, git, bookmark, fuzzy, rg, fd, tree, disk, mount, unmount, trash, archive, extract, convert, rename, symlink, link, stat, hash, search, filter, sort, cd, pwd, home, up, back, forward, refresh, clear, help, quit

# Plugin key bindings
# Format: plugin_key="plugin_name"
export NNN_PLUG_F="fzcd:fzopen:fzfilter:preview-tui:nuke:bulknew:bulkrename:suffix:chmod:cp:mv:rm:mkdir:touch:editor:shell:git:bookmark:fuzzy:rg:fd:tree:disk:mount:unmount:trash:archive:extract:convert:rename:symlink:link:stat:hash:search:filter:sort:cd:pwd:home:up:back:forward:refresh:clear:help:quit"

# =============================================================================
# CUSTOM FUNCTIONS
# =============================================================================

# Custom open function
nnn_open() {
    local file="$1"
    local ext="${file##*.}"

    case "$ext" in
        # Images
        jpg|jpeg|png|gif|webp|bmp|tiff|tif|svg|ico|heic|avif)
            swayimg "$file" &
            ;;
        # Videos
        mp4|mkv|webm|avi|mov|flv|wmv|m4v|ts|mpg|mpeg)
            mpv "$file" &
            ;;
        # Audio
        mp3|flac|ogg|wav|m4a|aac|opus)
            mpv "$file" &
            ;;
        # PDF
        pdf)
            zathura "$file" &
            ;;
        # Documents
        md|txt|log|conf|ini|toml|yaml|yml|json|xml|html|htm|css|js|ts|jsx|tsx|rs|py|go|java|c|cpp|h|hpp|sh|bash|zsh|fish|lua|vim|dockerfile|makefile|cmake|gradle)
            nvim "$file"
            ;;
        # Archives
        zip|tar|gz|bz2|xz|7z|rar|zst)
            if command -v file-roller &> /dev/null; then
                file-roller "$file"
            elif command -v ark &> /dev/null; then
                ark "$file"
            else
                mkdir -p "${file}_extracted" && tar -xf "$file" -C "${file}_extracted"
            fi
            ;;
        *)
            xdg-open "$file" &
            ;;
    esac
}

# Custom preview function
nnn_preview() {
    local file="$1"
    local width="$2"
    local height="$3"

    if [[ -d "$file" ]]; then
        eza --tree --level=2 --color=always --icons "$file" | head -n "$height"
    elif [[ -f "$file" ]]; then
        local mime=$(file --mime-type -b "$file")

        case "$mime" in
            image/*)
                if command -v chafa &> /dev/null; then
                    chafa --fill=block --symbols=block -c 256 -w "$width" -h "$height" "$file"
                elif command -v catimg &> /dev/null; then
                    catimg -w "$width" -h "$height" "$file"
                else
                    file "$file"
                fi
                ;;
            video/*)
                if command -v ffmpegthumbnailer &> /dev/null; then
                    ffmpegthumbnailer -i "$file" -o /tmp/nnn_thumb.png -s 0 -q 10 2>/dev/null
                    if [[ -f /tmp/nnn_thumb.png ]]; then
                        chafa --fill=block --symbols=block -c 256 -w "$width" -h "$height" /tmp/nnn_thumb.png
                    else
                        mediainfo "$file"
                    fi
                else
                    mediainfo "$file"
                fi
                ;;
            audio/*)
                mediainfo "$file"
                ;;
            application/pdf)
                if command -v pdftotext &> /dev/null; then
                    pdftotext -l 1 -nopgbrk -q "$file" -
                else
                    file "$file"
                fi
                ;;
            text/*|application/json|application/xml|application/javascript|application/x-shellscript)
                if command -v bat &> /dev/null; then
                    bat --style=numbers --color=always --line-range=:$(("$height" - 2)) "$file"
                elif command -v highlight &> /dev/null; then
                    highlight -O ansi --force "$file" | head -n "$height"
                else
                    cat "$file" | head -n "$height"
                fi
                ;;
            application/zip|application/x-tar|application/gzip|application/x-bzip2|application/x-xz|application/x-7z-compressed|application/x-rar)
                if command -v atool &> /dev/null; then
                    atool -l "$file"
                elif command -v tar &> /dev/null; then
                    tar -tf "$file"
                else
                    file "$file"
                fi
                ;;
            *)
                file "$file"
                ;;
        esac
    fi
}

# Export functions for nnn
export -f nnn_open
export -f nnn_preview

# =============================================================================
# KEY BINDINGS (nnn internal)
# =============================================================================

# nnn uses the following keys by default:
# Navigation: hjkl, arrow keys, Enter, Backspace, Space
# Selection: Space, Ctrl+Space, v, V, Ctrl+V
# Operations: c (copy), m (move), r (rename), d (delete), x (trash), y (yank), p (paste)
# Tabs: t (new), T (new cwd), w (close), Ctrl+h/l (prev/next), 1-9 (switch)
# Bookmarks: ` (toggle), " (list), m (set), M (remove)
# Search: / (forward), ? (backward), n/N (next/prev)
# Sort: s (by name), S (by size), t (by time), e (by extension)
# Filter: f (fzf), F (fzf filter)
# Shell: ! (command), @ (blocking command)
# Plugins: ; (plugin menu), : (command)
# Help: ?
# Quit: q, Q (all)

# Custom key bindings can be set via NNN_KEY_BINDINGS
# See nnn documentation for format

# =============================================================================
# STARTUP
# =============================================================================

# Create FIFO for preview
if [[ ! -p "$NNN_FIFO" ]]; then
    mkfifo "$NNN_FIFO"
fi

# Start preview daemon
if [[ -z "$NNN_PREVIEW_PID" ]]; then
    while true; do
        if read -r line < "$NNN_FIFO"; then
            nnn_preview "$line" 80 40
        fi
    done &
    export NNN_PREVIEW_PID=$!
fi

# Cleanup on exit
trap 'kill $NNN_PREVIEW_PID 2>/dev/null; rm -f "$NNN_FIFO"' EXIT

echo "nnn configuration loaded"
echo "Theme: Catppuccin Mocha"
echo "Config dir: $NNN_CONFIG"