-- WezTerm - GPU accelerated terminal with multiplexer
-- Wayland-native with yamiwall theme

local wezterm = require 'wezterm'
local act = wezterm.action

local config = {}

-- Font configuration
config.font = wezterm.font_with_fallback {
  { family = 'JetBrainsMono Nerd Font', weight = 'Regular' },
  { family = 'JetBrainsMono Nerd Font', weight = 'Bold' },
  { family = 'JetBrainsMono Nerd Font', weight = 'Regular', style = 'Italic' },
}
config.font_size = 10.5
config.line_height = 1.2
config.cell_width = 1.0
config.freetype_load_target = 'Normal'
config.freetype_render_target = 'HorizontalLcd'
config.font_shaper = 'Harfbuzz'
config.harfbuzz_features = { 'calt=1', 'clig=1', 'liga=1' }

-- Window
config.initial_cols = 120
config.initial_rows = 35
config.window_padding = { left = 12, right = 12, top = 10, bottom = 10 }
config.window_decorations = 'NONE'
config.window_background_opacity = 0.95
config.win32_system_backdrop = 'Mica'
config.macos_window_background_blur = 30
config.enable_wayland = true
config.front_end = 'WebGpu'
config.webgpu_power_preference = 'HighPerformance'
config.max_fps = 144
config.animation_fps = 60
config.cursor_blink_rate = 750
config.cursor_blink_ease_in = 'Constant'
config.cursor_blink_ease_out = 'Constant'
config.default_cursor_style = 'BlinkingBlock'
config.force_reverse_video_cursor = true

-- Tabs
config.enable_tab_bar = true
config.hide_tab_bar_if_only_one_tab = true
config.tab_bar_at_bottom = true
config.use_fancy_tab_bar = false
config.tab_max_width = 32
config.show_tab_index_in_tab_bar = true
config.switch_to_last_active_tab_when_closing_tab = true

-- Colors - yamiwall theme (Catppuccin Mocha)
config.colors = {
  foreground = '#cdd6f4',
  background = '#1e1e2e',
  cursor_bg = '#f5e0dc',
  cursor_fg = '#1e1e2e',
  cursor_border = '#f5e0dc',
  selection_fg = '#cdd6f4',
  selection_bg = '#313244',
  scrollbar_thumb = '#313244',
  split = '#313244',
  ansi = {
    '#181825', -- black
    '#f38ba8', -- red
    '#a6e3a1', -- green
    '#f9e2af', -- yellow
    '#89b4fa', -- blue
    '#f5c2e7', -- magenta
    '#94e2d5', -- cyan
    '#bac2de', -- white
  },
  brights = {
    '#313244', -- bright black
    '#f38ba8', -- bright red
    '#a6e3a1', -- bright green
    '#f9e2af', -- bright yellow
    '#89b4fa', -- bright blue
    '#f5c2e7', -- bright magenta
    '#94e2d5', -- bright cyan
    '#a6adc8', -- bright white
  },
  tab_bar = {
    background = '#181825',
    active_tab = {
      bg_color = '#89b4fa',
      fg_color = '#1e1e2e',
      intensity = 'Bold',
      underline = 'None',
      italic = false,
    },
    inactive_tab = {
      bg_color = '#313244',
      fg_color = '#cdd6f4',
    },
    inactive_tab_hover = {
      bg_color = '#45475a',
      fg_color = '#cdd6f4',
      italic = true,
    },
    new_tab = {
      bg_color = '#181825',
      fg_color = '#cdd6f4',
    },
    new_tab_hover = {
      bg_color = '#313244',
      fg_color = '#cdd6f4',
      italic = true,
    },
  },
}

-- Scrollback
config.scrollback_lines = 10000
config.enable_scroll_bar = false
config.min_scroll_bar_height = '2cell'

-- Mouse
config.mouse_bindings = {
  {
    event = { Up = { streak = 1, button = 'Left' } },
    mods = 'NONE',
    action = act.CompleteSelection 'ClipboardAndPrimarySelection',
  },
  {
    event = { Up = { streak = 1, button = 'Left' } },
    mods = 'SHIFT',
    action = act.CompleteSelection 'ClipboardAndPrimarySelection',
  },
  {
    event = { Up = { streak = 1, button = 'Left' } },
    mods = 'CTRL',
    action = act.OpenLinkAtMouseCursor,
  },
  {
    event = { Down = { streak = 3, button = 'Left' } },
    action = act.SelectTextAtMouseCursor 'SemanticZone',
    mods = 'NONE',
  },
}

