#!/usr/bin/env python3
# generate-wallpaper.py - Generate yamiwall-style animated wallpapers
# Supports: Catppuccin, Dracula, Nord themes
# Output: PNG suitable for lock screen and desktop background

import argparse
import sys
import math
import random
from pathlib import Path

try:
    from PIL import Image, ImageDraw, ImageFilter
except ImportError:
    print("PIL/Pillow not installed. Install with: pip install pillow")
    sys.exit(1)

# =============================================================================
# THEME DEFINITIONS
# =============================================================================

THEMES = {
    "catppuccin-mocha": {
        "name": "Catppuccin Mocha",
        "bg": (0x1e, 0x1e, 0x2e),
        "mantle": (0x18, 0x18, 0x25),
        "crust": (0x11, 0x11, 0x1b),
        "accent": (0xcba, 0x6f, 0xf7),  # mauve
        "accent2": (0x89, 0xb4, 0xfa),  # blue
        "accent3": (0xa6, 0xe3, 0xa1),  # green
        "surface0": (0x31, 0x32, 0x44),
        "surface1": (0x45, 0x47, 0x5a),
        "surface2": (0x58, 0x5b, 0x70),
        "text": (0xcd, 0xd6, 0xf4),
        "subtext0": (0xa6, 0xad, 0xc8),
    },
    "catppuccin-latte": {
        "name": "Catppuccin Latte",
        "bg": (0xe6, 0xe9, 0xf0),
        "mantle": (0xcc, 0xd0, 0xda),
        "crust": (0xac, 0xb0, 0xbe),
        "accent": (0x88, 0x39, 0xef),  # mauve
        "accent2": (0x1e, 0x66, 0xf5),  # blue
        "accent3": (0x40, 0xa0, 0x2b),  # green
        "surface0": (0xac, 0xb0, 0xbe),
        "surface1": (0x9c, 0xa0, 0xb0),
        "surface2": (0x8c, 0x8f, 0xa8),
        "text": (0x4c, 0x4f, 0x69),
        "subtext0": (0x6c, 0x6f, 0x85),
    },
    "dracula": {
        "name": "Dracula",
        "bg": (0x28, 0x2a, 0x36),
        "mantle": (0x21, 0x22, 0x2c),
        "crust": (0x1e, 0x1f, 0x29),
        "accent": (0xbd, 0x93, 0xf9),  # purple
        "accent2": (0x8b, 0xe9, 0xfd),  # cyan
        "accent3": (0x50, 0xfa, 0x7b),  # green
        "surface0": (0x44, 0x47, 0x5a),
        "surface1": (0x62, 0x72, 0xa4),
        "surface2": (0xf8, 0xf8, 0xf2),
        "text": (0xf8, 0xf8, 0xf2),
        "subtext0": (0xbd, 0x93, 0xf9),
    },
    "nord": {
        "name": "Nord",
        "bg": (0x2e, 0x34, 0x40),
        "mantle": (0x3b, 0x42, 0x52),
        "crust": (0x24, 0x29, 0x33),
        "accent": (0x81, 0xa1, 0xc1),  # frost blue
        "accent2": (0x88, 0xc0, 0xd0),  # frost cyan
        "accent3": (0xa3, 0xbe, 0x8c),  # green
        "surface0": (0x43, 0x4c, 0x5e),
        "surface1": (0x4c, 0x56, 0x6a),
        "surface2": (0xd8, 0xde, 0xe9),
        "text": (0xd8, 0xde, 0xe9),
        "subtext0": (0x81, 0xa1, 0xc1),
    },
    "yamiwall": {
        "name": "Yamiwall (Original)",
        "bg": (0x07, 0x06, 0x0c),
        "mantle": (0x0d, 0x0b, 0x18),
        "crust": (0x03, 0x02, 0x08),
        "accent": (0xd9, 0x57, 0x7c),  # sakura pink
        "accent2": (0xf2, 0xc3, 0x5a),  # gold
        "accent3": (0x56, 0x30, 0x4f),  # dark purple
        "surface0": (0x16, 0x12, 0x29),
        "surface1": (0x2d, 0x24, 0x4a),
        "surface2": (0x56, 0x30, 0x4f),
        "text": (0xec, 0xe6, 0xff),
        "subtext0": (0xa8, 0x9f, 0xc7),
    },
}

# =============================================================================
# PATTERN GENERATORS
# =============================================================================

