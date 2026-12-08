#!/usr/bin/env python3
"""
Thumbnail Generator for RustOS Tutorials
=========================================
Generates thumbnails using Canva API, Pillow, or AI image generation.
Supports multiple aspect ratios and platform-specific formats.
"""

import json
import os
import requests
import sys
import tempfile
from pathlib import Path
from typing import Dict, List, Any, Optional
from dataclasses import dataclass
from enum import Enum
import yaml
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageEnhance

class ThumbnailGenerator(Enum):
    CANVA = "canva"
    PILLOW = "pillow"
    STABLE_DIFFUSION = "stable-diffusion"
    DALL_E = "dall-e"

@dataclass
class ThumbnailConfig:
    generator: ThumbnailGenerator = ThumbnailGenerator.PILLOW
    canva_api_key: str = ""
    canva_brand_kit_id: str = ""
    template_mapping: Dict[str, str] = None
    dimensions: Dict[str, str] = None
    style: Dict[str, Any] = None
    text_templates: Dict[str, Any] = None

    def __post_init__(self):
        if self.template_mapping is None:
            self.template_mapping = {}
        if self.dimensions is None:
            self.dimensions = {
                "youtube": "1280x720",
                "youtube_shorts": "1080x1920",
                "twitter": "1280x670",
                "linkedin": "1200x627"
            }
        if self.style is None:
            self.style = {
                "background": "gradient",
                "primary_color": "#DEA584",
                "secondary_color": "#1A1A2E",
                "accent_color": "#FF6B35",
                "font_primary": "Rajdhani",
                "font_secondary": "Inter",
                "logo_path": "",
                "watermark": True,
                "watermark_opacity": 0.15
            }
        if self.text_templates is None:
            self.text_templates = {
                "title_max_length": 50,
                "subtitle_max_length": 80,
                "include_episode_number": True,
                "include_duration": True,
                "include_difficulty_badge": True
            }

