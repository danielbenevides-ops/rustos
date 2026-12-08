#!/bin/bash
# Audio Visualizer for Waybar - Uses PipeWire/PulseAudio + cava or custom FFT
# Outputs JSON for waybar custom module

set -euo pipefail

# Configuration
BARS=20
BAR_CHARS=("▁" "▂" "▃" "▄" "▅" "▆" "▇" "█")
COLORS=("#a6e3a1" "#94e2d5" "#89dceb" "#74c7ec" "#89b4fa" "#b4befe" "#cba6f7" "#f5c2e7")

# Get monitor source (PipeWire)
get_monitor_source() {
    pw-dump | jq -r '.[] | select(.type == "PipeWire:Interface:Node" and .info.props."media.class" == "Audio/Source" and .info.props."node.name" | contains("monitor")) | .info.props."node.name"' | head -1
}

# Try to use cava if available
if command -v cava &> /dev/null; then
    # Use cava with raw output
    cava -p <(cat <<EOF
[general]
bars = $BARS
framerate = 60
autosens = 1
overshoot = 20
lower_cut_off_freq = 50
higher_cut_off_freq = 10000

[output]
method = raw
raw_target = /dev/stdout
data_format = ascii
ascii_max_range = 7
EOF
    ) 2>/dev/null | while IFS= read -r line; do
        # Parse cava output (numbers 0-7)
        output=""
        for ((i=0; i<${#line}; i++)); do
            char="${line:i:1}"
            if [[ "$char" =~ ^[0-7]$ ]]; then
                bar_char="${BAR_CHARS[$char]}"
                color_idx=$((char % ${#COLORS[@]}))
                output+="<span color='${COLORS[$color_idx]}'>$bar_char</span>"
            fi
        done
        echo "{\"text\":\"$output\",\"class\":\"visualizer\",\"tooltip\":\"Audio Visualizer\"}"
    done
    exit 0
fi

# Fallback: Use parecord + custom FFT (simpler but works)
# This creates a simulated visualizer based on audio levels
MONITOR=$(get_monitor_source)
if [[ -z "$MONITOR" ]]; then
    MONITOR="@DEFAULT_MONITOR@"
fi

# Use pw-record to get raw audio data and compute simple levels
pw-record --target="$MONITOR" --format=S16_LE --rate=44100 --channels=1 - 2>/dev/null | \
while true; do
    # Read 1024 samples (approx 23ms at 44.1kHz)
    read -N 2048 raw_data || break

    # Simple RMS calculation using od and awk
    rms=$(echo "$raw_data" | od -An -tu2 -w2 | awk '
        {sum += $1 * $1; count++}
        END {if (count > 0) print int(sqrt(sum/count) / 32768 * 8); else print 0}
    ')

    # Clamp to 0-7
    rms=${rms:-0}
    if [[ $rms -gt 7 ]]; then rms=7; fi
    if [[ $rms -lt 0 ]]; then rms=0; fi

    # Generate visualizer output with some persistence
    output=""
    for ((i=0; i<BARS; i++)); do
        # Add some variation per bar
        bar_level=$(( (rms + RANDOM % 3) > 7 ? 7 : (rms + RANDOM % 3) ))
        bar_char="${BAR_CHARS[$bar_level]}"
        color_idx=$((bar_level % ${#COLORS[@]}))
        output+="<span color='${COLORS[$color_idx]}'>$bar_char</span>"
    done

    echo "{\"text\":\"$output\",\"class\":\"visualizer\",\"tooltip\":\"Audio Visualizer\"}"

    # Small delay to control framerate (~60fps)
    sleep 0.016
done