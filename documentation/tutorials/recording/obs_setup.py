#!/usr/bin/env python3
"""
OBS Studio Automation Setup for RustOS Tutorials
=================================================
Configures OBS Studio with scenes, sources, and settings for tutorial recording.
"""

import json
import os
import subprocess
import sys
from pathlib import Path
from typing import Dict, List, Any

class OBSConfigurator:
    def __init__(self, config_path: str = None):
        self.config_path = config_path or self._get_default_config_path()
        self.config = self._load_config()
        
    def _get_default_config_path(self) -> str:
        """Get default OBS config path based on OS."""
        if sys.platform == "win32":
            return os.path.expandvars(r"%APPDATA%\obs-studio\basic\profiles\RustOS-Tutorials")
        else:
            return os.path.expanduser("~/.config/obs-studio/basic/profiles/RustOS-Tutorials")
    
    def _load_config(self) -> Dict:
        """Load pipeline configuration."""
        import yaml
        with open("H:/rustos/documentation/tutorials/config/pipeline.yaml") as f:
            return yaml.safe_load(f)
    
    def create_profile(self) -> Dict[str, Any]:
        """Create OBS profile configuration."""
        rec = self.config["recording"]["obs"]
        
        profile = {
            "name": "RustOS-Tutorials",
            "video": {
                "base_width": 1920,
                "base_height": 1080,
                "output_width": 1920,
                "output_height": 1080,
                "fps_num": rec["default_fps"],
                "fps_den": 1,
                "scale_type": "bicubic",
                "colorspace": "709",
                "range": "full"
            },
            "output": {
                "mode": "advanced",
                "recording": {
                    "filename_formatting": "%CCYY-%MM-%DD %hh-%mm-%ss",
                    "output_path": rec["output_path"],
                    "format": rec["format"],
                    "encoder": rec["encoder"],
                    "preset": rec["preset"],
                    "cq_level": rec["cq_level"],
                    "keyint_sec": rec["keyframe_interval"],
                    "profile": "main",
                    "level": "5.1",
                    "bf": 3,
                    "rc": "cqp",
                    "audio_tracks": [1, 2]
                },
                "streaming": {
                    "enabled": False
                }
            },
            "audio": {
                "sample_rate": 48000,
                "channels": 2,
                "desktop_sample_rate": 48000,
                "desktop_channels": 2,
                "mic_sample_rate": 48000,
                "mic_channels": 1,
                "monitoring_device": "default"
            },
            "hotkeys": {
                "StartRecording": rec["hotkeys"]["start_recording"],
                "StopRecording": rec["hotkeys"]["stop_recording"],
                "PauseRecording": rec["hotkeys"]["pause_recording"],
                "PushToTalk": rec["hotkeys"]["push_to_talk"]
            }
        }
        return profile
    
    def create_scene_collection(self) -> Dict[str, Any]:
        """Create scene collection with all tutorial scenes."""
        scenes = [
            {
                "name": "Main Recording",
                "sources": [
                    {
                        "name": "Screen Capture",
                        "type": "monitor_capture",
                        "settings": {
                            "monitor": 0,
                            "capture_cursor": True,
                            "cursor_always_visible": False
                        },
                        "position": {"x": 0, "y": 0},
                        "scale": {"x": 1.0, "y": 1.0}
                    },
                    {
                        "name": "Webcam",
                        "type": "video_capture_device",
                        "settings": {
                            "device_id": "Integrated Camera",
                            "resolution": "320x180",
                            "fps": 30,
                            "buffering": False
                        },
                        "position": {"x": 1580, "y": 880},  # bottom-right
                        "scale": {"x": 1.0, "y": 1.0},
                        "filters": [
                            {"name": "Crop/Pad", "settings": {"left": 0, "top": 0, "right": 0, "bottom": 0}},
                            {"name": "Color Correction", "settings": {"brightness": 0.05, "contrast": 1.1, "gamma": 1.0}}
                        ]
                    },
                    {
                        "name": "Keystroke Display",
                        "type": "text_ft2_source_v2",
                        "settings": {
                            "text": "",
                            "font": {"face": "JetBrains Mono", "size": 24, "style": "Bold"},
                            "color": 0xFFFFFFFF,
                            "outline": True,
                            "outline_color": 0xFF000000,
                            "outline_size": 2,
                            "valign": "bottom",
                            "halign": "center"
                        },
                        "position": {"x": 960, "y": 950},
                        "scale": {"x": 1.0, "y": 1.0}
                    }
                ]
            },
            {
                "name": "Code Focus",
                "sources": [
                    {
                        "name": "Screen Capture",
                        "type": "monitor_capture",
                        "settings": {
                            "monitor": 0,
                            "capture_cursor": True,
                            "cursor_always_visible": True
                        },
                        "position": {"x": 0, "y": 0},
                        "scale": {"x": 1.0, "y": 1.0}
                    },
                    {
                        "name": "Zoom Region",
                        "type": "monitor_capture",
                        "settings": {
                            "monitor": 0,
                            "capture_cursor": True,
                            "method": "window",
                            "window": "code_editor"
                        },
                        "position": {"x": 100, "y": 100},
                        "scale": {"x": 1.5, "y": 1.5},
                        "filters": [
                            {"name": "Crop/Pad", "settings": {"left": 200, "top": 100, "right": 200, "bottom": 100}}
                        ]
                    }
                ]
            },
            {
                "name": "Terminal Focus",
                "sources": [
                    {
                        "name": "Screen Capture",
                        "type": "monitor_capture",
                        "settings": {
                            "monitor": 0,
                            "capture_cursor": True
                        },
                        "position": {"x": 0, "y": 0},
                        "scale": {"x": 1.0, "y": 1.0}
                    },
                    {
                        "name": "Terminal Overlay",
                        "type": "monitor_capture",
                        "settings": {
                            "monitor": 0,
                            "method": "window",
                            "window": "terminal"
                        },
                        "position": {"x": 50, "y": 50},
                        "scale": {"x": 1.3, "y": 1.3}
                    }
                ]
            },
            {
                "name": "Browser Demo",
                "sources": [
                    {
                        "name": "Screen Capture",
                        "type": "monitor_capture",
                        "settings": {
                            "monitor": 0,
                            "capture_cursor": True
                        },
                        "position": {"x": 0, "y": 0},
                        "scale": {"x": 1.0, "y": 1.0}
                    },
                    {
                        "name": "Browser Window",
                        "type": "window_capture",
                        "settings": {
                            "window": "firefox",
                            "capture_cursor": True,
                            "priority": "high"
                        },
                        "position": {"x": 0, "y": 0},
                        "scale": {"x": 1.0, "y": 1.0}
                    }
                ]
            },
            {
                "name": "Diagram/Slides",
                "sources": [
                    {
                        "name": "Screen Capture",
                        "type": "monitor_capture",
                        "settings": {
                            "monitor": 0,
                            "capture_cursor": False
                        },
                        "position": {"x": 0, "y": 0},
                        "scale": {"x": 1.0, "y": 1.0}
                    },
                    {
                        "name": "Presentation Window",
                        "type": "window_capture",
                        "settings": {
                            "window": "libreoffice|pdf|browser",
                            "capture_cursor": False
                        },
                        "position": {"x": 0, "y": 0},
                        "scale": {"x": 1.0, "y": 1.0}
                    }
                ]
            },
            {
                "name": "Picture-in-Picture",
                "sources": [
                    {
                        "name": "Main Screen",
                        "type": "monitor_capture",
                        "settings": {
                            "monitor": 0,
                            "capture_cursor": True
                        },
                        "position": {"x": 0, "y": 0},
                        "scale": {"x": 1.0, "y": 1.0}
                    },
                    {
                        "name": "Webcam Large",
                        "type": "video_capture_device",
                        "settings": {
                            "device_id": "Integrated Camera",
                            "resolution": "640x360",
                            "fps": 30
                        },
                        "position": {"x": 1200, "y": 50},
                        "scale": {"x": 1.0, "y": 1.0},
                        "filters": [
                            {"name": "Chroma Key", "settings": {"similarity": 0.3, "smoothness": 0.1}}
                        ]
                    }
                ]
            }
        ]
        
        return {
            "name": "Tutorial-Recording",
            "scenes": scenes,
            "current_scene": "Main Recording",
            "transitions": [
                {"name": "Cut", "type": "cut_transition"},
                {"name": "Fade", "type": "fade_transition", "duration": 300},
                {"name": "Slide", "type": "slide_transition", "duration": 500, "direction": "left"}
            ]
        }
    
    def create_source_presets(self) -> Dict[str, Any]:
        """Create reusable source presets."""
        return {
            "terminal_capture": {
                "type": "window_capture",
                "settings": {
                    "window": "foot|alacritty|kitty|gnome-terminal|konsole",
                    "capture_cursor": True,
                    "priority": "high",
                    "capture_overlay": False
                }
            },
            "editor_capture": {
                "type": "window_capture",
                "settings": {
                    "window": "code|vscode|codium|zed|neovim",
                    "capture_cursor": True,
                    "priority": "high"
                }
            },
            "browser_capture": {
                "type": "window_capture",
                "settings": {
                    "window": "firefox|chrome|chromium|brave",
                    "capture_cursor": True,
                    "priority": "high"
                }
            },
            "webcam_standard": {
                "type": "video_capture_device",
                "settings": {
                    "device_id": "Integrated Camera",
                    "resolution": "640x360",
                    "fps": 30,
                    "buffering": False,
                    "color_space": "709",
                    "color_range": "full"
                }
            },
            "webcam_small": {
                "type": "video_capture_device",
                "settings": {
                    "device_id": "Integrated Camera",
                    "resolution": "320x180",
                    "fps": 30,
                    "buffering": False
                }
            },
            "audio_mic": {
                "type": "input_capture",
                "settings": {
                    "device_id": "Default",
                    "channel_layout": "mono",
                    "sample_rate": 48000
                }
            },
            "audio_desktop": {
                "type": "output_capture",
                "settings": {
                    "device_id": "Default",
                    "channel_layout": "stereo",
                    "sample_rate": 48000
                }
            }
        }
    
    def write_configs(self):
        """Write all OBS configuration files."""
        os.makedirs(self.config_path, exist_ok=True)
        
        # Write profile
        profile = self.create_profile()
        with open(os.path.join(self.config_path, "profile.json"), "w") as f:
            json.dump(profile, f, indent=2)
        
        # Write scene collection
        scene_collection = self.create_scene_collection()
        with open(os.path.join(self.config_path, "scene_collection.json"), "w") as f:
            json.dump(scene_collection, f, indent=2)
        
        # Write source presets
        source_presets = self.create_source_presets()
        with open(os.path.join(self.config_path, "source_presets.json"), "w") as f:
            json.dump(source_presets, f, indent=2)
        
        print(f"OBS configuration written to {self.config_path}")
        return self.config_path

