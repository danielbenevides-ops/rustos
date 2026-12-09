-- WezTerm Configuration - Catppuccin Mocha Theme
-- GPU-accelerated terminal multiplexer

local wezterm = require 'wezterm'
local act = wezterm.action

-- =============================================================================
-- COLOR SCHEME - Catppuccin Mocha
-- =============================================================================
local catppuccin_mocha = {
  foreground = '#cdd6f4',
  background = '#1e1e2e',
  cursor_bg = '#f5e0dc',
  cursor_fg = '#1e1e2e',
  cursor_border = '#f5e0dc',
  selection_fg = '#cdd6f4',
  selection_bg = '#45475a',
  scrollbar_thumb = '#313244',
  split = '#313244',

  ansi = {
    '#1e1e2e',  -- black
    '#f38ba8',  -- red
    '#a6e3a1',  -- green
    '#f9e2af',  -- yellow
    '#89b4fa',  -- blue
    '#cba6f7',  -- magenta
    '#94e2d5',  -- cyan
    '#bac2de',  -- white
  },

  brights = {
    '#585b70',  -- bright black
    '#f38ba8',  -- bright red
    '#a6e3a1',  -- bright green
    '#f9e2af',  -- bright yellow
    '#89b4fa',  -- bright blue
    '#cba6f7',  -- bright magenta
    '#94e2d5',  -- bright cyan
    '#cdd6f4',  -- bright white
  },

  indexed = {
    [16] = '#fab387',  -- peach
    [17] = '#eba0ac',  -- maroon
    [18] = '#313244',  -- surface0
    [19] = '#45475a',  -- surface1
    [20] = '#585b70',  -- surface2
    [21] = '#bac2de',  -- subtext1
    [22] = '#f5e0dc',  -- rosewater
    [23] = '#f2cdcd',  -- flamingo
  },

  compose_cursor = '#fab387',
  visual_bell = '#f9e2af',
  tab_bar = {
    background = '#181825',
    active_tab = {
      bg_color = '#cba6f7',
      fg_color = '#1e1e2e',
      intensity = 'Bold',
      underline = 'None',
      italic = false,
      strikethrough = false,
    },
    inactive_tab = {
      bg_color = '#1e1e2e',
      fg_color = '#6c7086',
    },
    inactive_tab_hover = {
      bg_color = '#313244',
      fg_color = '#cdd6f4',
      italic = false,
    },
    new_tab = {
      bg_color = '#181825',
      fg_color = '#cdd6f4',
    },
    new_tab_hover = {
      bg_color = '#313244',
      fg_color = '#cba6f7',
      italic = false,
    },
  },
}

-- =============================================================================
-- FONT CONFIGURATION
-- =============================================================================
local font = wezterm.font_with_fallback({
  { family = 'JetBrains Mono Nerd Font', weight = 'Regular', harfbuzz_features = { 'calt=1', 'clig=1', 'liga=1', 'cv01=1', 'cv02=1', 'cv03=1', 'cv04=1', 'cv05=1', 'cv06=1', 'cv07=1', 'cv08=1', 'cv09=1', 'cv10=1', 'zero=1', 'ss01=1', 'ss02=1', 'ss03=1', 'ss04=1', 'ss05=1' } },
  { family = 'Symbols Nerd Font', scale = 0.9 },
  { family = 'Twemoji', scale = 0.9 },
})

local font_size = 11.0
local line_height = 1.2
local cell_width = 1.0

-- =============================================================================
-- WINDOW SETTINGS
-- =============================================================================
local initial_rows = 35
local initial_cols = 120
local window_padding = {
  left = 16,
  right = 16,
  top = 12,
  bottom = 12,
}
local window_decorations = 'NONE'  -- "NONE", "TITLE", "RESIZE", "TITLE | RESIZE"
local window_background_opacity = 0.92
local window_background_blur = 20
local window_frame = {
  font = wezterm.font({ family = 'JetBrains Mono Nerd Font', weight = 'Regular' }),
  font_size = 11.0,
  active_titlebar_bg = '#181825',
  inactive_titlebar_bg = '#181825',
  active_titlebar_fg = '#cdd6f4',
  inactive_titlebar_fg = '#6c7086',
  active_titlebar_border_bottom = '#cba6f7',
  inactive_titlebar_border_bottom = '#313244',
  button_fg = '#cdd6f4',
  button_bg = '#181825',
  button_hover_fg = '#cba6f7',
  button_hover_bg = '#313244',
}