-- Key bindings
config.keys = {
  -- Copy/Paste
  { key = 'c', mods = 'CTRL|SHIFT', action = act.CopyTo 'ClipboardAndPrimarySelection' },
  { key = 'v', mods = 'CTRL|SHIFT', action = act.PasteFrom 'ClipboardAndPrimarySelection' },

  -- Search
  { key = 'f', mods = 'CTRL|SHIFT', action = act.Search 'CurrentSelectionOrEmptyString' },

  -- New window/tab
  { key = 'n', mods = 'CTRL|SHIFT', action = act.SpawnWindow },
  { key = 't', mods = 'CTRL|SHIFT', action = act.SpawnTab 'CurrentPaneDomain' },

  -- Pane management
  { key = 'd', mods = 'CTRL|SHIFT', action = act.SplitHorizontal { domain = 'CurrentPaneDomain' } },
  { key = 'D', mods = 'CTRL|SHIFT|ALT', action = act.SplitVertical { domain = 'CurrentPaneDomain' } },
  { key = 'w', mods = 'CTRL|SHIFT', action = act.CloseCurrentPane { confirm = true } },
  { key = 'LeftArrow', mods = 'CTRL|SHIFT', action = act.ActivatePaneDirection 'Left' },
  { key = 'RightArrow', mods = 'CTRL|SHIFT', action = act.ActivatePaneDirection 'Right' },
  { key = 'UpArrow', mods = 'CTRL|SHIFT', action = act.ActivatePaneDirection 'Up' },
  { key = 'DownArrow', mods = 'CTRL|SHIFT', action = act.ActivatePaneDirection 'Down' },
  { key = 'LeftArrow', mods = 'CTRL|SHIFT|ALT', action = act.AdjustPaneSize { 'Left', 5 } },
  { key = 'RightArrow', mods = 'CTRL|SHIFT|ALT', action = act.AdjustPaneSize { 'Right', 5 } },
  { key = 'UpArrow', mods = 'CTRL|SHIFT|ALT', action = act.AdjustPaneSize { 'Up', 5 } },
  { key = 'DownArrow', mods = 'CTRL|SHIFT|ALT', action = act.AdjustPaneSize { 'Down', 5 } },

  -- Tab navigation
  { key = 'Tab', mods = 'CTRL', action = act.ActivateTabRelative(1) },
  { key = 'Tab', mods = 'CTRL|SHIFT', action = act.ActivateTabRelative(-1) },
  { key = '1', mods = 'CTRL|SHIFT', action = act.ActivateTab(0) },
  { key = '2', mods = 'CTRL|SHIFT', action = act.ActivateTab(1) },
  { key = '3', mods = 'CTRL|SHIFT', action = act.ActivateTab(2) },
  { key = '4', mods = 'CTRL|SHIFT', action = act.ActivateTab(3) },
  { key = '5', mods = 'CTRL|SHIFT', action = act.ActivateTab(4) },
  { key = '6', mods = 'CTRL|SHIFT', action = act.ActivateTab(5) },
  { key = '7', mods = 'CTRL|SHIFT', action = act.ActivateTab(6) },
  { key = '8', mods = 'CTRL|SHIFT', action = act.ActivateTab(7) },
  { key = '9', mods = 'CTRL|SHIFT', action = act.ActivateTab(8) },

  -- Scrollback
  { key = 'PageUp', mods = 'SHIFT', action = act.ScrollByPage(-1) },
  { key = 'PageDown', mods = 'SHIFT', action = act.ScrollByPage(1) },
  { key = 'Home', mods = 'SHIFT', action = act.ScrollToTop },
  { key = 'End', mods = 'SHIFT', action = act.ScrollToBottom },

  -- Fullscreen
  { key = 'Enter', mods = 'ALT', action = act.ToggleFullScreen },

  -- Font size
  { key = '=', mods = 'CTRL', action = act.IncreaseFontSize },
  { key = '-', mods = 'CTRL', action = act.DecreaseFontSize },
  { key = '0', mods = 'CTRL', action = act.ResetFontSize },

  -- Command palette
  { key = 'p', mods = 'CTRL|SHIFT', action = act.ActivateCommandPalette },

  -- Quick select
  { key = 'Space', mods = 'CTRL|SHIFT', action = act.QuickSelect },

  -- Character selector
  { key = 'u', mods = 'CTRL|SHIFT', action = act.CharSelect { copy_on_select = true, copy_to = 'ClipboardAndPrimarySelection' } },
}

-- Mouse wheel scroll
config.mouse_wheel_scrolls_tabs = false

-- Shell
config.default_prog = { '/bin/bash', '--login' }
config.default_domain = 'local'

-- SSH domains (configure as needed)
config.ssh_domains = {}

-- Unix domains for multiplexing
config.unix_domains = {
  {
    name = 'unix',
  },
}

-- Auto-connect to unix domain on startup
config.default_gui_startup_args = { 'connect', 'unix' }

-- Bell
config.audible_bell = 'Disabled'
config.visual_bell = {
  fade_in_function = 'EaseIn',
  fade_in_duration_ms = 50,
  fade_out_function = 'EaseOut',
  fade_out_duration_ms = 50,
}
config.colors.visual_bell = '#f38ba8'

-- Hyperlinks
config.hyperlink_rules = wezterm.default_hyperlink_rules()
table.insert(config.hyperlink_rules, {
  regex = [[\b([0-9]{1,3}\.){3}[0-9]{1,3}:[0-9]+\b]],
  format = 'ssh://$0',
})

-- Quick select patterns
config.quick_select_patterns = {
  '[0-9a-f]{7,40}',
  '[0-9]{1,3}\\.[0-9]{1,3}\\.[0-9]{1,3}\\.[0-9]{1,3}',
  '\\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\\.[A-Za-z]{2,}\\b',
}

-- Window frame (for decorated windows)
config.window_frame = {
  font = wezterm.font { family = 'JetBrainsMono Nerd Font', weight = 'Regular' },
  font_size = 10.0,
  active_titlebar_bg = '#181825',
  inactive_titlebar_bg = '#181825',
  active_titlebar_fg = '#cdd6f4',
  inactive_titlebar_fg = '#6c7086',
  active_titlebar_border_bottom = '#313244',
  inactive_titlebar_border_bottom = '#313244',
  button_fg = '#cdd6f4',
  button_bg = '#181825',
  button_hover_fg = '#cdd6f4',
  button_hover_bg = '#313244',
}

return config