def generate_noise(width, height, scale=1.0, octaves=4, persistence=0.5):
    """Generate Perlin-like noise"""
    noise = [[0.0 for _ in range(width)] for _ in range(height)]
    
    for octave in range(octaves):
        freq = 2 ** octave
        amp = persistence ** octave
        step = max(1, int(scale / freq))
        
        # Generate random values at grid points
        grid_w = (width // step) + 2
        grid_h = (height // step) + 2
        grid = [[random.random() for _ in range(grid_w)] for _ in range(grid_h)]
        
        # Bilinear interpolation
        for y in range(height):
            for x in range(width):
                gx = x / step
                gy = y / step
                x0, y0 = int(gx), int(gy)
                x1, y1 = x0 + 1, y0 + 1
                
                fx = gx - x0
                fy = gy - y0
                
                # Smooth interpolation
                fx = fx * fx * (3 - 2 * fx)
                fy = fy * fy * (3 - 2 * fy)
                
                v00 = grid[y0][x0]
                v10 = grid[y0][x1]
                v01 = grid[y1][x0]
                v11 = grid[y1][x1]
                
                ix0 = v00 * (1 - fx) + v10 * fx
                ix1 = v01 * (1 - fx) + v11 * fx
                val = ix0 * (1 - fy) + ix1 * fy
                
                noise[y][x] += val * amp
    
    return noise


def generate_wave_pattern(width, height, theme, time_offset=0):
    """Generate yamiwall-style wave pattern"""
    img = Image.new('RGBA', (width, height), theme['bg'] + (255,))
    draw = ImageDraw.Draw(img)
    
    # Number of wave layers
    num_layers = 6
    base_freq = 0.008
    
    for layer in range(num_layers):
        freq = base_freq * (layer + 1) * 0.7
        amplitude = height * 0.08 * (num_layers - layer) / num_layers
        phase = time_offset * 0.5 + layer * 1.3
        color = theme['accent'] if layer % 2 == 0 else theme['accent2']
        alpha = int(180 * (num_layers - layer) / num_layers)
        
        # Draw wave as polygon
        points = []
        for x in range(0, width + 1, 4):
            y = height * 0.5 + amplitude * math.sin(freq * x + phase)
            # Add some noise
            y += random.uniform(-2, 2)
            points.append((x, int(y)))
        
        # Close polygon at bottom
        points.append((width, height))
        points.append((0, height))
        
        # Draw with gradient-like effect
        for i in range(len(points) - 1):
            x1, y1 = points[i]
            x2, y2 = points[i + 1]
            if i < len(points) - 3:
                draw.line([x1, y1, x2, y2], fill=color + (alpha,), width=2)
    
    return img


def generate_particles(width, height, theme, count=200):
    """Generate floating particles"""
    img = Image.new('RGBA', (width, height), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    
    for _ in range(count):
        x = random.randint(0, width)
        y = random.randint(0, height)
        size = random.randint(1, 4)
        alpha = random.randint(30, 120)
        color = random.choice([theme['accent'], theme['accent2'], theme['accent3'], theme['text']])
        
        # Draw particle with glow
        for r in range(size, 0, -1):
            draw.ellipse([x-r, y-r, x+r, y+r], fill=color + (alpha // (size - r + 1),))
    
    return img


def generate_geometric_shapes(width, height, theme):
    """Generate subtle geometric shapes"""
    img = Image.new('RGBA', (width, height), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    
    # Grid of subtle circles
    spacing = 80
    for gx in range(-spacing, width + spacing, spacing):
        for gy in range(-spacing, height + spacing, spacing):
            # Add some randomness
            x = gx + random.randint(-20, 20)
            y = gy + random.randint(-20, 20)
            r = random.randint(2, 8)
            alpha = random.randint(10, 40)
            color = random.choice([theme['accent'], theme['surface0'], theme['surface1']])
            draw.ellipse([x-r, y-r, x+r, y+r], outline=color + (alpha,), width=1)
    
    return img


def generate_lock_wallpaper(width, height, theme_name, output_path, style="yamiwall"):
    """Generate a lock screen wallpaper"""
    theme = THEMES.get(theme_name, THEMES["catppuccin-mocha"])
    
    print(f"Generating {style} wallpaper ({width}x{height}) with theme: {theme['name']}")
    
    # Base background
    if style == "yamiwall":
        # Yamiwall style: dark with waves
        img = Image.new('RGBA', (width, height), theme['bg'] + (255,))
        
        # Add subtle gradient
        gradient = Image.new('RGBA', (width, height), (0, 0, 0, 0))
        gdraw = ImageDraw.Draw(gradient)
        for y in range(height):
            alpha = int(30 * (y / height))
            gdraw.line([(0, y), (width, y)], fill=theme['mantle'] + (alpha,))
        img = Image.alpha_composite(img, gradient)
        
        # Add wave pattern
        waves = generate_wave_pattern(width, height, theme, random.random() * 100)
        img = Image.alpha_composite(img, waves)
        
        # Add particles
        particles = generate_particles(width, height, theme, 150)
        img = Image.alpha_composite(img, particles)
        
        # Add geometric shapes
        geo = generate_geometric_shapes(width, height, theme)
        img = Image.alpha_composite(img, geo)
        
        # Add subtle vignette
        vignette = Image.new('RGBA', (width, height), (0, 0, 0, 0))
        vdraw = ImageDraw.Draw(vignette)
        for i in range(min(width, height) // 2):
            alpha = int(60 * (i / (min(width, height) // 2)) ** 2)
            vdraw.rectangle([i, i, width-i, height-i], outline=(0, 0, 0, alpha))
        img = Image.alpha_composite(img, vignette)
        
        # Blur slightly for dreamy effect
        img = img.filter(ImageFilter.GaussianBlur(radius=0.5))
        
    elif style == "solid":
        # Solid color with subtle pattern
        img = Image.new('RGBA', (width, height), theme['bg'] + (255,))
        draw = ImageDraw.Draw(img)
        
        # Subtle grid pattern
        for x in range(0, width, 40):
            draw.line([(x, 0), (x, height)], fill=theme['surface0'] + (20,))
        for y in range(0, height, 40):
            draw.line([(0, y), (width, y)], fill=theme['surface0'] + (20,))
        
        # Center accent circle
        cx, cy = width // 2, height // 2
        for r in range(min(width, height) // 3, 0, -10):
            alpha = int(20 * (1 - r / (min(width, height) // 3)))
            draw.ellipse([cx-r, cy-r, cx+r, cy+r], outline=theme['accent'] + (alpha,), width=2)
        
    elif style == "gradient":
        # Gradient background
        img = Image.new('RGBA', (width, height), (0, 0, 0, 0))
        draw = ImageDraw.Draw(img)
        
        for y in range(height):
            t = y / height
            # Interpolate between bg and mantle
            r = int(theme['bg'][0] * (1-t) + theme['mantle'][0] * t)
            g = int(theme['bg'][1] * (1-t) + theme['mantle'][1] * t)
            b = int(theme['bg'][2] * (1-t) + theme['mantle'][2] * t)
            draw.line([(0, y), (width, y)], fill=(r, g, b, 255))
        
        # Add accent line
        cy = height // 2
        draw.line([(0, cy), (width, cy)], fill=theme['accent'] + (80,), width=3)
        
    else:
        raise ValueError(f"Unknown style: {style}")
    
    # Save
    img.save(output_path, 'PNG')
    print(f"Saved to: {output_path}")
    return output_path


def generate_all_themes(output_dir, width=1920, height=1080):
    """Generate wallpapers for all themes"""
    output_dir = Path(output_dir)
    output_dir.mkdir(parents=True, exist_ok=True)
    
    for theme_name in THEMES:
        for style in ["yamiwall", "solid", "gradient"]:
            filename = f"{theme_name}_{style}_{width}x{height}.png"
            output_path = output_dir / filename
            generate_lock_wallpaper(width, height, theme_name, output_path, style)


# =============================================================================
# MAIN
# =============================================================================

def main():
    parser = argparse.ArgumentParser(description="Generate yamiwall-style wallpapers")
    parser.add_argument("output", help="Output file path")
    parser.add_argument("--theme", default="catppuccin-mocha", choices=list(THEMES.keys()),
                        help="Theme to use")
    parser.add_argument("--style", default="yamiwall", choices=["yamiwall", "solid", "gradient"],
                        help="Wallpaper style")
    parser.add_argument("--width", type=int, default=1920, help="Width in pixels")
    parser.add_argument("--height", type=int, default=1080, help="Height in pixels")
    parser.add_argument("--all", action="store_true", help="Generate all themes/styles")
    parser.add_argument("--output-dir", default="./wallpapers", help="Output directory for --all")
    
    args = parser.parse_args()
    
    if args.all:
        generate_all_themes(args.output_dir, args.width, args.height)
    else:
        generate_lock_wallpaper(args.width, args.height, args.theme, args.output, args.style)


if __name__ == "__main__":
    main()