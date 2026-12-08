-- Neovim Configuration - Catppuccin Theme with Modern Lua Setup
-- Optimized for rustos desktop-rice

-- =============================================================================
-- BOOTSTRAP LAZY.NVIM
-- =============================================================================
local lazypath = vim.fn.stdpath("data") .. "/lazy/lazy.nvim"
if not vim.loop.fs_stat(lazypath) then
    vim.fn.system({
        "git", "clone", "--filter=blob:none",
        "https://github.com/folke/lazy.nvim.git",
        "--branch=stable", lazypath,
    })
end
vim.opt.rtp:prepend(lazypath)

-- =============================================================================
-- LEADER KEYS
-- =============================================================================
vim.g.mapleader = " "
vim.g.maplocalleader = "\\"

-- =============================================================================
-- BASIC SETTINGS
-- =============================================================================
local opt = vim.opt

-- UI
opt.number = true
opt.relativenumber = true
opt.cursorline = true
opt.cursorcolumn = false
opt.signcolumn = "yes:1"
opt.colorcolumn = "100"
opt.scrolloff = 8
opt.sidescrolloff = 8
opt.wrap = false
opt.linebreak = true
opt.breakindent = true
opt.showbreak = "↳ "
opt.list = true
opt.listchars = { tab = "→ ", trail = "·", extends = "»", precedes = "«", nbsp = "␣" }
opt.fillchars = { eob = " ", fold = " ", foldopen = "▾", foldsep = "│", foldclose = "▸" }
opt.termguicolors = true
opt.background = "dark"
opt.winblend = 10
opt.pumblend = 10
opt.conceallevel = 2
opt.concealcursor = "nc"

-- Editing
opt.expandtab = true
opt.tabstop = 4
opt.shiftwidth = 4
opt.softtabstop = 4
opt.smartindent = true
opt.autoindent = true
opt.smarttab = true
opt.shiftround = true
opt.joinspaces = false
opt.formatoptions = "jcroqlnt"
opt.textwidth = 100

-- Search
opt.ignorecase = true
opt.smartcase = true
opt.incsearch = true
opt.hlsearch = true
opt.inccommand = "split"

-- Files
opt.undofile = true
opt.undolevels = 10000
opt.swapfile = false
opt.backup = false
opt.writebackup = false
opt.autoread = true
opt.autowrite = true
opt.hidden = true

-- Completion
opt.completeopt = "menu,menuone,noselect,preview"
opt.pumheight = 15
opt.wildmode = "longest:full,full"
opt.wildignorecase = true

-- Mouse
opt.mouse = "a"
opt.mousemoveevent = true

-- Clipboard
opt.clipboard = "unnamedplus"

-- Split
opt.splitbelow = true
opt.splitright = true
opt.splitkeep = "screen"

-- Folding
opt.foldmethod = "expr"
opt.foldexpr = "nvim_treesitter#foldexpr()"
opt.foldlevel = 99
opt.foldlevelstart = 99
opt.foldenable = true

-- Performance
opt.updatetime = 200
opt.timeoutlen = 300
opt.ttimeoutlen = 10
opt.redrawtime = 1500
opt.maxmempattern = 20000

-- =============================================================================
-- KEYMAPS
-- =============================================================================
local map = vim.keymap.set
local opts = { noremap = true, silent = true }

-- Better window navigation
map("n", "<C-h>", "<C-w>h", opts)
map("n", "<C-j>", "<C-w>j", opts)
map("n", "<C-k>", "<C-w>k", opts)
map("n", "<C-l>", "<C-w>l", opts)

-- Resize windows
map("n", "<C-Up>", ":resize +2<CR>", opts)
map("n", "<C-Down>", ":resize -2<CR>", opts)
map("n", "<C-Left>", ":vertical resize -2<CR>", opts)
map("n", "<C-Right>", ":vertical resize +2<CR>", opts)

-- Buffer navigation
map("n", "<S-h>", ":bprevious<CR>", opts)
map("n", "<S-l>", ":bnext<CR>", opts)
map("n", "<leader>bd", ":bdelete<CR>", opts)
map("n", "<leader>bD", ":bdelete!<CR>", opts)

-- Better indenting
map("v", "<", "<gv", opts)
map("v", ">", ">gv", opts)

-- Move lines
map("n", "<A-j>", ":m .+1<CR>==", opts)
map("n", "<A-k>", ":m .-2<CR>==", opts)
map("v", "<A-j>", ":m '>+1<CR>gv=gv", opts)
map("v", "<A-k>", ":m '<-2<CR>gv=gv", opts)

-- Clear search highlight
map("n", "<leader>h", ":nohlsearch<CR>", opts)

-- Save file
map("n", "<leader>w", ":write<CR>", opts)
map("n", "<leader>W", ":wall<CR>", opts)

-- Quit
map("n", "<leader>q", ":quit<CR>", opts)
map("n", "<leader>Q", ":qall<CR>", opts)

-- Toggle options
map("n", "<leader>tn", ":set number!<CR>", opts)
map("n", "<leader>tr", ":set relativenumber!<CR>", opts)
map("n", "<leader>tw", ":set wrap!<CR>", opts)
map("n", "<leader>ts", ":set spell!<CR>", opts)
map("n", "<leader>tl", ":set list!<CR>", opts)

-- Terminal
map("n", "<leader>tf", ":terminal<CR>", opts)
map("n", "<leader>tv", ":vsplit | terminal<CR>", opts)
map("n", "<leader>th", ":split | terminal<CR>", opts)
map("t", "<Esc>", "<C-\\><C-n>", opts)
map("t", "<C-h>", "<C-\\><C-n><C-w>h", opts)
map("t", "<C-j>", "<C-\\><C-n><C-w>j", opts)
map("t", "<C-k>", "<C-\\><C-n><C-w>k", opts)
map("t", "<C-l>", "<C-\\><C-n><C-w>l", opts)

