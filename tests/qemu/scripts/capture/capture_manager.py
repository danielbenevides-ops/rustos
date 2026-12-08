#!/usr/bin/env python3
"""
Capture Manager for QEMU VMs
Handles screenshots, video recording, and failure artifacts
"""

import logging
import subprocess
import threading
import time
import os
from pathlib import Path
from typing import Dict, Optional, List
import json

logger = logging.getLogger(__name__)


class CaptureManager:
    """Manages screenshot and video capture for VMs"""

    def __init__(self, config: Dict):
        self.config = config
        self.test_config = config['test']
        self.capture_config = config.get('capture', {})
        self.active_captures: Dict[str, Dict] = {}
        self.ffmpeg_path = self._find_ffmpeg()

    def _find_ffmpeg(self) -> Optional[str]:
        """Find ffmpeg executable"""
        paths = [
            r'C:\Program Files\ffmpeg\bin\ffmpeg.exe',
            r'C:\ffmpeg\bin\ffmpeg.exe',
            'ffmpeg'
        ]
        for path in paths:
            try:
                subprocess.run([path, '-version'], capture_output=True, check=True)
                return path
            except Exception:
                continue
        return None

    def start_capture(self, vm_id: str, artifacts_dir: Path) -> bool:
        """Start video capture for VM"""
        if not self.ffmpeg_path:
            logger.warning(f"[{vm_id}] ffmpeg not found, video capture disabled")
            return False

        if not self.test_config.artifacts.get('video_on_failure', True):
            return False

        video_dir = artifacts_dir / "video"
        video_dir.mkdir(parents=True, exist_ok=True)

        video_file = video_dir / f"{vm_id}_capture.mp4"

        # Try to capture QEMU display via VNC or use framebuffer
        # For headless VMs, we capture from the virtual display
        # This is a simplified version - in production you'd use QEMU's VNC or SPICE

        capture_info = {
            'vm_id': vm_id,
            'video_file': video_file,
            'start_time': time.time(),
            'process': None,
            'thread': None
        }

        # For now, we'll use a placeholder that captures screenshots periodically
        # Real video capture would require QEMU VNC/SPICE or a virtual display
        capture_info['thread'] = threading.Thread(
            target=self._capture_screenshots_loop,
            args=(vm_id, artifacts_dir),
            daemon=True
        )
        capture_info['thread'].start()

        self.active_captures[vm_id] = capture_info
        logger.info(f"[{vm_id}] Started capture to {video_file}")
        return True

    def _capture_screenshots_loop(self, vm_id: str, artifacts_dir: Path):
        """Periodically capture screenshots (fallback for video)"""
        screenshot_dir = artifacts_dir / "screenshots"
        screenshot_dir.mkdir(parents=True, exist_ok=True)

        count = 0
        while vm_id in self.active_captures:
            try:
                # This would connect to QEMU's VNC/SPICE or use other methods
                # For now, create a placeholder
                screenshot_file = screenshot_dir / f"{vm_id}_screenshot_{count:04d}.png"
                # Placeholder - in real implementation, capture from VNC
                count += 1
                time.sleep(5)  # Capture every 5 seconds
            except Exception as e:
                logger.error(f"[{vm_id}] Screenshot capture failed: {e}")
                break

    def stop_capture(self, vm_id: str) -> Optional[Path]:
        """Stop video capture and return video file path"""
        if vm_id not in self.active_captures:
            return None

        capture_info = self.active_captures[vm_id]
        capture_info['end_time'] = time.time()

        if capture_info['thread']:
            capture_info['thread'].join(timeout=5)

        del self.active_captures[vm_id]
        logger.info(f"[{vm_id}] Stopped capture")
        return capture_info['video_file']

    def capture_failure_artifacts(self, vm_id: str, artifacts_dir: Path, reason: str):
        """Capture artifacts on test failure"""
        logger.info(f"[{vm_id}] Capturing failure artifacts: {reason}")

        failure_dir = artifacts_dir / "failure"
        failure_dir.mkdir(parents=True, exist_ok=True)

        # Save failure reason
        with open(failure_dir / "failure_reason.txt", 'w') as f:
            f.write(f"VM: {vm_id}\nReason: {reason}\nTimestamp: {time.time()}\n")

        # Capture screenshot immediately
        self._capture_screenshot(vm_id, failure_dir / f"failure_screenshot.png")

        # Save QEMU monitor state
        self._save_monitor_state(vm_id, failure_dir / "monitor_state.txt")

        # Save system state from VM
        self._save_vm_system_state(vm_id, failure_dir)

    def _capture_screenshot(self, vm_id: str, output_path: Path) -> bool:
        """Capture a single screenshot from VM"""
        # Try multiple methods to capture screenshot
        methods = [
            self._capture_via_vnc,
            self._capture_via_spice,
            self._capture_via_qemu_monitor,
        ]

        for method in methods:
            try:
                if method(vm_id, output_path):
                    logger.info(f"[{vm_id}] Screenshot saved to {output_path}")
                    return True
            except Exception as e:
                logger.debug(f"[{vm_id}] Screenshot method {method.__name__} failed: {e}")

        return False

    def _capture_via_vnc(self, vm_id: str, output_path: Path) -> bool:
        """Capture via VNC (requires vncsnapshot or similar)"""
        # This would require vncsnapshot tool
        # vncsnapshot -host 127.0.0.1 -port 5900 output.png
        return False

    def _capture_via_spice(self, vm_id: str, output_path: Path) -> bool:
        """Capture via SPICE (requires spice-client)"""
        return False

    def _capture_via_qemu_monitor(self, vm_id: str, output_path: Path) -> bool:
        """Capture via QEMU monitor screenshot command"""
        # Find monitor port for this VM
        # This requires tracking monitor ports
        return False

    def _save_monitor_state(self, vm_id: str, output_path: Path):
        """Save QEMU monitor state"""
        try:
            # This would connect to monitor and run info commands
            info_commands = [
                'info status',
                'info registers',
                'info cpus',
                'info memory',
                'info pci',
                'info usb',
                'info network',
                'info block',
            ]

            output = []
            for cmd in info_commands:
                output.append(f"=== {cmd} ===")
                output.append(f"[Would run: {cmd}]")
                output.append("")

            with open(output_path, 'w') as f:
                f.write('\n'.join(output))

        except Exception as e:
            logger.error(f"[{vm_id}] Failed to save monitor state: {e}")

    def _save_vm_system_state(self, vm_id: str, failure_dir: Path):
        """Save VM system state via SSH"""
        # This would be called with an active SSH connection
        # For now, create placeholder
        state_file = failure_dir / "vm_system_state.txt"
        with open(state_file, 'w') as f:
            f.write(f"VM System State for {vm_id}\n")
            f.write(f"Captured at: {time.time()}\n")
            f.write("Commands that would run:\n")
            f.write("  - dmesg\n")
            f.write("  - journalctl -n 100\n")
            f.write("  - ps aux\n")
            f.write("  - free -h\n")
            f.write("  - df -h\n")
            f.write("  - ip addr\n")
            f.write("  - ss -tlnp\n")

    def create_video_from_screenshots(self, vm_id: str, artifacts_dir: Path) -> Optional[Path]:
        """Create video from captured screenshots"""
        if not self.ffmpeg_path:
            return None

        screenshot_dir = artifacts_dir / "screenshots"
        video_dir = artifacts_dir / "video"
        video_dir.mkdir(parents=True, exist_ok=True)

        video_file = video_dir / f"{vm_id}_timelapse.mp4"

        # Find screenshot files
        screenshots = sorted(screenshot_dir.glob(f"{vm_id}_screenshot_*.png"))
        if not screenshots:
            logger.warning(f"[{vm_id}] No screenshots found for video creation")
            return None

        # Create file list for ffmpeg
        list_file = video_dir / "screenshots.txt"
        with open(list_file, 'w') as f:
            for ss in screenshots:
                f.write(f"file '{ss.absolute()}'\nduration 5\n")
            # Repeat last frame
            f.write(f"file '{screenshots[-1].absolute()}'\n")

        try:
            cmd = [
                self.ffmpeg_path, '-y',
                '-f', 'concat',
                '-safe', '0',
                '-i', str(list_file),
                '-vf', 'fps=1,scale=1280:720:force_original_aspect_ratio=decrease,pad=1280:720:(ow-iw)/2:(oh-ih)/2',
                '-c:v', 'libx264',
                '-pix_fmt', 'yuv420p',
                '-r', '30',
                str(video_file)
            ]
            subprocess.run(cmd, check=True, capture_output=True, timeout=60)
            logger.info(f"[{vm_id}] Created video: {video_file}")
            return video_file
        except Exception as e:
            logger.error(f"[{vm_id}] Failed to create video: {e}")
            return None

    def capture_boot_sequence(self, vm_id: str, artifacts_dir: Path, boot_log: Path) -> Dict:
        """Capture boot sequence information"""
        boot_info = {
            'vm_id': vm_id,
            'boot_log': str(boot_log),
            'boot_log_size': boot_log.stat().st_size if boot_log.exists() else 0,
            'key_events': []
        }

        if boot_log.exists():
            try:
                with open(boot_log, 'r') as f:
                    lines = f.readlines()

                # Extract key boot events
                keywords = [
                    'Starting', 'started', 'Failed', 'failed',
                    'ERROR', 'error', 'WARNING', 'warning',
                    'login:', 'Welcome', 'kernel', 'init'
                ]

                for i, line in enumerate(lines):
                    for kw in keywords:
                        if kw.lower() in line.lower():
                            boot_info['key_events'].append({
                                'line': i + 1,
                                'keyword': kw,
                                'content': line.strip()[:200]
                            })
                            break

            except Exception as e:
                logger.error(f"[{vm_id}] Failed to parse boot log: {e}")

        return boot_info

    def cleanup_old_captures(self, max_age_days: int = 7):
        """Clean up old capture artifacts"""
        artifacts_base = Path(self.test_config.artifacts.base_dir)
        if not artifacts_base.exists():
            return

        cutoff = time.time() - (max_age_days * 86400)
        cleaned = 0

        for vm_dir in artifacts_base.iterdir():
            if not vm_dir.is_dir():
                continue

            # Check capture directories
            for capture_dir in ['screenshots', 'video', 'failure']:
                cap_path = vm_dir / capture_dir
                if cap_path.exists():
                    for file in cap_path.iterdir():
                        if file.stat().st_mtime < cutoff:
                            try:
                                file.unlink()
                                cleaned += 1
                            except Exception:
                                pass

        if cleaned > 0:
            logger.info(f"Cleaned up {cleaned} old capture files")