-- =============================================================================
-- TAB BAR
-- =============================================================================
local enable_tab_bar = true
local hide_tab_bar_if_only_one_tab = false
local tab_bar_at_bottom = false
local use_fancy_tab_bar = true
local tab_max_width = 32
local show_tab_index_in_tab_bar = true
local switch_to_last_active_tab_when_closing_tab = true

-- =============================================================================
-- CURSOR
-- =============================================================================
local default_cursor_style = 'BlinkingBlock'
local cursor_blink_rate = 500
local cursor_blink_ease_in = 'Constant'
local cursor_blink_ease_out = 'Constant'

-- =============================================================================
-- SCROLLBACK
-- =============================================================================
local scrollback_lines = 10000
local enable_scroll_bar = false
local min_scroll_bar_height = 20

-- =============================================================================
-- MOUSE
-- =============================================================================
local mouse_bindings = {
  -- Right click paste
  { event = { Down = { streak = 1, button = 'Right' } }, mods = 'NONE', action = act.PasteFrom 'Clipboard' },
  -- Ctrl+Click to open links
  { event = { Up = { streak = 1, button = 'Left' } }, mods = 'CTRL', action = act.OpenLinkAtMouseCursor },
  -- Ctrl+Shift+Click to select word
  { event = { Up = { streak = 1, button = 'Left' } }, mods = 'CTRL|SHIFT', action = act.SelectWordAtMouseCursor },
  -- Double click select word
  { event = { Up = { streak = 2, button = 'Left' } }, mods = 'NONE', action = act.SelectWordAtMouseCursor },
  -- Triple click select line
  { event = { Up = { streak = 3, button = 'Left' } }, mods = 'NONE', action = act.SelectLineAtMouseCursor },
}