-- Diagnostics
map("n", "<leader>cd", vim.diagnostic.open_float, opts)
map("n", "[d", vim.diagnostic.goto_prev, opts)
map("n", "]d", vim.diagnostic.goto_next, opts)
map("n", "<leader>cl", vim.diagnostic.setloclist, opts)

-- LSP (will be set up in LSP config)
-- map("n", "gd", vim.lsp.buf.definition, opts)
-- map("n", "gr", vim.lsp.buf.references, opts)
-- map("n", "K", vim.lsp.buf.hover, opts)
-- map("n", "<leader>ca", vim.lsp.buf.code_action, opts)
-- map("n", "<leader>rn", vim.lsp.buf.rename, opts)

-- =============================================================================
-- AUTOCOMMANDS
-- =============================================================================
local augroup = vim.api.nvim_create_augroup
local autocmd = vim.api.nvim_create_autocmd

-- Highlight on yank
augroup("YankHighlight", { clear = true })
autocmd("TextYankPost", {
    group = "YankHighlight",
    callback = function()
        vim.highlight.on_yank({ higroup = "IncSearch", timeout = 200 })
    end,
})

-- Remove trailing whitespace on save
augroup("TrimWhitespace", { clear = true })
autocmd("BufWritePre", {
    group = "TrimWhitespace",
    pattern = "*",
    command = "%s/\\s\\+$//e",
})

-- Auto-resize splits when window is resized
augroup("AutoResize", { clear = true })
autocmd("VimResized", {
    group = "AutoResize",
    command = "wincmd =",
})

-- Return to last edit position
augroup("LastPosition", { clear = true })
autocmd("BufReadPost", {
    group = "LastPosition",
    callback = function()
        local mark = vim.api.nvim_buf_get_mark(0, '"')
        local lcount = vim.api.nvim_buf_line_count(0)
        if mark[1] > 0 and mark[1] <= lcount then
            pcall(vim.api.nvim_win_set_cursor, 0, mark)
        end
    end,
})

-- Close certain filetypes with q
augroup("CloseWithQ", { clear = true })
autocmd("FileType", {
    group = "CloseWithQ",
    pattern = { "help", "man", "qf", "lspinfo", "checkhealth", "notify" },
    callback = function(event)
        vim.bo[event.buf].buflisted = false
        map("n", "q", "<cmd>close<cr>", { buffer = event.buf, silent = true })
    end,
})

-- Disable auto-comment on new line
augroup("AutoComment", { clear = true })
autocmd("FileType", {
    group = "AutoComment",
    pattern = "*",
    command = "setlocal formatoptions-=c formatoptions-=r formatoptions-=o",
})

-- Large file optimizations
augroup("LargeFile", { clear = true })
autocmd("BufReadPre", {
    group = "LargeFile",
    callback = function(event)
        local max_size = 10 * 1024 * 1024 -- 10MB
        local ok, stats = pcall(vim.loop.fs_stat, event.match)
        if ok and stats and stats.size > max_size then
            vim.b[event.buf].large_file = true
            vim.opt_local.syntax = "off"
            vim.opt_local.foldmethod = "manual"
            vim.opt_local.undofile = false
            vim.opt_local.swapfile = false
            vim.opt_local.bufhidden = "unload"
            vim.opt_local.bufhidden = "unload"
        end
    end,
})

