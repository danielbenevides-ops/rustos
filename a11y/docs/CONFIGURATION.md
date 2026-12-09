# Configuration Guide

## Configuration File Location

The main configuration file is located at:
- `~/.config/rustos/a11y.toml` (user)
- `/etc/rustos/a11y.toml` (system-wide)

## Configuration Structure

The configuration is organized into sections for each accessibility service:

```toml
# Main settings
enabled = true

# AT-SPI Bridge
[atspi]
enabled = true
bus_address = ""  # Auto-detect
event_listener = true
cache_timeout_ms = 5000
auto_start = true

# Speech Synthesis
[speech]
enabled = true
engine = "speech-dispatcher"  # speech-dispatcher, espeak-ng, piper, festival, flite
language = "en"
voice = ""
rate = 1.0
pitch = 1.0
volume = 1.0
punctuation_mode = "some"  # none, some, most, all
capitalization_mode = "none"  # none, spell, speak, both
progress_indicator = true
audio_device = ""
espeak_ng_path = ""
speech_dispatcher_config = ""

# GTK Integration
[gtk]
enabled = true
theme_name = "adw-gtk3-dark"
icon_theme = "Adwaita"
font_name = "Inter"
font_size = 11
cursor_theme = "Adwaita"
cursor_size = 24
enable_animations = true
enable_antialiasing = true
enable_hinting = true
rgba_order = "rgb"
high_contrast_variant = ""
gtk_modules = ["libatk-bridge.so"]

# Wayland/Niri Integration
[wayland]
enabled = true
compositor = "niri"  # niri, hyprland, sway, kwin, mutter, weston, smithay
seat_name = ""
enable_layer_shell = true
enable_xdg_shell = true
enable_text_input = true
enable_virtual_keyboard = true
enable_pointer_constraints = true
enable_relative_pointer = true
enable_fractional_scale = true
enable_dmabuf = true
enable_presentation_time = true
enable_viewporter = true
enable_foreign_toplevel = true

# Screen Reader
[screen_reader]
enabled = true
engine = "orca"  # orca, speech-dispatcher
auto_start = true
announce_focus = true
announce_caret = true
announce_progress = true
announce_tooltips = true
announce_notifications = true
verbosity = "medium"  # minimal, low, medium, high, verbose
speak_typed_chars = false
speak_typed_words = true
speak_entered_text = false
braille_output = false
braille_verbose = false
cursor_tracking = "follow"  # off, follow, center, nearest
focus_tracking = "follow"  # off, follow, center, announce-only
flat_review = true

[screen_reader.say_all]
enabled = true
skip_links = false
skip_headings = false
skip_landmarks = false
pause_on_punctuation = true
rate = 1.0

[screen_reader.quick_nav]
enabled = true
single_key = true
sticky_keys = false
nav_keys = ["h", "j", "k", "l", "H", "J", "K", "L"]

# Magnifier
[magnifier]
enabled = true
engine = "magnus"  # magnus, wl-magnifier, kwin, mutter
auto_start = false
default_zoom = 2.0
min_zoom = 1.0
max_zoom = 16.0
zoom_step = 0.25
follow_mouse = true
follow_focus = true
follow_caret = true
smoothing = true

[magnifier.color_enhancement]
enabled = false
invert = false
high_contrast = false
grayscale = false
contrast = 1.0
brightness = 1.0
saturation = 1.0
hue_rotation = 0.0

[magnifier.crosshair]
enabled = true
size = 20
thickness = 2
color = { r = 255, g = 0, b = 0 }
opacity = 0.8

[magnifier.lens]
enabled = true
width = 300
height = 200
border = true
border_color = { r = 255, g = 255, b = 255 }
border_width = 2

[magnifier.fullscreen]
enabled = true
smooth_transition = true
transition_duration_ms = 200

[magnifier.docked]
enabled = true
position = "top"  # top, bottom, left, right
width = 1920
height = 200
auto_hide = false

[magnifier.shortcuts]
toggle = "Super+Alt+M"
zoom_in = "Super+Alt+="
zoom_out = "Super+Alt+-"
reset_zoom = "Super+Alt+0"
toggle_follow_mouse = "Super+Alt+F"
toggle_follow_focus = "Super+Alt+Shift+F"
toggle_crosshair = "Super+Alt+C"
toggle_lens = "Super+Alt+L"
toggle_fullscreen = "Super+Alt+Enter"
toggle_docked = "Super+Alt+D"
pan_up = "Super+Alt+Up"
pan_down = "Super+Alt+Down"
pan_left = "Super+Alt+Left"
pan_right = "Super+Alt+Right"

# On-Screen Keyboard
[onscreen_keyboard]
enabled = true
engine = "squeekboard"  # squeekboard, maliit, onboard, florence
auto_show = true
auto_hide = true
layout = "us"
variant = ""
options = ["compose:ralt"]
position = "bottom"  # bottom, top, floating, docked
opacity = 0.95
key_preview = true
haptic_feedback = true
sound_feedback = false
word_prediction = true
auto_capitalize = true
auto_space = true
auto_period = true
swipe_typing = true
voice_input = true
emoji_panel = true
clipboard_panel = true
shortcuts_panel = true

[onscreen_keyboard.theme]
background = { r = 30, g = 30, b = 30 }
key_background = { r = 50, g = 50, b = 50 }
key_hover = { r = 70, g = 70, b = 70 }
key_press = { r = 90, g = 90, b = 90 }
key_text = { r = 220, g = 220, b = 220 }
key_text_disabled = { r = 120, g = 120, b = 120 }
accent = { r = 0, g = 120, b = 215 }
border = { r = 60, g = 60, b = 60 }
shadow = { r = 0, g = 0, b = 0 }
preview_background = { r = 0, g = 120, b = 215 }
preview_text = { r = 255, g = 255, b = 255 }

[onscreen_keyboard.size]
width_percent = 100
height_percent = 40
key_height = 56
key_gap = 4
row_gap = 4
padding = 8

# High Contrast
[high_contrast]
enabled = true
theme = "system"  # system, high-contrast, high-contrast-inverse, high-contrast-large-print, high-contrast-white-on-black, high-contrast-black-on-white, high-contrast-yellow-on-black, high-contrast-black-on-yellow, high-contrast-green-on-black, high-contrast-black-on-green
auto_detect = true
gtk_theme = "HighContrast"
qt_theme = "HighContrast"
wayland_theme = "high-contrast"

[high_contrast.custom_colors]
background = { r = 0, g = 0, b = 0 }
foreground = { r = 255, g = 255, b = 255 }
selection_bg = { r = 255, g = 255, b = 0 }
selection_fg = { r = 0, g = 0, b = 0 }
link = { r = 0, g = 255, b = 255 }
visited_link = { r = 255, g = 0, b = 255 }
button_bg = { r = 0, g = 0, b = 0 }
button_fg = { r = 255, g = 255, b = 255 }
button_border = { r = 255, g = 255, b = 255 }
input_bg = { r = 0, g = 0, b = 0 }
input_fg = { r = 255, g = 255, b = 255 }
input_border = { r = 255, g = 255, b = 255 }
tooltip_bg = { r = 0, g = 0, b = 0 }
tooltip_fg = { r = 255, g = 255, b = 255 }
error_bg = { r = 255, g = 0, b = 0 }
error_fg = { r = 255, g = 255, b = 255 }
warning_bg = { r = 255, g = 255, b = 0 }
warning_fg = { r = 0, g = 0, b = 0 }
success_bg = { r = 0, g = 255, b = 0 }
success_fg = { r = 0, g = 0, b = 0 }

[high_contrast.apply_to]
gtk = true
qt = true
wayland = true
x11 = true
terminal = true
browser = true
office = true
all_apps = false

[high_contrast.shortcuts]
toggle = "Super+Alt+H"
cycle_theme = "Super+Alt+Shift+H"
increase_contrast = "Super+Alt+Up"
decrease_contrast = "Super+Alt+Down"

# Cursor Themes
[cursor_themes]
enabled = true
theme = "Adwaita"
size = 24
large_cursor = false
large_cursor_size = 48

[cursor_themes.cursor_colors]
enabled = false
foreground = { r = 255, g = 255, b = 255 }
background = { r = 0, g = 0, b = 0 }

[cursor_themes.animation]
enabled = true
blink_rate = 530
blink_timeout = 0

[cursor_themes.shortcuts]
toggle_large = "Super+Alt+L"
increase_size = "Super+Alt+]"
decrease_size = "Super+Alt+["
cycle_theme = "Super+Alt+\\"
toggle_colors = "Super+Alt+Shift+C"

# Sticky Keys
[sticky_keys]
enabled = true

[sticky_keys.sticky_keys]
enabled = false
lock_modifier_on_double_press = true
unlock_modifier_on_key_press = true
show_indicator = true
play_sound = true
modifier_keys = ["Shift", "Control", "Alt", "Meta"]

[sticky_keys.slow_keys]
enabled = false
delay_ms = 1000
show_indicator = true
play_sound = true
beep_on_accept = true
beep_on_reject = true

[sticky_keys.bounce_keys]
enabled = false
delay_ms = 500
show_indicator = true
play_sound = true
ignore_repeat = true

[sticky_keys.mouse_keys]
enabled = false
max_speed = 10
acceleration = 2
threshold = 5
use_numpad = true
modifier_key = "Alt"
show_indicator = true

[sticky_keys.toggle_keys]
enabled = false
play_sound = true
show_indicator = true
caps_lock_sound = true
num_lock_sound = true
scroll_lock_sound = true

[sticky_keys.shortcuts]
toggle_sticky = "Shift+Shift"
toggle_slow = "Super+Alt+S"
toggle_bounce = "Super+Alt+B"
toggle_mouse_keys = "Super+Alt+K"
toggle_toggle_keys = "Super+Alt+T"
press_shift_5_times = true
press_alt_5_times = false

[sticky_keys.notification]
enabled = true
duration_ms = 3000
position = "top-center"  # top-left, top-center, top-right, bottom-left, bottom-center, bottom-right, center

# Voice Control
[voice_control]
enabled = true
engine = "talon"  # talon, simon, vosk, whisper
language = "en-US"
model_path = ""
wake_word = "Hey RustOS"
wake_word_sensitivity = 0.5
continuous_listening = false
push_to_talk_key = "Super+V"

[voice_control.dictation]
enabled = true
auto_punctuation = true
auto_capitalization = true
profanity_filter = true
language_model = ""
custom_vocabulary = []
timeout_ms = 5000
max_alternatives = 3

[voice_control.audio]
input_device = ""
sample_rate = 16000
channels = 1
buffer_size = 4096
noise_suppression = true
echo_cancellation = true
auto_gain_control = true
vad_threshold = 0.5

[voice_control.shortcuts]
toggle = "Super+Alt+V"
push_to_talk = "Super+V"
toggle_wake_word = "Super+Alt+Shift+V"
toggle_continuous = "Super+Alt+Ctrl+V"
toggle_dictation = "Super+Alt+D"
open_commands = "Super+Alt+Shift+C"

# Braille
[braille]
enabled = true

[braille.device]
port = ""
baud_rate = 9600
driver = "auto"  # auto, brltty, brlapi
auto_detect = true
vendor_id = 0
product_id = 0

[braille.translation]
table = "en-us"
grade = "grade2"  # grade1, grade2, computer-braille
contractions = true
computer_braille = false
show_cursor = true
cursor_blink_rate = 500
wrap_lines = true
line_length = 40

[braille.display]
cells = 40
dots_per_cell = 6
dot_firmness = 50
backlight = true
backlight_brightness = 50
vibration = false
vibration_strength = 50

[braille.shortcuts]
toggle = "Super+Alt+R"
pan_left = "Super+Alt+Left"
pan_right = "Super+Alt+Right"
top_of_window = "Super+Alt+Home"
bottom_of_window = "Super+Alt+End"
toggle_cursor = "Super+Alt+Shift+R"
toggle_wrap = "Super+Alt+Shift+W"
next_line = "Super+Alt+Down"
prev_line = "Super+Alt+Up"

# Sign Language
[sign_language]
enabled = true
engine = "jester"  # jester, simax

[sign_language.avatar]
model_path = ""
skin_tone = "medium"  # light, medium-light, medium, medium-dark, dark
clothing = "casual"  # casual, formal, professional, sporty, minimal
size = "medium"  # small, medium, large, extra-large
position = "bottom-right"  # top-left, top-center, top-right, bottom-left, bottom-center, bottom-right, floating
opacity = 0.9
always_on_top = true
follow_focus = true

[sign_language.translation]
language = "ASL"
dialect = ""
fingerspelling = true
numbers = true
punctuation = true
speed = 1.0
repeat = false

[sign_language.display]
enabled = true
window_mode = "overlay"  # overlay, docked, floating, fullscreen
width = 400
height = 300
background = { r = 0, g = 0, b = 0 }
show_text = true
text_position = "bottom"  # top, bottom, left, right, overlay

[sign_language.shortcuts]
toggle = "Super+Alt+J"
toggle_avatar = "Super+Alt+Shift+J"
next_avatar = "Super+Alt+]"
prev_avatar = "Super+Alt+["
toggle_text = "Super+Alt+T"
replay = "Super+Alt+R"
speed_up = "Super+Alt+="
speed_down = "Super+Alt+-"

# Testing Tools
[testing]
enabled = true
tools = ["accerciser", "at-spi-inspector", "orca", "gnome-accessibility-inspector"]
auto_run = false
schedule = ""
report_format = "html"  # html, json, xml, junit, markdown, pdf
report_path = ""
wcag_level = "aa"  # a, aa, aaa

# WCAG Compliance
[wcag]
enabled = true
target_level = "aa"  # a, aa, aaa
auto_check = true
check_interval_hours = 24
report_on_change = true
exemptions = []

# Niri Integration
[niri]
enabled = true
socket_path = ""
auto_detect = true

[niri.keybindings]
toggle_screen_reader = "Super+Alt+S"
toggle_magnifier = "Super+Alt+M"
toggle_onscreen_keyboard = "Super+Alt+K"
toggle_high_contrast = "Super+Alt+H"
toggle_large_cursor = "Super+Alt+L"
toggle_sticky_keys = "Super+Alt+Shift+S"
toggle_voice_control = "Super+Alt+V"
toggle_braille = "Super+Alt+R"
toggle_sign_language = "Super+Alt+J"
open_a11y_settings = "Super+Alt+,"
a11y_quick_menu = "Super+Alt+/"

[niri.actions]
announce_workspace_change = true
announce_window_focus = true
announce_window_open_close = true
magnify_on_hover = false
auto_show_keyboard = true
high_contrast_per_workspace = false

[niri.workspaces]
announce_names = true
announce_numbers = true
wrap_navigation = true
persist_a11y_settings = true

[niri.windows]
announce_title = true
announce_role = true
announce_state = true
magnify_focused = false
high_contrast_focused = false

[niri.outputs]
announce_changes = true
scale_magnifier = true
high_contrast_per_output = false

[niri.input]
sticky_keys_global = true
slow_keys_global = true
bounce_keys_global = true
mouse_keys_global = true

# Logging
[logging]
level = "info"
file = ""
max_file_size_mb = 10
max_files = 5
json_format = false
include_timestamp = true
include_thread = true
include_location = false
```