-- =============================================================================
-- KEY BINDINGS
-- =============================================================================
local keys = {
  -- Copy/Paste
  { key = 'c', mods = 'CTRL|SHIFT', action = act.CopyTo 'Clipboard' },
  { key = 'v', mods = 'CTRL|SHIFT', action = act.PasteFrom 'Clipboard' },

  -- Font size
  { key = '=', mods = 'CTRL', action = act.IncreaseFontSize },
  { key = '-', mods = 'CTRL', action = act.DecreaseFontSize },
  { key = '0', mods = 'CTRL', action = act.ResetFontSize },

  -- Tabs
  { key = 't', mods = 'CTRL|SHIFT', action = act.SpawnTab 'CurrentPaneDomain' },
  { key = 'w', mods = 'CTRL|SHIFT', action = act.CloseCurrentTab { confirm = true } },
  { key = 'Tab', mods = 'CTRL', action = act.ActivateTabRelative(1) },
  { key = 'Tab', mods = 'CTRL|SHIFT', action = act.ActivateTabRelative(-1) },
  { key = '1', mods = 'CTRL', action = act.ActivateTab(0) },
  { key = '2', mods = 'CTRL', action = act.ActivateTab(1) },
  { key = '3', mods = 'CTRL', action = act.ActivateTab(2) },
  { key = '4', mods = 'CTRL', action = act.ActivateTab(3) },
  { key = '5', mods = 'CTRL', action = act.ActivateTab(4) },
  { key = '6', mods = 'CTRL', action = act.ActivateTab(5) },
  { key = '7', mods = 'CTRL', action = act.ActivateTab(6) },
  { key = '8', mods = 'CTRL', action = act.ActivateTab(7) },
  { key = '9', mods = 'CTRL', action = act.ActivateTab(8) },

  -- Panes
  { key = 'd', mods = 'CTRL|SHIFT', action = act.SplitHorizontal { domain = 'CurrentPaneDomain' } },
  { key = 'D', mods = 'CTRL|SHIFT|SHIFT', action = act.SplitVertical { domain = 'CurrentPaneDomain' } },
  { key = 'h', mods = 'CTRL|SHIFT', action = act.ActivatePaneDirection 'Left' },
  { key = 'j', mods = 'CTRL|SHIFT', action = act.ActivatePaneDirection 'Down' },
  { key = 'k', mods = 'CTRL|SHIFT', action = act.ActivatePaneDirection 'Up' },
  { key = 'l', mods = 'CTRL|SHIFT', action = act.ActivatePaneDirection 'Right' },
  { key = 'h', mods = 'CTRL|SHIFT|ALT', action = act.AdjustPaneSize { 'Left', 5 } },
  { key = 'j', mods = 'CTRL|SHIFT|ALT', action = act.AdjustPaneSize { 'Down', 5 } },
  { key = 'k', mods = 'CTRL|SHIFT|ALT', action = act.AdjustPaneSize { 'Up', 5 } },
  { key = 'l', mods = 'CTRL|SHIFT|ALT', action = act.AdjustPaneSize { 'Right', 5 } },
  { key = 'x', mods = 'CTRL|SHIFT', action = act.CloseCurrentPane { confirm = true } },
  { key = 'z', mods = 'CTRL|SHIFT', action = act.TogglePaneZoomState },
  { key = 'r', mods = 'CTRL|SHIFT', action = act.RotatePanes 'Clockwise' },
  { key = 'R', mods = 'CTRL|SHIFT|SHIFT', action = act.RotatePanes 'CounterClockwise' },

  -- Scrollback
  { key = 'PageUp', mods = 'SHIFT', action = act.ScrollByPage(-1) },
  { key = 'PageDown', mods = 'SHIFT', action = act.ScrollByPage(1) },
  { key = 'PageUp', mods = 'CTRL|SHIFT', action = act.ScrollByLine(-5) },
  { key = 'PageDown', mods = 'CTRL|SHIFT', action = act.ScrollByLine(5) },
  { key = 'Home', mods = 'SHIFT', action = act.ScrollToTop },
  { key = 'End', mods = 'SHIFT', action = act.ScrollToBottom },

  -- Search
  { key = 'f', mods = 'CTRL|SHIFT', action = act.Search { CaseSensitiveString = '' } },
  { key = '/', mods = 'CTRL|SHIFT', action = act.Search { CaseInSensitiveString = '' } },

  -- Fullscreen
  { key = 'F11', action = act.ToggleFullScreen },
  { key = 'Enter', mods = 'ALT', action = act.ToggleFullScreen },

  -- Reload config
  { key = 'r', mods = 'CTRL|SHIFT', action = act.ReloadConfiguration },

  -- Debug
  { key = 'd', mods = 'CTRL|SHIFT|ALT', action = act.ShowDebugOverlay },

  -- New window
  { key = 'n', mods = 'CTRL|SHIFT', action = act.SpawnWindow },

  -- Quick select
  { key = 'Space', mods = 'CTRL|SHIFT', action = act.QuickSelect },

  -- Command palette
  { key = 'p', mods = 'CTRL|SHIFT', action = act.ActivateCommandPalette },

  -- Vim mode
  { key = 'Space', mods = 'CTRL|SHIFT', action = act.ActivateCopyMode },

  -- Tab navigator
  { key = 't', mods = 'CTRL|SHIFT|ALT', action = act.ShowTabNavigator },
}

-- =============================================================================
-- MOUSE BINDINGS (additional)
-- =============================================================================
local mouse_bindings_extended = {
  { event = { Down = { streak = 1, button = 'Left' } }, mods = 'CTRL', action = act.OpenLinkAtMouseCursor },
  { event = { Down = { streak = 1, button = 'Left' } }, mods = 'CTRL|SHIFT', action = act.SelectWordAtMouseCursor },
}

-- =============================================================================
-- BELL
-- =============================================================================
local audible_bell = 'Disabled'
local visual_bell = {
  fade_in_function = 'EaseIn',
  fade_in_duration_ms = 50,
  fade_out_function = 'EaseOut',
  fade_out_duration_ms = 50,
  target = 'CursorColor',
}

-- =============================================================================
-- PERFORMANCE
-- =============================================================================
local max_fps = 144
local prefer_egl = true
local front_end = 'WebGpu'  -- 'WebGpu', 'OpenGL', 'Software'
local webgpu_power_preference = 'HighPerformance'
local enable_wayland = true
local enable_kitty_graphics = true

