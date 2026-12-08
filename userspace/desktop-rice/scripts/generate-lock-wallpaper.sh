#!/bin/bash
# generate-lock-wallpaper.sh - Generate yamiwall-inspired lock screen wallpaper
# Uses ImageMagick to create a wallpaper matching the yamiwall "lago" scene aesthetic

set -euo pipefail

OUTPUT="${1:-$HOME/Pictures/wallpapers/yamiwall_lock.png}"
WIDTH="${2:-1920}"
HEIGHT="${3:-1080}"

# yamiwall color palette
BG="#07060c"           # Deep graphite
SURFACE="#0d0b18"      # Dark graphite
OVERLAY="#161229"      # Overlay
ACCENT="#d9577c"       # Sakura accent
ACCENT_HI="#f2c35a"    # Accent highlight
MOON="#f4ece0"         # Moon color
MOON2="#d8cabf"        # Moon secondary
GLOW="#8d7296"         # Glow color

mkdir -p "$(dirname "$OUTPUT")"

# Check for ImageMagick
if command -v magick &> /dev/null; then
    IMG_CMD="magick"
elif command -v convert &> /dev/null; then
    IMG_CMD="convert"
else
    echo "Error: ImageMagick not found (need 'magick' or 'convert')" >&2
    exit 1
fi

echo "Generating lock wallpaper: ${WIDTH}x${HEIGHT} -> $OUTPUT"

# Calculate positions (proportional to yamiwall.c)
MOON_X=$((WIDTH * 70 / 100))
MOON_Y=$((HEIGHT * 30 / 100))
MOON_R=$((HEIGHT / 18))
GLOW_R=$((HEIGHT / 9))

# Generate using ImageMagick
$IMG_CMD -size "${WIDTH}x${HEIGHT}" xc:"$BG" \
    \( -size "${WIDTH}x${HEIGHT}" gradient:"$BG-$SURFACE-$OVERLAY-#241a3b-#382347" -rotate 90 \) \
    -compose blend -define compose:args=50 -composite \
    \( -size "${WIDTH}x${HEIGHT}" xc:none -fill "$ACCENT" -draw "circle $MOON_X,$MOON_Y $((MOON_X + MOON_R)),$MOON_Y" -blur 0x20 \) \
    -compose screen -composite \
    \( -size "${WIDTH}x${HEIGHT}" xc:none -fill "$MOON" -draw "circle $MOON_X,$MOON_Y $((MOON_X + MOON_R / 3)),$MOON_Y" \) \
    -composite \
    \( -size "${WIDTH}x${HEIGHT}" xc:none -fill "$MOON2" -draw "circle $((MOON_X + MOON_R / 10)),$((MOON_Y - MOON_R / 10)) $((MOON_X + MOON_R / 5)),$((MOON_Y - MOON_R / 5))" \) \
    -composite \
    \( -size "${WIDTH}x${HEIGHT}" xc:none -fill "$GLOW" -draw "circle $MOON_X,$MOON_Y $((MOON_X + GLOW_R)),$MOON_Y" -blur 0x40 \) \
    -compose screen -composite \
    "$OUTPUT"

echo "Lock wallpaper generated successfully!"

# Also generate a simpler version for lower resolution displays
SIMPLE_OUTPUT="${OUTPUT%.png}_simple.png"
$IMG_CMD -size "${WIDTH}x${HEIGHT}" xc:"$BG" \
    \( -size "${WIDTH}x${HEIGHT}" gradient:"$BG-$SURFACE-$OVERLAY" -rotate 90 \) \
    -compose blend -define compose:args=40 -composite \
    \( -size "${WIDTH}x${HEIGHT}" xc:none -fill "$ACCENT" -draw "circle $MOON_X,$MOON_Y $((MOON_X + MOON_R)),$MOON_Y" -blur 0x15 \) \
    -compose screen -composite \
    \( -size "${WIDTH}x${HEIGHT}" xc:none -fill "$MOON" -draw "circle $MOON_X,$MOON_Y $((MOON_X + MOON_R / 3)),$MOON_Y" \) \
    -composite \
    "$SIMPLE_OUTPUT"

echo "Simple variant generated: $SIMPLE_OUTPUT"