-- =============================================================================
-- PLUGINS
-- =============================================================================
require("lazy").setup({

    -- -------------------------------------------------------------------------
    -- THEMES
    -- -------------------------------------------------------------------------
    {
        "catppuccin/nvim",
        name = "catppuccin",
        priority = 1000,
        lazy = false,
        config = function()
            require("catppuccin").setup({
                flavour = "mocha", -- latte, frappe, macchiato, mocha
                background = {
                    light = "latte",
                    dark = "mocha",
                },
                transparent_background = false,
                show_end_of_buffer = false,
                term_colors = true,
                dim_inactive = {
                    enabled = false,
                    shade = "dark",
                    percentage = 0.15,
                },
                no_italic = false,
                no_bold = false,
                no_underline = false,
                styles = {
                    comments = { "italic" },
                    conditionals = { "italic" },
                    loops = {},
                    functions = { "bold" },
                    keywords = { "italic" },
                    strings = {},
                    variables = {},
                    numbers = {},
                    booleans = {},
                    properties = {},
                    types = { "bold" },
                    operators = {},
                },
                color_overrides = {},
                custom_highlights = function(colors)
                    return {
                        -- Custom highlights for glassmorphism feel
                        NormalFloat = { bg = colors.mantle },
                        FloatBorder = { fg = colors.mauve, bg = colors.mantle },
                        Pmenu = { bg = colors.mantle, fg = colors.text },
                        PmenuSel = { bg = colors.surface2, fg = colors.text, style = { "bold" } },
                        PmenuSbar = { bg = colors.surface0 },
                        PmenuThumb = { bg = colors.overlay0 },
                        TelescopeNormal = { bg = colors.mantle },
                        TelescopeBorder = { fg = colors.mauve, bg = colors.mantle },
                        TelescopePromptNormal = { bg = colors.surface0 },
                        TelescopePromptBorder = { fg = colors.mauve, bg = colors.surface0 },
                        TelescopeResultsNormal = { bg = colors.mantle },
                        TelescopeResultsBorder = { fg = colors.surface0, bg = colors.mantle },
                        TelescopePreviewNormal = { bg = colors.mantle },
                        TelescopePreviewBorder = { fg = colors.surface0, bg = colors.mantle },
                        WhichKeyFloat = { bg = colors.mantle },
                        WhichKeyBorder = { fg = colors.mauve, bg = colors.mantle },
                        NoicePopup = { bg = colors.mantle },
                        NoicePopupBorder = { fg = colors.mauve, bg = colors.mantle },
                        NotifyBackground = { bg = colors.mantle },
                        NotifyBorder = { fg = colors.mauve, bg = colors.mantle },
                    }
                end,
                integrations = {
                    cmp = true,
                    gitsigns = true,
                    nvimtree = true,
                    telescope = true,
                    notify = true,
                    mini = true,
                    leap = true,
                    markdown = true,
                    mason = true,
                    neotest = true,
                    noice = true,
                    notify = true,
                    treesitter = true,
                    treesitter_context = true,
                    which_key = true,
                    native_lsp = {
                        enabled = true,
                        virtual_text = {
                            errors = { "italic" },
                            hints = { "italic" },
                            warnings = { "italic" },
                            information = { "italic" },
                        },
                        underlines = {
                            errors = { "underline" },
                            hints = { "underline" },
                            warnings = { "underline" },
                            information = { "underline" },
                        },
                        inlay_hints = {
                            background = true,
                        },
                    },
                },
            })
            vim.cmd.colorscheme("catppuccin")
        end,
    },

    -- Dracula theme (alternative)
    {
        "Mofiqul/dracula.nvim",
        lazy = true,
        config = function()
            require("dracula").setup({
                colors = {},
                show_end_of_buffer = false,
                transparent_bg = false,
                lualine_bg_color = "#282a36",
                italic_comment = true,
            })
        end,
    },

    -- Nord theme (alternative)
    {
        "shaunsingh/nord.nvim",
        lazy = true,
        config = function()
            vim.g.nord_contrast = true
            vim.g.nord_borders = true
            vim.g.nord_disable_background = false
            vim.g.nord_italic = true
            vim.g.nord_uniform_diff_background = true
            vim.g.nord_bold = true
        end,
    },

    -- -------------------------------------------------------------------------
    -- UI ENHANCEMENTS
    -- -------------------------------------------------------------------------
    {
        "nvim-lualine/lualine.nvim",
        dependencies = { "nvim-tree/nvim-web-devicons" },
        event = "VeryLazy",
        config = function()
            require("lualine").setup({
                options = {
                    theme = "catppuccin",
                    component_separators = { left = "│", right = "│" },
                    section_separators = { left = "", right = "" },
                    disabled_filetypes = { statusline = { "dashboard", "alpha" } },
                    globalstatus = true,
                },
                sections = {
                    lualine_a = { "mode" },
                    lualine_b = { "branch", "diff", "diagnostics" },
                    lualine_c = { { "filename", path = 1, symbols = { modified = "●", readonly = "🔒", unnamed = "[No Name]" } } },
                    lualine_x = { "encoding", "fileformat", "filetype" },
                    lualine_y = { "progress" },
                    lualine_z = { "location" },
                },
                inactive_sections = {
                    lualine_a = {},
                    lualine_b = {},
                    lualine_c = { "filename" },
                    lualine_x = { "location" },
                    lualine_y = {},
                    lualine_z = {},
                },
                extensions = { "neo-tree", "lazy", "mason", "trouble" },
            })
        end,
    },

    {
        "akinsho/bufferline.nvim",
        version = "*",
        dependencies = { "nvim-tree/nvim-web-devicons" },
        event = "VeryLazy",
        config = function()
            require("bufferline").setup({
                options = {
                    mode = "buffers",
                    numbers = "ordinal",
                    close_command = "bdelete! %d",
                    right_mouse_command = "bdelete! %d",
                    left_mouse_command = "buffer %d",
                    middle_mouse_command = nil,
                    indicator = { icon = "▎", style = "icon" },
                    buffer_close_icon = "✕",
                    modified_icon = "●",
                    close_icon = "✕",
                    left_trunc_marker = "◀",
                    right_trunc_marker = "▶",
                    max_name_length = 18,
                    max_prefix_length = 15,
                    truncate_names = true,
                    tab_size = 18,
                    diagnostics = "nvim_lsp",
                    diagnostics_update_in_insert = false,
                    offsets = {
                        { filetype = "neo-tree", text = "File Explorer", text_align = "center", separator = true },
                    },
                    color_icons = true,
                    show_buffer_icons = true,
                    show_buffer_close_icons = true,
                    show_close_icon = true,
                    show_tab_indicators = true,
                    persist_buffer_sort = true,
                    separator_style = "thin",
                    enforce_regular_tabs = false,
                    always_show_bufferline = true,
                    hover = { enabled = true, delay = 200, reveal = { "close" } },
                    sort_by = "insert_after_current",
                },
                highlights = require("catppuccin.groups.integrations.bufferline").get(),
            })
        end,
    },

    {
        "folke/noice.nvim",
        event = "VeryLazy",
        dependencies = { "MunifTanjim/nui.nvim", "rcarriga/nvim-notify" },
        config = function()
            require("noice").setup({
                lsp = {
                    override = {
                        ["vim.lsp.util.convert_input_to_markdown_lines"] = true,
                        ["vim.lsp.util.stylize_markdown"] = true,
                        ["vim.lsp.util.convert_input_to_markdown_lines"] = true,
                    },
                    hover = { enabled = true },
                    signature = { enabled = true },
                },
                routes = {
                    { filter = { event = "msg_show", find = "%d+L, %d+B" }, opts = { skip = true } },
                    { filter = { event = "msg_show", find = "^%d+ more lines" }, opts = { skip = true } },
                    { filter = { event = "msg_show", find = "^%d+ fewer lines" }, opts = { skip = true } },
                },
                presets = {
                    bottom_search = true,
                    command_palette = true,
                    long_message_to_split = true,
                    inc_rename = true,
                    lsp_doc_border = true,
                },
                views = {
                    cmdline_popup = {
                        border = { style = "rounded", padding = { 0, 1 } },
                        filter_options = {},
                        win_options = { winhighlight = "NormalFloat:NormalFloat,FloatBorder:FloatBorder" },
                    },
                },
            })
            require("notify").setup({
                background_colour = "#1e1e2e",
                render = "wrapped-compact",
                stages = "slide",
                timeout = 3000,
                max_height = function() return math.floor(vim.o.lines * 0.75) end,
                max_width = function() return math.floor(vim.o.columns * 0.75) end,
            })
        end,
    },

    {
        "folke/which-key.nvim",
        event = "VeryLazy",
        config = function()
            require("which-key").setup({
                plugins = { spelling = { enabled = true }, presets = { operators = true, motions = true, text_objects = true, windows = true, nav = true, z = true, g = true } },
                window = { border = "rounded", padding = { 2, 2, 2, 2 }, winblend = 10 },
                layout = { height = { min = 4, max = 25 }, width = { min = 20, max = 50 }, spacing = 3, align = "left" },
                ignore_missing = true,
                show_help = true,
                triggers = "auto",
            })
        end,
    },

    {
        "stevearc/dressing.nvim",
        event = "VeryLazy",
        config = function()
            require("dressing").setup({
                input = { enabled = true, default_prompt = "➤ ", trim_prompt = true, title_pos = "left", insert_only = true, start_in_insert = true, border = "rounded", relative = "cursor", prefer_width = 40, width = nil, max_width = { 140, 0.9 }, min_width = { 20, 0.2 }, buf_options = {}, win_options = { wrap = false, list = true, listchars = "precedes:←,extends:→", sidescrolloff = 0 }, mappings = { n = { ["<Esc>"] = "Close", ["<CR>"] = "Confirm" }, i = { ["<C-c>"] = "Close", ["<CR>"] = "Confirm", ["<C-u>"] = "DeleteLine" } } },
                select = { enabled = true, backend = { "telescope", "builtin" }, trim_prompt = true, telescope = nil, builtin = { show_numbers = true, border = "rounded", relative = "editor", anchor = "NW", win_options = { winblend = 10, winhighlight = "Normal:Normal,NormalNC:NormalNC,FloatBorder:FloatBorder,CursorLine:Visual,Search:None" }, width = 0.5, max_height = 0.4, min_width = 20, mappings = { ["<Esc>"] = "Close", ["<CR>"] = "Confirm", ["<C-c>"] = "Close", ["<C-n>"] = "Next", ["<C-p>"] = "Prev", ["<C-j>"] = "Next", ["<C-k>"] = "Prev" } } },
            })
        end,
    },

    -- -------------------------------------------------------------------------
    -- FILE EXPLORER
    -- -------------------------------------------------------------------------
    {
        "nvim-neo-tree/neo-tree.nvim",
        branch = "v3.x",
        dependencies = { "nvim-lua/plenary.nvim", "nvim-tree/nvim-web-devicons", "MunifTanjim/nui.nvim" },
        cmd = "Neotree",
        keys = {
            { "<leader>e", "<cmd>Neotree toggle<cr>", desc = "Toggle File Explorer" },
            { "<leader>E", "<cmd>Neotree focus<cr>", desc = "Focus File Explorer" },
        },
        config = function()
            require("neo-tree").setup({
                close_if_last_window = true,
                popup_border_style = "rounded",
                enable_git_status = true,
                enable_diagnostics = true,
                open_files_do_not_replace_types = { "terminal", "trouble", "qf" },
                sort_case_insensitive = false,
                default_component_configs = {
                    container = { enable_character_fade = true },
                    indent = { indent_size = 2, padding = 1, with_markers = true, indent_marker = "│", last_indent_marker = "└", highlight = "NeoTreeIndentMarker", with_expanders = true, expander_collapsed = "▸", expander_expanded = "▾", expander_highlight = "NeoTreeExpander" },
                    icon = { folder_closed = "󰉋", folder_open = "󰉌", folder_empty = "󰉖", default = "󰈚", highlight = "NeoTreeFileIcon" },
                    modified = { symbol = "[+]", highlight = "NeoTreeModified" },
                    name = { trailing_slash = false, use_git_status_colors = true, highlight = "NeoTreeFileName" },
                    git_status = { symbols = { added = "✚", modified = "●", deleted = "✖", renamed = "󰁕", untracked = "★", ignored = "◌", unstaged = "✚", staged = "●", conflict = "⚔" } },
                },
                window = {
                    position = "left",
                    width = 32,
                    mapping_options = { noremap = true, nowait = true },
                    mappings = {
                        ["<space>"] = { "toggle_node", nowait = false },
                        ["<2-LeftMouse>"] = "open",
                        ["<cr>"] = "open",
                        ["<esc>"] = "cancel",
                        ["P"] = { "toggle_preview", config = { use_float = true } },
                        ["l"] = "focus_preview",
                        ["S"] = "open_split",
                        ["s"] = "open_vsplit",
                        ["t"] = "open_tabnew",
                        ["w"] = "open_with_window_picker",
                        ["C"] = "close_node",
                        ["z"] = "close_all_nodes",
                        ["a"] = { "add", config = { show_path = "relative" } },
                        ["A"] = "add_directory",
                        ["d"] = "delete",
                        ["r"] = "rename",
                        ["y"] = "copy_to_clipboard",
                        ["x"] = "cut_to_clipboard",
                        ["p"] = "paste_from_clipboard",
                        ["c"] = "copy",
                        ["m"] = "move",
                        ["q"] = "close_window",
                        ["R"] = "refresh",
                        ["?"] = "show_help",
                        ["<"] = "prev_source",
                        [">"] = "next_source",
                    },
                },
                nesting_rules = {},
                filesystem = {
                    filtered_items = {
                        visible = false,
                        hide_dotfiles = false,
                        hide_gitignored = false,
                        hide_hidden = true,
                        hide_by_name = { ".git", "node_modules", "__pycache__", ".DS_Store", "thumbs.db" },
                        hide_by_pattern = { "*.meta", "*/src/*/tsconfig.json" },
                        always_show = { ".gitignore", ".env" },
                        never_show = { ".git", ".DS_Store", "thumbs.db" },
                        never_show_by_pattern = { ".null-ls_*" },
                    },
                    follow_current_file = { enabled = true, leave_dirs_open = false },
                    group_empty_dirs = false,
                    hijack_netrw_behavior = "open_default",
                    use_libuv_file_watcher = true,
                },
                buffers = { follow_current_file = { enabled = true, leave_dirs_open = false }, group_empty_dirs = true, show_unloaded = true },
                git_status = { window = { position = "float", mappings = { ["A"] = "git_add_all", ["gu"] = "git_unstage_file", ["ga"] = "git_add_file", ["gr"] = "git_revert_file", ["gc"] = "git_commit", ["gp"] = "git_push", ["gg"] = "git_commit_and_push" } } },
            })
        end,
    },

    -- -------------------------------------------------------------------------
    -- FUZZY FINDER
    -- -------------------------------------------------------------------------
    {
        "nvim-telescope/telescope.nvim",
        branch = "0.1.x",
        dependencies = { "nvim-lua/plenary.nvim", { "nvim-telescope/telescope-fzf-native.nvim", build = "make" }, "nvim-tree/nvim-web-devicons" },
        cmd = "Telescope",
        keys = {
            { "<leader>ff", "<cmd>Telescope find_files<cr>", desc = "Find Files" },
            { "<leader>fg", "<cmd>Telescope live_grep<cr>", desc = "Live Grep" },
            { "<leader>fb", "<cmd>Telescope buffers<cr>", desc = "Buffers" },
            { "<leader>fh", "<cmd>Telescope help_tags<cr>", desc = "Help Tags" },
            { "<leader>fr", "<cmd>Telescope oldfiles<cr>", desc = "Recent Files" },
            { "<leader>fc", "<cmd>Telescope commands<cr>", desc = "Commands" },
            { "<leader>fk", "<cmd>Telescope keymaps<cr>", desc = "Keymaps" },
            { "<leader>fs", "<cmd>Telescope grep_string<cr>", desc = "Grep String" },
            { "<leader>fd", "<cmd>Telescope diagnostics<cr>", desc = "Diagnostics" },
            { "<leader>fm", "<cmd>Telescope marks<cr>", desc = "Marks" },
            { "<leader>f/", "<cmd>Telescope current_buffer_fuzzy_find<cr>", desc = "Buffer Fuzzy Find" },
        },
        config = function()
            local telescope = require("telescope")
            local actions = require("telescope.actions")
            local themes = require("telescope.themes")

            telescope.setup({
                defaults = {
                    prompt_prefix = " ",
                    selection_caret = " ",
                    path_display = { "truncate" },
                    sorting_strategy = "ascending",
                    layout_strategy = "horizontal",
                    layout_config = {
                        horizontal = { prompt_position = "top", preview_width = 0.55, results_width = 0.8 },
                        vertical = { mirror = false },
                        width = 0.87,
                        height = 0.80,
                        preview_cutoff = 120,
                    },
                    file_ignore_patterns = { "node_modules", ".git/", "%.lock", "__pycache__", "%.min.js", "%.min.css" },
                    generic_sorter = require("telescope.sorters").get_generic_fuzzy_sorter,
                    file_sorter = require("telescope.sorters").get_fuzzy_file_sorter,
                    winblend = 10,
                    border = {},
                    borderchars = { "─", "│", "─", "│", "╭", "╮", "╯", "╰" },
                    color_devicons = true,
                    set_env = { ["COLORTERM"] = "truecolor" },
                    mappings = {
                        i = {
                            ["<C-n>"] = actions.move_selection_next,
                            ["<C-p>"] = actions.move_selection_previous,
                            ["<C-c>"] = actions.close,
                            ["<C-j>"] = actions.cycle_history_next,
                            ["<C-k>"] = actions.cycle_history_prev,
                            ["<C-q>"] = actions.send_to_qflist + actions.open_qflist,
                            ["<M-q>"] = actions.send_selected_to_qflist + actions.open_qflist,
                            ["<C-u>"] = false,
                            ["<C-d>"] = false,
                        },
                        n = {
                            ["<Esc>"] = actions.close,
                            ["<C-c>"] = actions.close,
                            ["<C-q>"] = actions.send_to_qflist + actions.open_qflist,
                            ["<M-q>"] = actions.send_selected_to_qflist + actions.open_qflist,
                            ["q"] = actions.close,
                        },
                    },
                },
                pickers = {
                    find_files = { hidden = true, find_command = { "rg", "--files", "--hidden", "--glob", "!**/.git/*" } },
                    live_grep = { additional_args = function() return { "--hidden", "--glob", "!**/.git/*" } end },
                    buffers = { show_all_buffers = true, sort_lastused = true, ignore_current_buffer = true },
                    help_tags = { show_version = true },
                },
                extensions = {
                    fzf = { fuzzy = true, override_generic_sorter = true, override_file_sorter = true, case_mode = "smart_case" },
                },
            })

            telescope.load_extension("fzf")
        end,
    },

    -- -------------------------------------------------------------------------
    -- TREESITTER
    -- -------------------------------------------------------------------------
    {
        "nvim-treesitter/nvim-treesitter",
        build = ":TSUpdate",
        event = { "BufReadPost", "BufNewFile" },
        dependencies = {
            "nvim-treesitter/nvim-treesitter-textobjects",
            "nvim-treesitter/nvim-treesitter-context",
        },
        config = function()
            require("nvim-treesitter.configs").setup({
                ensure_installed = {
                    "bash", "c", "cpp", "css", "dockerfile", "go", "html", "javascript",
                    "json", "lua", "markdown", "markdown_inline", "python", "query",
                    "regex", "rust", "toml", "typescript", "vim", "vimdoc", "yaml",
                },
                sync_install = false,
                auto_install = true,
                ignore_install = {},
                highlight = {
                    enable = true,
                    additional_vim_regex_highlighting = false,
                },
                indent = { enable = true },
                incremental_selection = {
                    enable = true,
                    keymaps = {
                        init_selection = "<C-space>",
                        node_incremental = "<C-space>",
                        scope_incremental = "<C-s>",
                        node_decremental = "<M-space>",
                    },
                },
                textobjects = {
                    select = {
                        enable = true,
                        lookahead = true,
                        keymaps = {
                            ["af"] = "@function.outer",
                            ["if"] = "@function.inner",
                            ["ac"] = "@class.outer",
                            ["ic"] = "@class.inner",
                            ["aa"] = "@parameter.outer",
                            ["ia"] = "@parameter.inner",
                        },
                    },
                    move = {
                        enable = true,
                        set_jumps = true,
                        goto_next_start = { ["]m"] = "@function.outer", ["]]"] = "@class.outer" },
                        goto_next_end = { ["]M"] = "@function.outer", ["]["] = "@class.outer" },
                        goto_previous_start = { ["[m"] = "@function.outer", ["[["] = "@class.outer" },
                        goto_previous_end = { ["[M"] = "@function.outer", ["[]"] = "@class.outer" },
                    },
                    swap = {
                        enable = true,
                        swap_next = { ["<leader>a"] = "@parameter.inner" },
                        swap_previous = { ["<leader>A"] = "@parameter.inner" },
                    },
                },
            })

            require("treesitter-context").setup({
                enable = true,
                max_lines = 3,
                min_window_height = 0,
                line_numbers = true,
                multiline_threshold = 20,
                trim_scope = "outer",
                mode = "cursor",
                separator = "─",
            })
        end,
    },

    -- -------------------------------------------------------------------------
    -- LSP
    -- -------------------------------------------------------------------------
    {
        "neovim/nvim-lspconfig",
        event = { "BufReadPre", "BufNewFile" },
        dependencies = {
            "williamboman/mason.nvim",
            "williamboman/mason-lspconfig.nvim",
            "hrsh7th/cmp-nvim-lsp",
            "folke/neodev.nvim",
            "b0o/SchemaStore.nvim",
        },
        config = function()
            require("neodev").setup()

            local lspconfig = require("lspconfig")
            local capabilities = require("cmp_nvim_lsp").default_capabilities()

            -- Diagnostic signs
            local signs = { Error = " ", Warn = " ", Hint = " ", Info = " " }
            for type, icon in pairs(signs) do
                local hl = "DiagnosticSign" .. type
                vim.fn.sign_define(hl, { text = icon, texthl = hl, numhl = hl })
            end

            vim.diagnostic.config({
                virtual_text = { prefix = "●", source = "if_many", spacing = 4 },
                float = { border = "rounded", source = "always", header = "", prefix = "" },
                signs = true,
                underline = true,
                update_in_insert = false,
                severity_sort = true,
            })

            -- LSP servers
            local servers = {
                lua_ls = {
                    settings = {
                        Lua = {
                            runtime = { version = "LuaJIT" },
                            diagnostics = { globals = { "vim" } },
                            workspace = { library = vim.api.nvim_get_runtime_file("", true), checkThirdParty = false },
                            telemetry = { enable = false },
                        },
                    },
                },
                rust_analyzer = {
                    settings = {
                        ["rust-analyzer"] = {
                            cargo = { allFeatures = true },
                            checkOnSave = { command = "clippy" },
                            procMacro = { enable = true },
                        },
                    },
                },
                ts_ls = {},
                pyright = {},
                gopls = {},
                clangd = {},
                bashls = {},
                dockerls = {},
                jsonls = {
                    settings = {
                        json = {
                            schemas = require("schemastore").json.schemas(),
                            validate = { enable = true },
                        },
                    },
                },
                yamlls = {
                    settings = {
                        yaml = {
                            schemaStore = { enable = true, url = "" },
                            schemas = require("schemastore").yaml.schemas(),
                        },
                    },
                },
                taplo = {},
                marksman = {},
            }

            require("mason").setup({
                ui = { border = "rounded", icons = { package_installed = "✓", package_pending = "➜", package_uninstalled = "✗" } },
            })

            require("mason-lspconfig").setup({
                ensure_installed = vim.tbl_keys(servers),
                automatic_installation = true,
            })

            for server, config in pairs(servers) do
                config.capabilities = capabilities
                lspconfig[server].setup(config)
            end

            -- Global LSP keymaps
            vim.api.nvim_create_autocmd("LspAttach", {
                group = vim.api.nvim_create_augroup("UserLspConfig", {}),
                callback = function(ev)
                    local opts = { buffer = ev.buf, silent = true }
                    vim.keymap.set("n", "gd", vim.lsp.buf.definition, opts)
                    vim.keymap.set("n", "gr", vim.lsp.buf.references, opts)
                    vim.keymap.set("n", "gD", vim.lsp.buf.declaration, opts)
                    vim.keymap.set("n", "gi", vim.lsp.buf.implementation, opts)
                    vim.keymap.set("n", "gt", vim.lsp.buf.type_definition, opts)
                    vim.keymap.set("n", "K", vim.lsp.buf.hover, opts)
                    vim.keymap.set("n", "<C-k>", vim.lsp.buf.signature_help, opts)
                    vim.keymap.set("n", "<leader>ca", vim.lsp.buf.code_action, opts)
                    vim.keymap.set("n", "<leader>rn", vim.lsp.buf.rename, opts)
                    vim.keymap.set("n", "<leader>f", function() vim.lsp.buf.format({ async = true }) end, opts)
                    vim.keymap.set("n", "<leader>wa", vim.lsp.buf.add_workspace_folder, opts)
                    vim.keymap.set("n", "<leader>wr", vim.lsp.buf.remove_workspace_folder, opts)
                    vim.keymap.set("n", "<leader>wl", function() print(vim.inspect(vim.lsp.buf.list_workspace_folders())) end, opts)
                end,
            })
        end,
    },

    -- -------------------------------------------------------------------------
    -- COMPLETION
    -- -------------------------------------------------------------------------
    {
        "hrsh7th/nvim-cmp",
        event = "InsertEnter",
        dependencies = {
            "hrsh7th/cmp-nvim-lsp",
            "hrsh7th/cmp-buffer",
            "hrsh7th/cmp-path",
            "hrsh7th/cmp-cmdline",
            "saadparwaiz1/cmp_luasnip",
            "L3MON4D3/LuaSnip",
            "rafamadriz/friendly-snippets",
            "onsails/lspkind.nvim",
        },
        config = function()
            local cmp = require("cmp")
            local luasnip = require("luasnip")
            local lspkind = require("lspkind")

            require("luasnip.loaders.from_vscode").lazy_load()

            cmp.setup({
                completion = { completeopt = "menu,menuone,noselect,preview" },
                snippet = {
                    expand = function(args) luasnip.lsp_expand(args.body) end,
                },
                window = {
                    completion = cmp.config.window.bordered({ winhighlight = "Normal:Pmenu,FloatBorder:Pmenu,CursorLine:PmenuSel,Search:None" }),
                    documentation = cmp.config.window.bordered({ winhighlight = "Normal:Pmenu,FloatBorder:Pmenu,CursorLine:PmenuSel,Search:None" }),
                },
                formatting = {
                    fields = { "kind", "abbr", "menu" },
                    format = lspkind.cmp_format({
                        mode = "symbol_text",
                        maxwidth = 50,
                        ellipsis_char = "...",
                        before = function(entry, vim_item)
                            vim_item.menu = ({
                                nvim_lsp = "[LSP]",
                                luasnip = "[Snip]",
                                buffer = "[Buf]",
                                path = "[Path]",
                            })[entry.source.name]
                            return vim_item
                        end,
                    }),
                },
                mapping = cmp.mapping.preset.insert({
                    ["<C-b>"] = cmp.mapping.scroll_docs(-4),
                    ["<C-f>"] = cmp.mapping.scroll_docs(4),
                    ["<C-Space>"] = cmp.mapping.complete(),
                    ["<C-e>"] = cmp.mapping.abort(),
                    ["<CR>"] = cmp.mapping.confirm({ select = true }),
                    ["<Tab>"] = cmp.mapping(function(fallback)
                        if cmp.visible() then
                            cmp.select_next_item()
                        elseif luasnip.expand_or_jumpable() then
                            luasnip.expand_or_jump()
                        else
                            fallback()
                        end
                    end, { "i", "s" }),
                    ["<S-Tab>"] = cmp.mapping(function(fallback)
                        if cmp.visible() then
                            cmp.select_prev_item()
                        elseif luasnip.jumpable(-1) then
                            luasnip.jump(-1)
                        else
                            fallback()
                        end
                    end, { "i", "s" }),
                }),
                sources = cmp.config.sources({
                    { name = "nvim_lsp", priority = 1000 },
                    { name = "luasnip", priority = 750 },
                    { name = "buffer", priority = 500 },
                    { name = "path", priority = 250 },
                }),
                experimental = { ghost_text = true },
            })

            -- Cmdline completion
            cmp.setup.cmdline({ "/", "?" }, {
                mapping = cmp.mapping.preset.cmdline(),
                sources = { { name = "buffer" } },
            })

            cmp.setup.cmdline(":", {
                mapping = cmp.mapping.preset.cmdline(),
                sources = cmp.config.sources({ { name = "path" } }, { { name = "cmdline" } }),
            })
        end,
    },

    -- -------------------------------------------------------------------------
    -- GIT
    -- -------------------------------------------------------------------------
    {
        "lewis6991/gitsigns.nvim",
        event = { "BufReadPre", "BufNewFile" },
        config = function()
            require("gitsigns").setup({
                signs = {
                    add = { text = "▎" },
                    change = { text = "▎" },
                    delete = { text = "" },
                    topdelete = { text = "" },
                    changedelete = { text = "▎" },
                    untracked = { text = "▎" },
                },
                signcolumn = true,
                numhl = false,
                linehl = false,
                word_diff = false,
                watch_gitdir = { interval = 1000, follow_files = true },
                attach_to_untracked = true,
                current_line_blame = false,
                current_line_blame_opts = { virt_text = true, virt_text_pos = "eol", delay = 1000, ignore_whitespace = false },
                sign_priority = 6,
                update_debounce = 100,
                status_formatter = nil,
                max_file_length = 40000,
                preview_config = { border = "rounded", style = "minimal", relative = "cursor", row = 0, col = 1 },
                on_attach = function(bufnr)
                    local gs = package.loaded.gitsigns
                    local function map(mode, l, r, opts)
                        opts = opts or {}
                        opts.buffer = bufnr
                        vim.keymap.set(mode, l, r, opts)
                    end
                    map("n", "]h", gs.next_hunk, { desc = "Next Hunk" })
                    map("n", "[h", gs.prev_hunk, { desc = "Prev Hunk" })
                    map("n", "<leader>hs", gs.stage_hunk, { desc = "Stage Hunk" })
                    map("n", "<leader>hr", gs.reset_hunk, { desc = "Reset Hunk" })
                    map("v", "<leader>hs", function() gs.stage_hunk({ vim.fn.line("."), vim.fn.line("v") }) end, { desc = "Stage Hunk" })
                    map("v", "<leader>hr", function() gs.reset_hunk({ vim.fn.line("."), vim.fn.line("v") }) end, { desc = "Reset Hunk" })
                    map("n", "<leader>hS", gs.stage_buffer, { desc = "Stage Buffer" })
                    map("n", "<leader>hu", gs.undo_stage_hunk, { desc = "Undo Stage Hunk" })
                    map("n", "<leader>hR", gs.reset_buffer, { desc = "Reset Buffer" })
                    map("n", "<leader>hp", gs.preview_hunk, { desc = "Preview Hunk" })
                    map("n", "<leader>hb", function() gs.blame_line({ full = true }) end, { desc = "Blame Line" })
                    map("n", "<leader>hd", gs.diffthis, { desc = "Diff This" })
                    map("n", "<leader>hD", function() gs.diffthis("~") end, { desc = "Diff This ~" })
                end,
            })
        end,
    },

    -- -------------------------------------------------------------------------
    -- OTHER
    -- -------------------------------------------------------------------------
    {
        "numToStr/Comment.nvim",
        event = { "BufReadPre", "BufNewFile" },
        config = function()
            require("Comment").setup({
                padding = true,
                sticky = true,
                ignore = "^$",
                toggler = { line = "gcc", block = "gbc" },
                opleader = { line = "gc", block = "gb" },
                extra = { above = "gcO", below = "gco", eol = "gcA" },
                mappings = { basic = true, extra = true },
            })
        end,
    },

    {
        "windwp/nvim-autopairs",
        event = "InsertEnter",
        config = function()
            require("nvim-autopairs").setup({
                check_ts = true,
                ts_config = { java = false },
                fast_wrap = { map = "<M-e>", chars = { "{", "[", "(", '"', "'" }, pattern = string.gsub([[ [%'%"%)%>%]%)%}%,] ]], "%s+", ""), offset = 0, end_key = "$", keys = "qwertyuiopzxcvbnmasdfghjkl", check_comma = true, highlight = "PmenuSel", highlight_grey = "LineNr" },
            })
            local cmp_autopairs = require("nvim-autopairs.completion.cmp")
            local cmp = require("cmp")
            cmp.event:on("confirm_done", cmp_autopairs.on_confirm_done())
        end,
    },

    {
        "kylechui/nvim-surround",
        version = "*",
        event = "VeryLazy",
        config = function()
            require("nvim-surround").setup({})
        end,
    },

    {
        "folke/trouble.nvim",
        dependencies = { "nvim-tree/nvim-web-devicons" },
        cmd = "Trouble",
        keys = {
            { "<leader>xx", "<cmd>Trouble diagnostics toggle<cr>", desc = "Diagnostics" },
            { "<leader>xX", "<cmd>Trouble diagnostics toggle filter.buf=0<cr>", desc = "Buffer Diagnostics" },
            { "<leader>cs", "<cmd>Trouble symbols toggle focus=false<cr>", desc = "Symbols" },
            { "<leader>cl", "<cmd>Trouble lsp toggle focus=false win.position=right<cr>", desc = "LSP Definitions" },
            { "<leader>xL", "<cmd>Trouble loclist toggle<cr>", desc = "Location List" },
            { "<leader>xQ", "<cmd>Trouble qflist toggle<cr>", desc = "Quickfix List" },
        },
        config = function()
            require("trouble").setup({
                auto_close = true,
                auto_open = false,
                auto_preview = true,
                auto_refresh = true,
                focus = false,
                follow = true,
                indent_guides = true,
                max_items = 200,
                multiline = true,
                pinned = false,
                warn_no_results = true,
                open_no_results = false,
                win = { type = "split", position = "right", size = 0.3 },
                preview = { type = "split", position = "right", size = 0.5 },
            })
        end,
    },

    {
        "folke/todo-comments.nvim",
        dependencies = { "nvim-lua/plenary.nvim" },
        event = "VeryLazy",
        config = function()
            require("todo-comments").setup({
                signs = true,
                sign_priority = 8,
                keywords = {
                    FIX = { icon = " ", color = "error", alt = { "FIXME", "BUG", "FIXIT", "ISSUE" } },
                    TODO = { icon = " ", color = "info" },
                    HACK = { icon = " ", color = "warning" },
                    WARN = { icon = " ", color = "warning", alt = { "WARNING", "XXX" } },
                    PERF = { icon = " ", alt = { "OPTIM", "PERFORMANCE", "OPTIMIZE" } },
                    NOTE = { icon = " ", color = "hint", alt = { "INFO" } },
                    TEST = { icon = "⏲ ", color = "test", alt = { "TESTING", "PASSED", "FAILED" } },
                },
                gui_style = { fg = "NONE", bg = "BOLD" },
                merge_keywords = true,
                highlight = { multiline = true, keyword = "wide", after = "", pattern = [[.*<(KEYWORDS)\s*:]], comments_only = true, max_line_len = 400 },
                colors = { error = { "DiagnosticError", "ErrorMsg", "#f38ba8" }, warning = { "DiagnosticWarning", "WarningMsg", "#f9e2af" }, info = { "DiagnosticInfo", "#89dceb" }, hint = { "DiagnosticHint", "#a6e3a1" }, default = { "Identifier", "#cba6f7" }, test = { "Identifier", "#fab387" } },
                search = { command = "rg", args = { "--color=never", "--no-heading", "--with-filename", "--line-number", "--column", "--smart-case" }, pattern = [[\b(KEYWORDS):]], },
            })
        end,
    },

    {
        "nvim-treesitter/nvim-treesitter-context",
        event = { "BufReadPost", "BufNewFile" },
    },

    {
        "b0o/SchemaStore.nvim",
        lazy = true,
    },

}, {
    ui = {
        border = "rounded",
        title = " Lazy ",
        title_pos = "center",
    },
    performance = {
        rtp = {
            disabled_plugins = {
                "gzip", "matchit", "matchparen", "netrwPlugin",
                "tarPlugin", "tohtml", "tutor", "zipPlugin",
            },
        },
    },
})

-- =============================================================================
-- THEME SWITCHING FUNCTION
-- =============================================================================
function _G.set_theme(theme)
    local themes = {
        catppuccin = function()
            vim.cmd.colorscheme("catppuccin")
            require("catppuccin").setup({ flavour = "mocha" })
        end,
        ["catppuccin-latte"] = function()
            vim.cmd.colorscheme("catppuccin")
            require("catppuccin").setup({ flavour = "latte" })
        end,
        ["catppuccin-frappe"] = function()
            vim.cmd.colorscheme("catppuccin")
            require("catppuccin").setup({ flavour = "frappe" })
        end,
        ["catppuccin-macchiato"] = function()
            vim.cmd.colorscheme("catppuccin")
            require("catppuccin").setup({ flavour = "macchiato" })
        end,
        dracula = function()
            vim.cmd.colorscheme("dracula")
        end,
        nord = function()
            vim.cmd.colorscheme("nord")
        end,
    }

    if themes[theme] then
        themes[theme]()
        vim.notify("Theme set to: " .. theme, vim.log.levels.INFO)
    else
        vim.notify("Unknown theme: " .. theme, vim.log.levels.ERROR)
    end
end

-- Command to switch theme
vim.api.nvim_create_user_command("Theme", function(opts)
    _G.set_theme(opts.args)
end, { nargs = 1, complete = function() return { "catppuccin", "catppuccin-latte", "catppuccin-frappe", "catppuccin-macchiato", "dracula", "nord" } end })

print("Neovim configuration loaded!")