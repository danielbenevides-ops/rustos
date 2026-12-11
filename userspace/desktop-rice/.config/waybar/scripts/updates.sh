#!/bin/bash
# System Updates Checker for Waybar
# Checks pacman/AUR/Flatpak updates
# Note: checkuprequires pacman-contrib; yay/flatpak optional

set -euo pipefail

# Check pacman updates
pacman_updates=$(checkupdates 2>/dev/null | wc -l || echo "0")

# Check AUR updates (yay)
aur_updates="0"
if command -v yay &> /dev/null; then
    aur_updates=$(yay -Qum 2>/dev/null | wc -l || echo "0")
fi

# Check flatpak updates
flatpak_updates="0"
if command -v flatpak &> /dev/null; then
    flatpak_updates=$(flatpak remote-ls --updates 2>/dev/null | wc -l || echo "0")
fi

total=$((pacman_updates + aur_updates + flatpak_updates))

# Build output
if [[ $total -eq 0 ]]; then
    output="󰮯"
    tooltip="No updates available"
    class="up-to-date"
else
    parts=()
    [[ $pacman_updates -gt 0 ]] && parts+=("$pacman_updates")
    [[ $aur_updates -gt 0 ]] && parts+=("$aur_updates")
    [[ $flatpak_updates -gt 0 ]] && parts+=("$flatpak_updates")
    output="󰮯 ${parts[*]}"
    tooltip="Updates: $total total\\nPacman: $pacman_updates\\nAUR: $aur_updates\\nFlatpak: $flatpak_updates"
    class="has-updates"
fi

echo "{\"text\":\"$output\",\"class\":\"$class\",\"tooltip\":\"$tooltip\"}"