class PillowThumbnailGenerator:
    def __init__(self, config: ThumbnailConfig):
        self.config = config
        self.fonts = self._load_fonts()
    
    def _load_fonts(self) -> Dict[str, ImageFont.FreeTypeFont]:
        """Load fonts from assets or system."""
        fonts = {}
        font_paths = {
            "primary": "H:/rustos/documentation/tutorials/assets/fonts/Rajdhani-Bold.ttf",
            "secondary": "H:/rustos/documentation/tutorials/assets/fonts/Inter-Regular.ttf",
            "mono": "H:/rustos/documentation/tutorials/assets/fonts/JetBrainsMono-Regular.ttf"
        }
        
        for name, path in font_paths.items():
            try:
                if os.path.exists(path):
                    fonts[name] = ImageFont.truetype(path, 1)  # Size set later
                else:
                    # Fallback to system fonts
                    fallback = {
                        "primary": "DejaVuSans-Bold",
                        "secondary": "DejaVuSans",
                        "mono": "DejaVuSansMono"
                    }
                    fonts[name] = ImageFont.truetype(fallback[name], 1)
            except:
                fonts[name] = ImageFont.load_default()
        
        return fonts
    
    def parse_dimensions(self, dim_str: str) -> tuple:
        """Parse dimension string like '1280x720'."""
        w, h = dim_str.split("x")
        return int(w), int(h)
    
    def create_gradient_background(self, width: int, height: int, 
                                  colors: List[str], direction: str = "diagonal") -> Image.Image:
        """Create gradient background."""
        img = Image.new("RGB", (width, height), colors[0])
        draw = ImageDraw.Draw(img)
        
        if direction == "diagonal":
            for y in range(height):
                for x in range(width):
                    ratio = (x + y) / (width + height)
                    r = self._interpolate_color(colors[0], colors[1], ratio)
                    draw.point((x, y), fill=r)
        elif direction == "horizontal":
            for x in range(width):
                ratio = x / width
                r = self._interpolate_color(colors[0], colors[1], ratio)
                draw.line([(x, 0), (x, height)], fill=r)
        elif direction == "vertical":
            for y in range(height):
                ratio = y / height
                r = self._interpolate_color(colors[0], colors[1], ratio)
                draw.line([(0, y), (width, y)], fill=r)
        elif direction == "radial":
            cx, cy = width // 2, height // 2
            max_dist = (cx**2 + cy**2)**0.5
            for y in range(height):
                for x in range(width):
                    dist = ((x - cx)**2 + (y - cy)**2)**0.5
                    ratio = min(dist / max_dist, 1.0)
                    r = self._interpolate_color(colors[0], colors[1], ratio)
                    draw.point((x, y), fill=r)
        
        return img
    
    def _interpolate_color(self, color1: str, color2: str, ratio: float) -> tuple:
        """Interpolate between two hex colors."""
        c1 = tuple(int(color1.lstrip("#")[i:i+2], 16) for i in (0, 2, 4))
        c2 = tuple(int(color2.lstrip("#")[i:i+2], 16) for i in (0, 2, 4))
        return tuple(int(c1[i] + (c2[i] - c1[i]) * ratio) for i in range(3))
    
    def create_solid_background(self, width: int, height: int, color: str) -> Image.Image:
        """Create solid color background."""
        return Image.new("RGB", (width, height), color)
    
    def add_noise_texture(self, img: Image.Image, opacity: float = 0.03) -> Image.Image:
        """Add subtle noise texture."""
        import random
        noise = Image.effect_noise(img.size, 100).convert("L")
        noise = ImageEnhance.Brightness(noise).enhance(opacity)
        return Image.composite(img, Image.new("RGB", img.size, (0,0,0)), noise).convert("RGB")
    
    def add_vignette(self, img: Image.Image, strength: float = 0.3) -> Image.Image:
        """Add vignette effect."""
        width, height = img.size
        vignette = Image.new("L", (width, height), 255)
        draw = ImageDraw.Draw(vignette)
        
        for y in range(height):
            for x in range(width):
                cx, cy = width / 2, height / 2
                dist = ((x - cx)**2 + (y - cy)**2)**0.5
                max_dist = (cx**2 + cy**2)**0.5
                ratio = dist / max_dist
                alpha = int(255 * (1 - strength * ratio))
                draw.point((x, y), fill=alpha)
        
        img.putalpha(vignette)
        return img.convert("RGB")
    
    def draw_text_with_outline(self, draw: ImageDraw.Draw, position: tuple, text: str,
                              font: ImageFont.FreeTypeFont, fill: str, 
                              outline_fill: str, outline_width: int):
        """Draw text with outline."""
        x, y = position
        # Draw outline
        for dx in range(-outline_width, outline_width + 1):
            for dy in range(-outline_width, outline_width + 1):
                if dx != 0 or dy != 0:
                    draw.text((x + dx, y + dy), text, font=font, fill=outline_fill)
        # Draw main text
        draw.text((x, y), text, font=font, fill=fill)
    
    def wrap_text(self, text: str, font: ImageFont.FreeTypeFont, max_width: int) -> List[str]:
        """Wrap text to fit within max_width."""
        words = text.split()
        lines = []
        current_line = []
        
        for word in words:
            test_line = " ".join(current_line + [word])
            bbox = font.getbbox(test_line)
            if bbox[2] - bbox[0] <= max_width:
                current_line.append(word)
            else:
                if current_line:
                    lines.append(" ".join(current_line))
                current_line = [word]
        
        if current_line:
            lines.append(" ".join(current_line))
        
        return lines
    
    def generate(self, tutorial_data: Dict[str, Any], platform: str = "youtube",
                output_path: str = "") -> str:
        """Generate thumbnail for a tutorial."""
        # Get dimensions
        dim_str = self.config.dimensions.get(platform, "1280x720")
        width, height = self.parse_dimensions(dim_str)
        
        # Create base image
        style = self.config.style
        if style["background"] == "gradient":
            img = self.create_gradient_background(
                width, height,
                [style["secondary_color"], style["primary_color"]],
                "diagonal"
            )
        else:
            img = self.create_solid_background(width, height, style["secondary_color"])
        
        # Add texture
        img = self.add_noise_texture(img, 0.02)
        
        draw = ImageDraw.Draw(img)
        
        # Calculate font sizes based on image height
        base_size = height // 15
        title_font = self._get_scaled_font("primary", int(base_size * 1.3))
        subtitle_font = self._get_scaled_font("secondary", int(base_size * 0.8))
        badge_font = self._get_scaled_font("primary", int(base_size * 0.6))
        meta_font = self._get_scaled_font("secondary", int(base_size * 0.5))
        
        # Layout constants
        padding = width // 20
        content_width = width - 2 * padding
        center_x = width // 2
        
        # Episode number badge
        y_pos = padding
        if self.config.text_templates["include_episode_number"]:
            ep_num = tutorial_data.get("episode_number", "")
            if ep_num:
                badge_text = f"EP {ep_num}"
                bbox = badge_font.getbbox(badge_text)
                badge_w = bbox[2] - bbox[0] + 20
                badge_h = bbox[3] - bbox[1] + 10
                
                # Draw badge background
                badge_x = padding
                draw.rounded_rectangle(
                    [badge_x, y_pos, badge_x + badge_w, y_pos + badge_h],
                    radius=badge_h // 2,
                    fill=style["accent_color"]
                )
                # Draw badge text
                text_x = badge_x + (badge_w - (bbox[2] - bbox[0])) // 2
                text_y = y_pos + (badge_h - (bbox[3] - bbox[1])) // 2 - 2
                draw.text((text_x, text_y), badge_text, font=badge_font, fill="white")
                
                y_pos += badge_h + padding // 2
        
        # Difficulty badge
        if self.config.text_templates["include_difficulty_badge"]:
            difficulty = tutorial_data.get("difficulty", "")
            if difficulty:
                diff_text = difficulty.upper()
                bbox = badge_font.getbbox(diff_text)
                badge_w = bbox[2] - bbox[0] + 20
                badge_h = bbox[3] - bbox[1] + 10
                
                diff_colors = {
                    "beginner": "#4CAF50",
                    "intermediate": "#FF9800",
                    "advanced": "#F44336",
                    "expert": "#9C27B0"
                }
                diff_color = diff_colors.get(difficulty.lower(), style["accent_color"])
                
                badge_x = width - padding - badge_w
                draw.rounded_rectangle(
                    [badge_x, y_pos, badge_x + badge_w, y_pos + badge_h],
                    radius=badge_h // 2,
                    fill=diff_color
                )
                text_x = badge_x + (badge_w - (bbox[2] - bbox[0])) // 2
                text_y = y_pos + (badge_h - (bbox[3] - bbox[1])) // 2 - 2
                draw.text((text_x, text_y), diff_text, font=badge_font, fill="white")
        
        # Title
        title = tutorial_data.get("title", "")
        max_title_len = self.config.text_templates["title_max_length"]
        if len(title) > max_title_len:
            title = title[:max_title_len-3] + "..."
        
        title_lines = self.wrap_text(title, title_font, content_width)
        y_pos = height // 3
        
        for line in title_lines:
            bbox = title_font.getbbox(line)
            text_w = bbox[2] - bbox[0]
            text_h = bbox[3] - bbox[1]
            x_pos = center_x - text_w // 2
            self.draw_text_with_outline(
                draw, (x_pos, y_pos), line, title_font,
                "white", style["secondary_color"], 3
            )
            y_pos += text_h + 8
        
        # Subtitle / category
        subtitle = tutorial_data.get("subtitle", tutorial_data.get("category", ""))
        max_sub_len = self.config.text_templates["subtitle_max_length"]
        if len(subtitle) > max_sub_len:
            subtitle = subtitle[:max_sub_len-3] + "..."
        
        if subtitle:
            y_pos += 20
            sub_lines = self.wrap_text(subtitle, subtitle_font, content_width)
            for line in sub_lines[:2]:  # Max 2 lines
                bbox = subtitle_font.getbbox(line)
                text_w = bbox[2] - bbox[0]
                x_pos = center_x - text_w // 2
                self.draw_text_with_outline(
                    draw, (x_pos, y_pos), line, subtitle_font,
                    style["primary_color"], "white", 2
                )
                y_pos += bbox[3] - bbox[1] + 6
        
        # Duration
        if self.config.text_templates["include_duration"]:
            duration = tutorial_data.get("duration", "")
            if duration:
                y_pos = height - padding - 60
                dur_text = f"⏱ {duration}"
                bbox = meta_font.getbbox(dur_text)
                text_w = bbox[2] - bbox[0]
                x_pos = center_x - text_w // 2
                self.draw_text_with_outline(
                    draw, (x_pos, y_pos), dur_text, meta_font,
                    "white", style["secondary_color"], 2
                )
        
        # Logo
        if style["logo_path"] and os.path.exists(style["logo_path"]):
            logo = Image.open(style["logo_path"]).convert("RGBA")
            logo_size = height // 8
            logo.thumbnail((logo_size, logo_size), Image.Resampling.LANCZOS)
            logo_pos = (width - logo.width - padding, height - logo.height - padding)
            img.paste(logo, logo_pos, logo)
        
        # Watermark
        if style["watermark"]:
            watermark_text = "RustOS"
            wm_font = self._get_scaled_font("primary", int(base_size * 0.4))
            bbox = wm_font.getbbox(watermark_text)
            wm_w = bbox[2] - bbox[0]
            wm_h = bbox[3] - bbox[1]
            wm_x = (width - wm_w) // 2
            wm_y = height - wm_h - padding // 2
            
            # Create watermark layer
            wm_layer = Image.new("RGBA", (width, height), (0, 0, 0, 0))
            wm_draw = ImageDraw.Draw(wm_layer)
            wm_color = (*tuple(int(style["primary_color"].lstrip("#")[i:i+2], 16) for i in (0, 2, 4)), 
                       int(255 * style["watermark_opacity"]))
            wm_draw.text((wm_x, wm_y), watermark_text, font=wm_font, fill=wm_color)
            
            img = Image.alpha_composite(img.convert("RGBA"), wm_layer).convert("RGB")
        
        # Save
        if not output_path:
            output_path = f"thumbnail_{tutorial_data.get('id', 'tutorial')}_{platform}.png"
        
        img.save(output_path, "PNG", quality=95)
        return output_path
    
    def _get_scaled_font(self, font_name: str, size: int) -> ImageFont.FreeTypeFont:
        """Get font at specific size."""
        try:
            if font_name in self.fonts and hasattr(self.fonts[font_name], 'path'):
                return ImageFont.truetype(self.fonts[font_name].path, size)
            else:
                # Use default with size
                return ImageFont.truetype("DejaVuSans-Bold" if font_name == "primary" else "DejaVuSans", size)
        except:
            return ImageFont.load_default()