def install_obs_scripts():
    """Install OBS Python scripts for automation."""
    scripts_dir = Path.home() / ".config" / "obs-studio" / "scripts"
    scripts_dir.mkdir(parents=True, exist_ok=True)
    
    # Auto scene switcher based on active window
    auto_switcher = '''
import obspython as obs
import time

last_window = ""
scene_map = {
    "code": "Code Focus",
    "vscode": "Code Focus",
    "terminal": "Terminal Focus",
    "foot": "Terminal Focus",
    "firefox": "Browser Demo",
    "chrome": "Browser Demo",
    "libreoffice": "Diagram/Slides",
}

def on_event(event):
    global last_window
    if event == obs.OBS_FRONTEND_EVENT_SCENE_CHANGED:
        return
    
    current_scene = obs.obs_frontend_get_current_scene()
    scene_name = obs.obs_source_get_name(current_scene)
    obs.obs_source_release(current_scene)
    
    # Get active window (platform-specific)
    # This is a placeholder - implement with platform APIs
    active_window = get_active_window_title()
    
    for keyword, scene in scene_map.items():
        if keyword in active_window.lower():
            if scene != scene_name:
                set_current_scene(scene)
            break

def get_active_window_title():
    # Implement per platform
    return ""

def set_current_scene(name):
    scenes = obs.obs_frontend_get_scenes()
    for scene in scenes:
        if obs.obs_source_get_name(scene) == name:
            obs.obs_frontend_set_current_scene(scene)
            break
    obs.source_list_release(scenes)

obs.obs_frontend_add_event_callback(on_event)
'''
    
    (scripts_dir / "auto_scene_switcher.py").write_text(auto_switcher)
    
    # Chapter marker script
    chapter_marker = '''
import obspython as obs
import json
import os

markers_file = os.path.expanduser("~/rustos_tutorial_markers.json")
markers = []

def on_event(event):
    if event == obs.OBS_FRONTEND_EVENT_RECORDING_STARTED:
        markers.clear()
        markers.append({"time": 0, "type": "start", "label": "Recording Started"})
    elif event == obs.OBS_FRONTEND_EVENT_RECORDING_STOPPED:
        save_markers()
    elif event == obs.OBS_FRONTEND_EVENT_RECORDING_PAUSED:
        markers.append({"time": get_current_time(), "type": "pause"})
    elif event == obs.OBS_FRONTEND_EVENT_RECORDING_UNPAUSED:
        markers.append({"time": get_current_time(), "type": "resume"})

def add_marker(label, chapter_type="custom"):
    markers.append({
        "time": get_current_time(),
        "type": "chapter",
        "label": label,
        "chapter_type": chapter_type
    })

def get_current_time():
    output = obs.obs_frontend_get_recording_output()
    if output:
        return obs.obs_output_get_total_frames(output) / 60.0  # assuming 60fps
    return 0

def save_markers():
    with open(markers_file, "w") as f:
        json.dump(markers, f, indent=2)

# Hotkey for manual chapter marker
def add_chapter_hotkey(pressed):
    if pressed:
        label = obs.obs_data_get_string(obs.obs_hotkey_get_data(), "label")
        add_marker(label or f"Chapter {len(markers)+1}")

obs.obs_frontend_add_event_callback(on_event)
'''
    
    (scripts_dir / "chapter_markers.py").write_text(chapter_marker)
    
    print(f"OBS scripts installed to {scripts_dir}")

if __name__ == "__main__":
    configurator = OBSConfigurator()
    configurator.write_configs()
    install_obs_scripts()
    print("\nSetup complete! Next steps:")
    print("1. Open OBS Studio")
    print("2. Profile -> Import -> Select the RustOS-Tutorials profile")
    print("3. Scene Collection -> Import -> Select Tutorial-Recording")
    print("4. Tools -> Scripts -> Add the Python scripts")
    print("5. Configure hotkeys in Settings -> Hotkeys")