## Profiles

You can define profiles for different user needs:

```toml
[profiles.visually-impaired]
name = "visually-impaired"
description = "High contrast, large cursor, screen reader"
base_profile = ""
config_overrides = { high_contrast = { enabled = true, theme = "high-contrast-white-on-black" }, cursor_themes = { large_cursor = true, large_cursor_size = 64 }, screen_reader = { enabled = true, verbosity = "high" }, magnifier = { enabled = true, default_zoom = 4.0 } }

[profiles.motor-impaired]
name = "motor-impaired"
description = "Sticky keys, voice control, on-screen keyboard"
base_profile = ""
config_overrides = { sticky_keys = { sticky_keys = { enabled = true }, slow_keys = { enabled = true, delay_ms = 500 } }, voice_control = { enabled = true, continuous_listening = true }, onscreen_keyboard = { enabled = true, auto_show = true } }

[profiles.blind]
name = "blind"
description = "Screen reader, braille, no visual elements"
base_profile = ""
config_overrides = { screen_reader = { enabled = true, verbosity = "verbose", braille_output = true }, braille = { enabled = true }, magnifier = { enabled = false }, high_contrast = { enabled = false }, cursor_themes = { enabled = false } }
```

## Environment Variables

You can override configuration with environment variables:

```bash
A11Y__ENABLED=true
A11Y__SCREEN_READER__ENABLED=true
A11Y__MAGNIFIER__DEFAULT_ZOOM=3.0
A11Y__HIGH_CONTRAST__THEME="high-contrast"
A11Y__VOICE_CONTROL__ENGINE="talon"
```

## Validation

Validate your configuration:

```bash
a11y-daemon config validate
```

## Applying Profiles

```bash
a11y-daemon config apply-profile visually-impaired
```