class CanvaThumbnailGenerator:
    def __init__(self, config: ThumbnailConfig):
        self.config = config
        self.api_key = config.canva_api_key or os.getenv("CANVA_API_KEY")
        self.base_url = "https://api.canva.com/v1"
        self.headers = {
            "Authorization": f"Bearer {self.api_key}",
            "Content-Type": "application/json"
        }
    
    def generate(self, tutorial_data: Dict[str, Any], platform: str = "youtube",
                output_path: str = "") -> str:
        """Generate thumbnail using Canva API."""
        if not self.api_key:
            raise ValueError("Canva API key not configured")
        
        # Get template ID for category
        category = tutorial_data.get("category", "getting-started")
        template_id = self.config.template_mapping.get(category, "default_template")
        
        # Prepare design data
        design_data = {
            "template_id": template_id,
            "data": {
                "title": tutorial_data.get("title", ""),
                "subtitle": tutorial_data.get("subtitle", tutorial_data.get("category", "")),
                "episode": tutorial_data.get("episode_number", ""),
                "duration": tutorial_data.get("duration", ""),
                "difficulty": tutorial_data.get("difficulty", ""),
                "colors": {
                    "primary": self.config.style["primary_color"],
                    "secondary": self.config.style["secondary_color"],
                    "accent": self.config.style["accent_color"]
                }
            },
            "format": platform
        }
        
        # Create design
        response = requests.post(
            f"{self.base_url}/designs",
            headers=self.headers,
            json=design_data
        )
        
        if response.status_code != 201:
            raise RuntimeError(f"Canva API error: {response.text}")
        
        design = response.json()
        design_id = design["id"]
        
        # Export design
        export_data = {
            "format": "png",
            "quality": "high",
            "dimensions": self.config.dimensions.get(platform, "1280x720")
        }
        
        response = requests.post(
            f"{self.base_url}/designs/{design_id}/export",
            headers=self.headers,
            json=export_data
        )
        
        if response.status_code != 200:
            raise RuntimeError(f"Canva export error: {response.text}")
        
        export_result = response.json()
        download_url = export_result["download_url"]
        
        # Download image
        img_response = requests.get(download_url)
        if img_response.status_code != 200:
            raise RuntimeError("Failed to download thumbnail")
        
        if not output_path:
            output_path = f"thumbnail_{tutorial_data.get('id', 'tutorial')}_{platform}.png"
        
        with open(output_path, "wb") as f:
            f.write(img_response.content)
        
        return output_path


