#!/usr/bin/env python3
# screenshot.py - Capture screenshots on failure (ffmpeg + PIL)
# Usage: python3 screenshot.py <vnc_port> <output_path> [options]

import argparse
import subprocess
import sys
import os
import time
import logging
from pathlib import Path
from datetime import datetime
from typing import Optional, Tuple

try:
    from PIL import Image, ImageDraw, ImageFont
    PIL_AVAILABLE = True
except ImportError:
    PIL_AVAILABLE = False

# Configure logging
logging.basicConfig(
    level=logging.INFO,
    format='%(asctime)s - %(levelname)s - %(message)s'
)
logger = logging.getLogger(__name__)


class ScreenshotCapture:
    def __init__(self, vnc_port: int, output_dir: str, timeout: int = 10):
        self.vnc_port = vnc_port
        self.output_dir = Path(output_dir)
        self.output_dir.mkdir(parents=True, exist_ok=True)
        self.timeout = timeout
        self.vnc_host = "localhost"
        
    def capture_ffmpeg(self, output_path: Path) -> bool:
        """Capture screenshot using ffmpeg from VNC."""
        cmd = [
            "ffmpeg", "-y",
            "-vnc", f"{self.vnc_host}:{self.vnc_port}",
            "-vframes", "1",
            "-f", "image2",
            str(output_path)
        ]
        
        try:
            logger.info(f"Running ffmpeg: {' '.join(cmd)}")
            result = subprocess.run(
                cmd,
                capture_output=True,
                text=True,
                timeout=self.timeout
            )
            
            if result.returncode == 0 and output_path.exists():
                logger.info(f"Screenshot saved to {output_path}")
                return True
            else:
                logger.error(f"ffmpeg failed: {result.stderr}")
                return False
                
        except subprocess.TimeoutExpired:
            logger.error(f"ffmpeg timeout after {self.timeout}s")
            return False
        except FileNotFoundError:
            logger.error("ffmpeg not found in PATH")
            return False
        except Exception as e:
            logger.error(f"ffmpeg error: {e}")
            return False
    
    def capture_pil_vnc(self, output_path: Path) -> bool:
        """Capture screenshot using PIL via VNC (requires vncdotool or similar)."""
        if not PIL_AVAILABLE:
            logger.warning("PIL not available")
            return False
            
        # Try using vncdotool if available
        try:
            import vncdotool
            client = vncdotool.connect(f"{self.vnc_host}:{self.vnc_port}")
            client.captureScreen(str(output_path))
            client.disconnect()
            logger.info(f"Screenshot saved via vncdotool to {output_path}")
            return True
        except ImportError:
            logger.debug("vncdotool not available")
        except Exception as e:
            logger.error(f"vncdotool error: {e}")
        
        return False
    
    def capture_qemu_monitor(self, output_path: Path, monitor_socket: str) -> bool:
        """Capture screenshot via QEMU monitor (requires QMP)."""
        try:
            import socket
            import json
            
            sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            sock.settimeout(5)
            sock.connect(monitor_socket)
            
            # Negotiate QMP
            sock.recv(4096)  # Greeting
            sock.sendall(b'{"execute": "qmp_capabilities"}\n')
            sock.recv(4096)
            
            # Take screenshot
            screenshot_cmd = {
                "execute": "screendump",
                "arguments": {"filename": str(output_path)}
            }
            sock.sendall((json.dumps(screenshot_cmd) + "\n").encode())
            response = sock.recv(4096)
            sock.close()
            
            if output_path.exists():
                logger.info(f"Screenshot saved via QMP to {output_path}")
                return True
            else:
                logger.error(f"QMP screenshot failed: {response}")
                return False
                
        except Exception as e:
            logger.error(f"QMP error: {e}")
            return False
    
    def add_metadata(self, image_path: Path, test_name: str, timestamp: str, 
                     status: str, details: str = "") -> bool:
        """Add metadata overlay to screenshot using PIL."""
        if not PIL_AVAILABLE:
            return False
            
        try:
            img = Image.open(image_path)
            draw = ImageDraw.Draw(img)
            
            # Try to load a font
            try:
                font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 16)
                font_bold = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 20)
            except:
                font = ImageFont.load_default()
                font_bold = font
            
            # Draw semi-transparent background for text
            overlay = Image.new('RGBA', img.size, (0, 0, 0, 0))
            overlay_draw = ImageDraw.Draw(overlay)
            
            # Metadata lines
            lines = [
                f"Test: {test_name}",
                f"Time: {timestamp}",
                f"Status: {status}",
            ]
            if details:
                lines.append(f"Details: {details}")
            
            # Calculate text area
            line_height = 25
            padding = 10
            text_width = max(draw.textlength(line, font=font) for line in lines)
            text_height = len(lines) * line_height + 2 * padding
            
            # Draw background rectangle
            overlay_draw.rectangle(
                [5, 5, 5 + text_width + 2*padding, 5 + text_height],
                fill=(0, 0, 0, 180)
            )
            
            # Draw text
            y = 10
            for i, line in enumerate(lines):
                f = font_bold if i == 0 else font
                color = (255, 255, 0) if i == 2 and status == "FAILED" else (255, 255, 255)
                if i == 2 and status == "PASSED":
                    color = (0, 255, 0)
                overlay_draw.text((15, y), line, font=f, fill=color)
                y += line_height
            
            # Composite
            img = img.convert('RGBA')
            img = Image.alpha_composite(img, overlay)
            img = img.convert('RGB')
            img.save(image_path)
            
            logger.info(f"Added metadata to {image_path}")
            return True
            
        except Exception as e:
            logger.error(f"Failed to add metadata: {e}")
            return False
    
    def capture(self, test_name: str = "unknown", status: str = "FAILED", 
                details: str = "", monitor_socket: Optional[str] = None) -> Optional[Path]:
        """Capture screenshot with multiple fallback methods."""
        timestamp = datetime.now().strftime("%Y%m%d_%H%M%S")
        safe_name = "".join(c for c in test_name if c.isalnum() or c in "-_")
        output_path = self.output_dir / f"{safe_name}_{status}_{timestamp}.png"
        
        logger.info(f"Capturing screenshot for {test_name} ({status})")
        
        # Try methods in order of preference
        methods = []
        
        if monitor_socket:
            methods.append(("QEMU Monitor (QMP)", lambda: self.capture_qemu_monitor(output_path, monitor_socket)))
        
        methods.append(("ffmpeg VNC", lambda: self.capture_ffmpeg(output_path)))
        methods.append(("PIL VNC", lambda: self.capture_pil_vnc(output_path)))
        
        for name, method in methods:
            logger.info(f"Trying {name}...")
            if method():
                # Add metadata overlay
                self.add_metadata(output_path, test_name, timestamp, status, details)
                return output_path
            logger.warning(f"{name} failed, trying next method")
        
        logger.error("All screenshot capture methods failed")
        return None