-- =============================================================================
-- LAUNCH MENU
-- =============================================================================
local launch_menu = {
  { label = 'Bash', args = { 'bash', '--login' } },
  { label = 'Zsh', args = { 'zsh', '--login' } },
  { label = 'Fish', args = { 'fish', '--login' } },
  { label = 'Tmux', args = { 'tmux', 'new-session', '-A', '-s', 'main' } },
  { key = 'n', mods = 'CTRL|SHIFT', action = act.SpawnCommandInNewTab { args = { 'bash', '--login' } } },
}

-- =============================================================================
-- DOMAINS
-- =============================================================================
local unix_domains = {
  { name = 'local', socket = '/tmp/wezterm.sock' },
}

local ssh_domains = {
  { name = 'remote', remote_address = 'user@host', username = 'user' },
}

-- =============================================================================
-- COLOR SCHEMES (alternatives)
-- =============================================================================
local color_schemes = {
  ['Catppuccin Mocha'] = catppuccin_mocha,

  ['Catppuccin Latte'] = {
    foreground = '#4c4f69',
    background = '#eff1f5',
    cursor_bg = '#dc8a78',
    cursor_fg = '#eff1f5',
    cursor_border = '#dc8a78',
    selection_fg = '#4c4f69',
    selection_bg = '#ccd0da',
    scrollbar_thumb = '#acb0be',
    split = '#ccd0da',
    ansi = { '#eff1f5', '#d20f39', '#40a02b', '#df8e1d', '#1e66f5', '#8839ef', '#179299', '#4c4f69' },
    brights = { '#acb0be', '#d20f39', '#40a02b', '#df8e1d', '#1e66f5', '#8839ef', '#179299', '#4c4f69' },
    indexed = { [16] = '#fe640b', [17] = '#e64553', [18] = '#ccd0da', [19] = '#bcc0cc', [20] = '#acb0be', [21] = '#5c5f77', [22] = '#dc8a78', [23] = '#dd7878' },
    tab_bar = {
      background = '#e6e9ef',
      active_tab = { bg_color = '#8839ef', fg_color = '#eff1f5', intensity = 'Bold' },
      inactive_tab = { bg_color = '#eff1f5', fg_color = '#9ca0b0' },
      inactive_tab_hover = { bg_color = '#ccd0da', fg_color = '#4c4f69' },
      new_tab = { bg_color = '#e6e9ef', fg_color = '#4c4f69' },
      new_tab_hover = { bg_color = '#ccd0da', fg_color = '#8839ef' },
    },
  },

  ['Catppuccin Frappe'] = {
    foreground = '#c6d0f5',
    background = '#303446',
    cursor_bg = '#f2d5cf',
    cursor_fg = '#303446',
    cursor_border = '#f2d5cf',
    selection_fg = '#c6d0f5',
    selection_bg = '#414559',
    scrollbar_thumb = '#626880',
    split = '#414559',
    ansi = { '#303446', '#e78284', '#a6d189', '#e5c890', '#8caaee', '#f4b8e4', '#81c8be', '#babbf1' },
    brights = { '#626880', '#e78284', '#a6d189', '#e5c890', '#8caaee', '#f4b8e4', '#81c8be', '#c6d0f5' },
    indexed = { [16] = '#e78284', [17] = '#ea999c', [18] = '#414559', [19] = '#51576d', [20] = '#626880', [21] = '#b5bfe2', [22] = '#f2d5cf', [23] = '#eebebe' },
    tab_bar = {
      background = '#292c3c',
      active_tab = { bg_color = '#ca9ee6', fg_color = '#303446', intensity = 'Bold' },
      inactive_tab = { bg_color = '#303446', fg_color = '#737994' },
      inactive_tab_hover = { bg_color = '#414559', fg_color = '#c6d0f5' },
      new_tab = { bg_color = '#292c3c', fg_color = '#c6d0f5' },
      new_tab_hover = { bg_color = '#414559', fg_color = '#ca9ee6' },
    },
  },

  ['Catppuccin Macchiato'] = {
    foreground = '#cad3f5',
    background = '#24273a',
    cursor_bg = '#f4dbd6',
    cursor_fg = '#24273a',
    cursor_border = '#f4dbd6',
    selection_fg = '#cad3f5',
    selection_bg = '#363a4f',
    scrollbar_thumb = '#5b6078',
    split = '#363a4f',
    ansi = { '#24273a', '#ed8796', '#a6da95', '#eed49f', '#8aadf4', '#f5bde6', '#8bd5ca', '#b8c0e0' },
    brights = { '#5b6078', '#ed8796', '#a6da95', '#eed49f', '#8aadf4', '#f5bde6', '#8bd5ca', '#cad3f5' },
    indexed = { [16] = '#f5a97f', [17] = '#ee99a0', [18] = '#363a4f', [19] = '#494d64', [20] = '#5b6078', [21] = '#b8c0e0', [22] = '#f4dbd6', [23] = '#f0c6c6' },
    tab_bar = {
      background = '#1e2030',
      active_tab = { bg_color = '#c6a0f6', fg_color = '#24273a', intensity = 'Bold' },
      inactive_tab = { bg_color = '#24273a', fg_color = '#6e738d' },
      inactive_tab_hover = { bg_color = '#363a4f', fg_color = '#cad3f5' },
      new_tab = { bg_color = '#1e2030', fg_color = '#cad3f5' },
      new_tab_hover = { bg_color = '#363a4f', fg_color = '#c6a0f6' },
    },
  },

  ['Dracula'] = {
    foreground = '#f8f8f2',
    background = '#282a36',
    cursor_bg = '#f8f8f2',
    cursor_fg = '#282a36',
    cursor_border = '#f8f8f2',
    selection_fg = '#f8f8f2',
    selection_bg = '#44475a',
    scrollbar_thumb = '#6272a4',
    split = '#44475a',
    ansi = { '#21222c', '#ff5555', '#50fa7b', '#f1fa8c', '#bd93f9', '#ff79c6', '#8be9fd', '#f8f8f2' },
    brights = { '#6272a4', '#ff5555', '#50fa7b', '#f1fa8c', '#bd93f9', '#ff79c6', '#8be9fd', '#f8f8f2' },
    indexed = { [16] = '#ffb86c', [17] = '#ff5555', [18] = '#44475a', [19] = '#4c4f69', [20] = '#6272a4', [21] = '#f8f8f2', [22] = '#f8f8f2', [23] = '#f8f8f2' },
    tab_bar = {
      background = '#21222c',
      active_tab = { bg_color = '#bd93f9', fg_color = '#282a36', intensity = 'Bold' },
      inactive_tab = { bg_color = '#282a36', fg_color = '#6272a4' },
      inactive_tab_hover = { bg_color = '#44475a', fg_color = '#f8f8f2' },
      new_tab = { bg_color = '#21222c', fg_color = '#f8f8f2' },
      new_tab_hover = { bg_color = '#44475a', fg_color = '#bd93f9' },
    },
  },

  ['Nord'] = {
    foreground = '#d8dee9',
    background = '#2e3440',
    cursor_bg = '#d8dee9',
    cursor_fg = '#2e3440',
    cursor_border = '#d8dee9',
    selection_fg = '#d8dee9',
    selection_bg = '#3b4252',
    scrollbar_thumb = '#4c566a',
    split = '#3b4252',
    ansi = { '#3b4252', '#bf616a', '#a3be8c', '#ebcb8b', '#81a1c1', '#b48ead', '#88c0d0', '#e5e9f0' },
    brights = { '#4c566a', '#bf616a', '#a3be8c', '#ebcb8b', '#81a1c1', '#b48ead', '#88c0d0', '#eceff4' },
    indexed = { [16] = '#d08770', [17] = '#bf616a', [18] = '#3b4252', [19] = '#434c5e', [20] = '#4c566a', [21] = '#d8dee9', [22] = '#d8dee9', [23] = '#d8dee9' },
    tab_bar = {
      background = '#2e3440',
      active_tab = { bg_color = '#81a1c1', fg_color = '#2e3440', intensity = 'Bold' },
      inactive_tab = { bg_color = '#2e3440', fg_color = '#4c566a' },
      inactive_tab_hover = { bg_color = '#3b4252', fg_color = '#d8dee9' },
      new_tab = { bg_color = '#2e3440', fg_color = '#d8dee9' },
      new_tab_hover = { bg_color = '#3b4252', fg_color = '#81a1c1' },
    },
  },
}