class ThumbnailManager:
    def __init__(self, config_path: str = None):
        self.config = self._load_config(config_path)
        self.generators = {
            ThumbnailGenerator.PILLOW: PillowThumbnailGenerator(self.config),
            ThumbnailGenerator.CANVA: CanvaThumbnailGenerator(self.config)
        }
    
    def _load_config(self, config_path: str) -> ThumbnailConfig:
        """Load thumbnail config from pipeline.yaml."""
        if config_path is None:
            config_path = "H:/rustos/documentation/tutorials/config/pipeline.yaml"
        
        with open(config_path) as f:
            pipeline = yaml.safe_load(f)
        
        thumb_config = pipeline["thumbnails"]
        
        return ThumbnailConfig(
            generator=ThumbnailGenerator(thumb_config["generator"]),
            canva_api_key=thumb_config.get("canva", {}).get("api_key_env", ""),
            canva_brand_kit_id=thumb_config.get("canva", {}).get("brand_kit_id", ""),
            template_mapping=thumb_config.get("canva", {}).get("template_mapping", {}),
            dimensions=thumb_config["dimensions"],
            style=thumb_config["style"],
            text_templates=thumb_config["text_templates"]
        )
    
    def generate_all_platforms(self, tutorial_data: Dict[str, Any], 
                              output_dir: str) -> Dict[str, str]:
        """Generate thumbnails for all platforms."""
        output_dir = Path(output_dir)
        output_dir.mkdir(parents=True, exist_ok=True)
        
        generator = self.generators[self.config.generator]
        results = {}
        
        for platform in self.config.dimensions:
            try:
                output_path = output_dir / f"{tutorial_data['id']}_{platform}.png"
                result = generator.generate(tutorial_data, platform, str(output_path))
                results[platform] = result
                print(f"  ✓ {platform}: {result}")
            except Exception as e:
                print(f"  ✗ {platform}: {e}")
                results[platform] = ""
        
        return results
    
    def generate_batch(self, tutorials: List[Dict], output_dir: str) -> Dict[str, Dict]:
        """Generate thumbnails for multiple tutorials."""
        results = {}
        for tut in tutorials:
            print(f"\nGenerating thumbnails for: {tut.get('title', tut['id'])}")
            results[tut["id"]] = self.generate_all_platforms(tut, output_dir)
        return results


