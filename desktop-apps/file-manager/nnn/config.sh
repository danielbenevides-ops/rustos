#!/bin/bash
# nnn - Terminal file manager
# yamiwall theme configuration

# Environment variables for nnn
export NNN_FIFO="/tmp/nnn.fifo"
export NNN_PLUG="f:finder;o:fzopen;p:preview-tui;d:diffs;t:nmount;v:imgview"
export NNN_OPTS="aH"
export NNN_TRASH=1
export NNN_ARCHIVE="\\.(7z|bz2|gz|tar|tgz|zip)$"
export NNN_COLORS="2134"
export NNN_FCOLORS="c1e2272e006033f7c6d6abc4"

# Preview command
export NNN_PREVIEW_CMD="preview-tui"

# Bookmarks
export NNN_BMS="d:~/Documents;D:~/Downloads;p:~/Projects;h:~;c:~/.config;r:/"

# Key bindings (set in shell rc file)
# nnn -e  # open text files in $EDITOR
# nnn -H  # show hidden files
# nnn -a  # auto-enter on cd
# nnn -d  # show details
# nnn -t  # show tree
# nnn -x  # open files in $VISUAL

# Plugin functions (add to shell rc)
nnn_cd() {
  if ! [ -z "$NNN_PIPE" ]; then
    printf "%s\0" "0c${PWD}" > "$NNN_PIPE"
  fi
}

# Use nnn as cd replacement
n() {
  export NNN_TMPFILE="${XDG_CONFIG_HOME:-$HOME/.config}/nnn/.lastd"
  nnn "$@"
  if [ -f "$NNN_TMPFILE" ]; then
    . "$NNN_TMPFILE"
    rm -f "$NNN_TMPFILE"
  fi
}

# Color scheme (Catppuccin Mocha)
# NNN_FCOLORS format: filetype:dir:symlink:exec:pipe:door:blk:chr:orphan:setuid:setgid:sticky:other:missing
# Colors: 0=default, 1=red, 2=green, 3=yellow, 4=blue, 5=magenta, 6=cyan, 7=white
# Format: foreground background attributes
# Attributes: 0=none, 1=bold, 4=underline, 7=reverse

# Catppuccin Mocha colors mapped to nnn color codes
# Background: 1e1e2e (dark) -> use default bg
# Foreground: cdd6f4 (text) -> use default fg
# Blue: 89b4fa -> color 4
# Green: a6e3a1 -> color 2
# Yellow: f9e2af -> color 3
# Red: f38ba8 -> color 1
# Magenta: f5c2e7 -> color 5
# Cyan: 94e2d5 -> color 6
# White: bac2de -> color 7
# Bright black: 313244 -> color 8 (not available in nnn)
# Bright blue: 89b4fa -> color 4 bold
# Bright green: a6e3a1 -> color 2 bold
# Bright yellow: f9e2af -> color 3 bold
# Bright red: f38ba8 -> color 1 bold
# Bright magenta: f5c2e7 -> color 5 bold
# Bright cyan: 94e2d5 -> color 6 bold
# Bright white: a6adc8 -> color 7 bold

# NNN_FCOLORS="c1e2272e006033f7c6d6abc4"
# c1 = directory: cyan bold
# e2 = symlink: yellow bold
# 27 = executable: green
# 2e = pipe: green bold
# 00 = door: default
# 60 = block device: cyan
# 33 = char device: yellow
# f7 = orphan: magenta bold
# c6 = setuid: cyan bold
# d6 = setgid: magenta bold
# ab = sticky: cyan bold
# c4 = missing: cyan

# Alternative: more visible colors
# export NNN_FCOLORS="41006031;00;00;00;00;00;00;00;00;00;00;00"

# Key bindings for nnn (add to shell rc)
# Ctrl+g: toggle hidden
# Ctrl+h: toggle hidden
# Ctrl+l: clear selection
# Ctrl+r: refresh
# Ctrl+u: parent dir
# Ctrl+d: delete
# Ctrl+y: yank
# Ctrl+p: paste
# Ctrl+o: open
# Ctrl+e: edit
# Ctrl+v: visual mode
# Ctrl+/: filter
# Ctrl+f: find
# Ctrl+s: sort
# Ctrl+t: tree
# Ctrl+T: new tab
# Ctrl+w: close tab
# Ctrl+Tab: next tab
# Ctrl+Shift+Tab: prev tab
# Alt+1-9: switch tab
# Alt+h/j/k/l: navigate
# Alt+Enter: shell
# Alt+p: preview
# Alt+m: mount
# Alt+u: unmount
# Alt+g: git status
# Alt+c: calc
# Alt+h: hash
# Alt+a: archive
# Alt+x: extract
# Alt+l: list archive
# Alt+r: replace
# Alt+f: find files
# Alt+d: diff
# Alt+i: imgview
# Alt+n: nmount

# nnn plugin installation
# curl -Ls https://raw.githubusercontent.com/jarun/nnn/master/plugins/getplugs | sh

# Preview script (save as preview-tui in PATH)
cat > /usr/local/bin/preview-tui << 'EOF'
#!/bin/bash
# preview-tui - File preview for nnn
# Requires: file, bat, exiftool, mediainfo, pdftotext, img2txt, highlight, atool, unzip, tar, gzip, bzip2, xz, zstd

file="$1"
width="$2"
height="$3"
x="$4"
y="$5"

# Clear screen
clear

# Get mime type
mime=$(file --mime-type -b "$file")

case "$mime" in
  # Text files
  text/*)
    bat --color=always --style=numbers --line-range=:$height "$file"
    ;;
  # JSON
  application/json)
    bat --color=always --style=numbers --language=json --line-range=:$height "$file"
    ;;
  # Images
  image/*)
    if command -v img2txt >/dev/null; then
      img2txt --width="$width" --height="$height" "$file"
    elif command -v chafa >/dev/null; then
      chafa --size="${width}x${height}" "$file"
    else
      file "$file"
    fi
    ;;
  # Video
  video/*)
    mediainfo "$file"
    ;;
  # Audio
  audio/*)
    mediainfo "$file"
    ;;
  # PDF
  application/pdf)
    pdftotext "$file" - | head -n "$height"
    ;;
  # Archives
  application/zip|application/x-tar|application/x-gzip|application/x-bzip2|application/x-xz|application/zstd)
    atool -l "$file"
    ;;
  # Binary
  application/octet-stream)
    file "$file"
    ;;
  *)
    file "$file"
    ;;
esac
EOF

chmod +x /usr/local/bin/preview-tui