-- =============================================================================
-- HYPERLINK RULES
-- =============================================================================
local hyperlink_rules = wezterm.default_hyperlink_rules()
table.insert(hyperlink_rules, {
  regex = [[\b\w+://(?:[\w.-]+)\.[a-z]{2,15}\S*\b]],
  format = '$0',
})
table.insert(hyperlink_rules, {
  regex = [[\b\w+@[\w-]+(\.[\w-]+)+\b]],
  format = 'mailto:$0',
})
table.insert(hyperlink_rules, {
  regex = [[\b[a-f0-9]{7,40}\b]],
  format = 'https://github.com/commit/$0',
})
table.insert(hyperlink_rules, {
  regex = [[\b[A-Z]+-\d+\b]],
  format = 'https://jira.example.com/browse/$0',
})

-- =============================================================================
-- QUICK SELECT PATTERNS
-- =============================================================================
local quick_select_patterns = {
  { label = 'open url', pattern = 'https?://\\S+' },
  { label = 'copy hash', pattern = '[a-f0-9]{7,40}' },
  { label = 'copy path', pattern = '(?:^|\\s)(~?/|\\./|\\../)[^\\s\"'>)]+' },
  { label = 'copy ip', pattern = '\\b\\d{1,3}\\.\\d{1,3}\\.\\d{1,3}\\.\\d{1,3}\\b' },
}

-- =============================================================================
-- FINAL CONFIG
-- =============================================================================
return {
  -- Colors
  color_schemes = color_schemes,
  color_scheme = 'Catppuccin Mocha',

  -- Font
  font = font,
  font_size = font_size,
  line_height = line_height,
  cell_width = cell_width,
  font_rules = {
    { intensity = 'Bold', italic = false, font = wezterm.font({ family = 'JetBrains Mono Nerd Font', weight = 'Bold', harfbuzz_features = { 'calt=1', 'clig=1', 'liga=1' } }) },
    { intensity = 'Normal', italic = true, font = wezterm.font({ family = 'JetBrains Mono Nerd Font', weight = 'Regular', style = 'Italic', harfbuzz_features = { 'calt=1', 'clig=1', 'liga=1' } }) },
    { intensity = 'Bold', italic = true, font = wezterm.font({ family = 'JetBrains Mono Nerd Font', weight = 'Bold', style = 'Italic', harfbuzz_features = { 'calt=1', 'clig=1', 'liga=1' } }) },
  },

  -- Window
  initial_rows = initial_rows,
  initial_cols = initial_cols,
  window_padding = window_padding,
  window_decorations = window_decorations,
  window_background_opacity = window_background_opacity,
  window_background_blur = window_background_blur,
  window_frame = window_frame,
  window_close_confirmation = 'NeverPrompt',

  -- Tab bar
  enable_tab_bar = enable_tab_bar,
  hide_tab_bar_if_only_one_tab = hide_tab_bar_if_only_one_tab,
  tab_bar_at_bottom = tab_bar_at_bottom,
  use_fancy_tab_bar = use_fancy_tab_bar,
  tab_max_width = tab_max_width,
  show_tab_index_in_tab_bar = show_tab_index_in_tab_bar,
  switch_to_last_active_tab_when_closing_tab = switch_to_last_active_tab_when_closing_tab,

  -- Cursor
  default_cursor_style = default_cursor_style,
  cursor_blink_rate = cursor_blink_rate,
  cursor_blink_ease_in = cursor_blink_ease_in,
  cursor_blink_ease_out = cursor_blink_ease_out,

  -- Scrollback
  scrollback_lines = scrollback_lines,
  enable_scroll_bar = enable_scroll_bar,
  min_scroll_bar_height = min_scroll_bar_height,

  -- Mouse
  mouse_bindings = mouse_bindings,
  mouse_wheel_scrolls_tabs = false,

  -- Keys
  keys = keys,
  key_tables = {
    copy_mode = {
      { key = 'Escape', mods = 'NONE', action = act.CopyMode 'Close' },
      { key = 'q', mods = 'NONE', action = act.CopyMode 'Close' },
      { key = 'h', mods = 'NONE', action = act.CopyMode 'MoveLeft' },
      { key = 'j', mods = 'NONE', action = act.CopyMode 'MoveDown' },
      { key = 'k', mods = 'NONE', action = act.CopyMode 'MoveUp' },
      { key = 'l', mods = 'NONE', action = act.CopyMode 'MoveRight' },
      { key = 'w', mods = 'NONE', action = act.CopyMode 'MoveForwardWord' },
      { key = 'b', mods = 'NONE', action = act.CopyMode 'MoveBackwardWord' },
      { key = 'e', mods = 'NONE', action = act.CopyMode 'MoveForwardWordEnd' },
      { key = '0', mods = 'NONE', action = act.CopyMode 'MoveToStartOfLine' },
      { key = '$', mods = 'NONE', action = act.CopyMode 'MoveToEndOfLineContent' },
      { key = 'g', mods = 'NONE', action = act.CopyMode 'MoveToScrollbackTop' },
      { key = 'G', mods = 'NONE', action = act.CopyMode 'MoveToScrollbackBottom' },
      { key = 'v', mods = 'NONE', action = act.CopyMode { SetSelectionMode = 'Cell' } },
      { key = 'V', mods = 'NONE', action = act.CopyMode { SetSelectionMode = 'Line' } },
      { key = 'v', mods = 'CTRL', action = act.CopyMode { SetSelectionMode = 'Block' } },
      { key = 'y', mods = 'NONE', action = act.Multiple { { CopyTo = 'ClipboardAndPrimarySelection' }, { CopyMode = 'Close' } } },
      { key = 'Enter', mods = 'NONE', action = act.Multiple { { CopyTo = 'ClipboardAndPrimarySelection' }, { CopyMode = 'Close' } } },
      { key = 'PageUp', mods = 'NONE', action = act.CopyMode 'PageUp' },
      { key = 'PageDown', mods = 'NONE', action = act.CopyMode 'PageDown' },
      { key = 'Space', mods = 'NONE', action = act.CopyMode { SetSelectionMode = 'Cell' } },
    },
    search_mode = {
      { key = 'Escape', mods = 'NONE', action = act.CopyMode 'Close' },
      { key = 'Enter', mods = 'NONE', action = act.CopyMode 'PriorMatch' },
      { key = 'Enter', mods = 'SHIFT', action = act.CopyMode 'NextMatch' },
      { key = 'n', mods = 'CTRL', action = act.CopyMode 'NextMatch' },
      { key = 'p', mods = 'CTRL', action = act.CopyMode 'PriorMatch' },
      { key = 'r', mods = 'CTRL', action = act.CopyMode 'CycleMatchType' },
      { key = 'u', mods = 'CTRL', action = act.CopyMode 'ClearPattern' },
    },
  },

  -- Performance
  max_fps = max_fps,
  prefer_egl = prefer_egl,
  front_end = front_end,
  webgpu_power_preference = webgpu_power_preference,
  enable_wayland = enable_wayland,
  enable_kitty_graphics = enable_kitty_graphics,

  -- Features
  audible_bell = audible_bell,
  visual_bell = visual_bell,
  tab_bar_style = 'slanted',
  underline_position = -2,
  underline_thickness = 2,
  bold_brightens_ansi_colors = true,
  force_reverse_video_cursor = false,

  -- Hyperlinks
  hyperlink_rules = hyperlink_rules,

  -- Quick select
  quick_select_patterns = quick_select_patterns,

  -- Launch
  launch_menu = launch_menu,
  default_prog = { 'bash', '--login' },
  default_domain = 'local',
  unix_domains = unix_domains,
  ssh_domains = ssh_domains,

  -- Debug
  debug_key_events = false,
  warn_about_missing_glyphs = true,

  -- IME
  use_ime = true,
  ime_preedit_rendering = 'Builtin',

  -- Scroll
  scroll_to_bottom_on_input = true,
}