def create_thumbnail_templates(output_dir: str):
    """Create Canva template specifications."""
    templates = {
        "getting-started": {
            "name": "RustOS Getting Started Template",
            "elements": [
                {"type": "background", "style": "gradient", "colors": ["#1A1A2E", "#DEA584"]},
                {"type": "badge", "position": "top-left", "text": "EP {episode}", "style": "accent"},
                {"type": "title", "position": "center", "font": "Rajdhani Bold", "max_chars": 50},
                {"type": "subtitle", "position": "below-title", "font": "Inter", "color": "#DEA584"},
                {"type": "difficulty", "position": "top-right", "style": "badge"},
                {"type": "logo", "position": "bottom-right"},
                {"type": "watermark", "position": "bottom-center", "text": "RustOS", "opacity": 0.15}
            ]
        },
        "package-management": {
            "name": "RustOS Package Management Template",
            "elements": [
                {"type": "background", "style": "gradient", "colors": ["#1A1A2E", "#4CAF50"]},
                {"type": "icon", "position": "left", "icon": "package-box"},
                {"type": "title", "position": "center-right", "font": "Rajdhani Bold"}
            ]
        },
        "desktop": {
            "name": "RustOS Desktop Template",
            "elements": [
                {"type": "background", "style": "gradient", "colors": ["#1A1A2E", "#9C27B0"]},
                {"type": "icon", "position": "left", "icon": "monitor"}
            ]
        },
        "development": {
            "name": "RustOS Development Template",
            "elements": [
                {"type": "background", "style": "gradient", "colors": ["#1A1A2E", "#2196F3"]},
                {"type": "icon", "position": "left", "icon": "code-brackets"}
            ]
        },
        "administration": {
            "name": "RustOS Administration Template",
            "elements": [
                {"type": "background", "style": "gradient", "colors": ["#1A1A2E", "#FF5722"]},
                {"type": "icon", "position": "left", "icon": "server"}
            ]
        },
        "kernel": {
            "name": "RustOS Kernel Template",
            "elements": [
                {"type": "background", "style": "gradient", "colors": ["#1A1A2E", "#795548"]},
                {"type": "icon", "position": "left", "icon": "microchip"}
            ]
        },
        "containers": {
            "name": "RustOS Containers Template",
            "elements": [
                {"type": "background", "style": "gradient", "colors": ["#1A1A2E", "#00BCD4"]},
                {"type": "icon", "position": "left", "icon": "docker-container"}
            ]
        }
    }
    
    output_path = Path(output_dir) / "canva_templates.json"
    output_path.parent.mkdir(parents=True, exist_ok=True)
    
    with open(output_path, "w") as f:
        json.dump(templates, f, indent=2)
    
    print(f"Canva template specs created at {output_path}")