def main():
    parser = argparse.ArgumentParser(
        description="Capture QEMU VM screenshots on test failure",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  python3 screenshot.py 5900 ./screenshots --test boot_test --status FAILED
  python3 screenshot.py 5901 ./screenshots --test network_test --status PASSED --details "All pings passed"
  python3 screenshot.py 5902 ./screenshots --test service_test --status FAILED --monitor /tmp/qemu-monitor.sock
        """
    )
    
    parser.add_argument("vnc_port", type=int, help="VNC port number (e.g., 5900 for :0)")
    parser.add_argument("output_dir", help="Output directory for screenshots")
    parser.add_argument("--test", default="unknown", help="Test name")
    parser.add_argument("--status", default="FAILED", choices=["PASSED", "FAILED", "SKIPPED", "ERROR"], 
                        help="Test status")
    parser.add_argument("--details", default="", help="Additional details for metadata")
    parser.add_argument("--monitor", help="QEMU monitor socket path for QMP capture")
    parser.add_argument("--timeout", type=int, default=10, help="Capture timeout in seconds")
    parser.add_argument("--verbose", "-v", action="store_true", help="Verbose logging")
    
    args = parser.parse_args()
    
    if args.verbose:
        logging.getLogger().setLevel(logging.DEBUG)
    
    capture = ScreenshotCapture(args.vnc_port, args.output_dir, args.timeout)
    result = capture.capture(args.test, args.status, args.details, args.monitor)
    
    if result:
        print(f"SUCCESS: {result}")
        sys.exit(0)
    else:
        print("FAILED: Could not capture screenshot")
        sys.exit(1)


if __name__ == "__main__":
    main()