def main():
    import argparse
    parser = argparse.ArgumentParser(description="Generate tutorial thumbnails")
    parser.add_argument("--tutorial", help="Single tutorial JSON file")
    parser.add_argument("--batch", help="Batch tutorials JSON file")
    parser.add_argument("-o", "--output", default="output/thumbnails", help="Output directory")
    parser.add_argument("--platform", nargs="+", default=["youtube"], help="Platforms to generate")
    parser.add_argument("--create-templates", help="Create Canva template specs")
    args = parser.parse_args()
    
    if args.create_templates:
        create_thumbnail_templates(args.create_templates)
        return
    
    manager = ThumbnailManager()
    
    if args.batch:
        with open(args.batch) as f:
            tutorials = json.load(f)
        results = manager.generate_batch(tutorials, args.output)
    elif args.tutorial:
        with open(args.tutorial) as f:
            tutorial = json.load(f)
        results = {tutorial["id"]: manager.generate_all_platforms(tutorial, args.output)}
    else:
        print("Please provide --tutorial or --batch")
        return
    
    # Save results
    with open(Path(args.output) / "generation_results.json", "w") as f:
        json.dump(results, f, indent=2)
    
    print(f"\nResults saved to {args.output}/generation_results.json")

if __name__ == "__main__":
    main()