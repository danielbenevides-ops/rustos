#!/usr/bin/env node

/**
 * Generate language server configurations for rustOS development
 * Creates settings for rust-analyzer, clangd, lua-language-server
 */

const fs = require('fs');
const path = require('path');

const CONFIG_DIR = path.join(__dirname, 'config');
const VSCODE_DIR = path.join(process.env.HOME || process.env.USERPROFILE, '.config', 'Code', 'User');

function ensureDir(dir) {
    if (!fs.existsSync(dir)) {
        fs.mkdirSync(dir, { recursive: true });
    }
}

function generateRustAnalyzerConfig() {
    return {
        "rust-analyzer.checkOnSave.command": "clippy",
        "rust-analyzer.checkOnSave.allFeatures": true,
        "rust-analyzer.checkOnSave.extraArgs": [
            "--",
            "-D", "warnings",
            "-W", "clippy::all",
            "-W", "clippy::pedantic",
            "-W", "clippy::nursery",
            "-W", "clippy::cargo"
        ],
        "rust-analyzer.cargo.allFeatures": true,
        "rust-analyzer.cargo.buildScripts.enable": true,
        "rust-analyzer.cargo.features": [],
        "rust-analyzer.cargo.target": "x86_64-unknown-linux-gnu",
        "rust-analyzer.completion.autoimport.enable": true,
        "rust-analyzer.completion.postfix.enable": true,
        "rust-analyzer.diagnostics.enable": true,
        "rust-analyzer.diagnostics.experimental.enable": true,
        "rust-analyzer.files.excludeDirs": [
            "target",
            ".git",
            "hostdir"
        ],
        "rust-analyzer.hover.actions.enable": true,
        "rust-analyzer.hover.memoryLayout.enable": true,
        "rust-analyzer.imports.granularity.enforce": true,
        "rust-analyzer.imports.group.enable": true,
        "rust-analyzer.imports.prefix": "self",
        "rust-analyzer.inlayHints.bindingModeHints.enable": true,
        "rust-analyzer.inlayHints.chainingHints.enable": true,
        "rust-analyzer.inlayHints.closureReturnTypeHints.enable": true,
        "rust-analyzer.inlayHints.lifetimeElisionHints.enable": "always",
        "rust-analyzer.inlayHints.typeHints.enable": true,
        "rust-analyzer.lens.enable": true,
        "rust-analyzer.lens.debug.enable": true,
        "rust-analyzer.lens.run.enable": true,
        "rust-analyzer.lens.methodReferences.enable": true,
        "rust-analyzer.lens.implementations.enable": true,
        "rust-analyzer.procMacro.enable": true,
        "rust-analyzer.procMacro.attributes.enable": true,
        "rust-analyzer.procMacro.server": null,
        "rust-analyzer.rustfmt.extraArgs": ["--config", "hard_tabs=false,tab_spaces=4"],
        "rust-analyzer.rustfmt.overrideCommand": null,
        "rust-analyzer.semanticHighlighting.operator.enable": true,
        "rust-analyzer.semanticHighlighting.punctuation.enable": true,
        "rust-analyzer.semanticHighlighting.specialization.enable": true,
        "rust-analyzer.signatureInfo.detail": true,
        "rust-analyzer.signatureInfo.documentation.enable": true,
        "rust-analyzer.workspace.symbol.search.scope": "workspace",
        "rust-analyzer.workspace.symbol.search.kind": "all_symbols"
    };
}

function generateClangdConfig() {
    return {
        "clangd.arguments": [
            "-j=4",
            "--background-index",
            "--clang-tidy",
            "--clang-tidy-checks=*,-llvm-header-guard,-google-readability-todo,-modernize-use-trailing-return-type,-readability-identifier-length",
            "--header-insertion=never",
            "--completion-style=detailed",
            "--function-arg-placeholders=false",
            "--rename-file-limit=0",
            "--compile-commands-dir=${workspaceFolder}/build",
            "--fallback-style=Google",
            "--query-driver=/usr/bin/cc,/usr/bin/gcc,/usr/bin/clang",
            "--all-scopes-completion",
            "--cross-file-rename",
            "--enable-config",
            "--log=error"
        ],
        "clangd.checkUpdates": false,
        "clangd.enable": true,
        "clangd.path": "clangd",
        "clangd.semanticHighlighting": true
    };
}

function generateLuaLSConfig() {
    return {
        "Lua.runtime.version": "Lua 5.4",
        "Lua.runtime.path": [
            "?.lua",
            "?/init.lua",
            "?/?.lua"
        ],
        "Lua.workspace.library": [
            "${3rd}/luv/library",
            "${workspaceFolder}/.config/nvim",
            "/usr/share/lua/5.4"
        ],
        "Lua.workspace.checkThirdParty": false,
        "Lua.workspace.maxPreload": 2000,
        "Lua.workspace.preloadFileSize": 1000,
        "Lua.diagnostics.enable": true,
        "Lua.diagnostics.globals": [
            "vim",
            "awesome",
            "client",
            "root",
            "screen",
            "mouse",
            "keygrabber",
            "timer",
            "dbus",
            "lfs",
            "cairo",
            "gears",
            "wibox",
            "awful",
            "beautiful",
            "naughty",
            "menubar",
            "hotkeys_popup",
            "declarative",
            "ruled"
        ],
        "Lua.diagnostics.disable": [
            "lowercase-global",
            "undefined-global"
        ],
        "Lua.diagnostics.severity": {
            "undefined-global": "Warning"
        },
        "Lua.format.enable": true,
        "Lua.format.defaultConfig": {
            "indent_style": "space",
            "indent_size": "4",
            "continuation_indent_size": "4",
            "quote_style": "double",
            "max_line_length": "120",
            "table_separator_style": "comma",
            "trailing_table_separator": "smart",
            "detect_end_of_line": true,
            "end_of_line": "lf"
        },
        "Lua.completion.enable": true,
        "Lua.completion.keywordSnippet": "Both",
        "Lua.completion.callSnippet": "Both",
        "Lua.completion.displayContext": 5,
        "Lua.hover.enable": true,
        "Lua.hover.viewString": true,
        "Lua.hover.viewNumber": true,
        "Lua.signatureHelp.enable": true,
        "Lua.telemetry.enable": false
    };
}

function generateVscodeSettings() {
    return {
        ...generateRustAnalyzerConfig(),
        ...generateClangdConfig(),
        "lua": generateLuaLSConfig(),
        "[rust]": {
            "editor.defaultFormatter": "rust-lang.rust-analyzer",
            "editor.formatOnSave": true,
            "editor.codeActionsOnSave": {
                "source.fixAll": "explicit",
                "source.organizeImports": "explicit"
            }
        },
        "[c]": {
            "editor.defaultFormatter": "llvm-vs-code-extensions.vscode-clangd",
            "editor.formatOnSave": true
        },
        "[cpp]": {
            "editor.defaultFormatter": "llvm-vs-code-extensions.vscode-clangd",
            "editor.formatOnSave": true
        },
        "[lua]": {
            "editor.defaultFormatter": "sumneko.lua",
            "editor.formatOnSave": true
        },
        "[toml]": {
            "editor.defaultFormatter": "tamasfe.even-better-toml",
            "editor.formatOnSave": true
        },
        "[yaml]": {
            "editor.defaultFormatter": "redhat.vscode-yaml",
            "editor.formatOnSave": true
        },
        "[json]": {
            "editor.defaultFormatter": "vscode.json-language-features",
            "editor.formatOnSave": true
        },
        "files.associations": {
            "*.template": "xbps-template",
            "*.kdl": "kdl",
            "config.kdl": "kdl",
            "*.service": "systemd"
        },
        "editor.tabSize": 4,
        "editor.insertSpaces": true,
        "editor.detectIndentation": true,
        "editor.trimAutoWhitespace": true,
        "editor.insertFinalNewline": true,
        "editor.trimFinalNewlines": true,
        "files.eol": "\n",
        "files.encoding": "utf8",
        "search.exclude": {
            "**/target": true,
            "**/hostdir": true,
            "**/.git": true,
            "**/build": true,
            "**/dist": true
        },
        "files.watcherExclude": {
            "**/target/**": true,
            "**/hostdir/**": true,
            "**/.git/**": true,
            "**/build/**": true
        }
    };
}

function writeConfig() {
    ensureDir(CONFIG_DIR);

    const settings = generateVscodeSettings();
    const settingsPath = path.join(CONFIG_DIR, 'settings.json');
    fs.writeFileSync(settingsPath, JSON.stringify(settings, null, 2));
    console.log(`Generated ${settingsPath}`);

    // Generate clangd config file
    const clangdConfig = generateClangdConfigFile();
    const clangdPath = path.join(CONFIG_DIR, '.clangd');
    fs.writeFileSync(clangdPath, clangdConfig);
    console.log(`Generated ${clangdPath}`);

    // Generate rust-analyzer config file
    const rustAnalyzerConfig = generateRustAnalyzerConfigFile();
    const rustAnalyzerPath = path.join(CONFIG_DIR, 'rust-analyzer.toml');
    fs.writeFileSync(rustAnalyzerPath, rustAnalyzerConfig);
    console.log(`Generated ${rustAnalyzerPath}`);

    // Generate lua-language-server config
    const luaLSConfig = generateLuaLSConfigFile();
    const luaLSPath = path.join(CONFIG_DIR, '.luarc.json');
    fs.writeFileSync(luaLSPath, JSON.stringify(luaLSConfig, null, 2));
    console.log(`Generated ${luaLSPath}`);

    console.log('\nConfiguration files generated in:', CONFIG_DIR);
    console.log('To apply to VS Code, copy settings.json to:', VSCODE_DIR);
}

function generateClangdConfigFile() {
    return `# clangd configuration for rustOS
# Generated by rustOS dev tools

CompileFlags:
  Add: [
    -Wall,
    -Wextra,
    -Wpedantic,
    -Werror,
    -std=c11,
    -D_GNU_SOURCE,
    -D_POSIX_C_SOURCE=200809L
  ]
  Remove: [
    -Wno-*
  ]

CompilationDatabase: build

Diagnostics:
  ClangTidy:
    Add: [
      "*",
      "-llvm-header-guard",
      "-google-readability-todo",
      "-modernize-use-trailing-return-type",
      "-readability-identifier-length"
    ]
    Remove: []
  UnusedIncludes: Strict
  MissingIncludes: Strict

Index:
  Background: Build
  StandardLibrary: true

InlayHints:
  Designators: true
  ParameterNames: true
  DeducedTypes: true

Completion:
  AllScopes: true
  Include:
    Suffixes: [".h", ".hpp", ".inc"]
    Blocklist: []

Hover:
  ShowAKA: true

Rename:
  FileLimit: 0
`;
}

function generateRustAnalyzerConfigFile() {
    return `# rust-analyzer configuration for rustOS
# Generated by rustOS dev tools

[check]
command = "clippy"
allTargets = true
allFeatures = true
extraArgs = [
    "--",
    "-D", "warnings",
    "-W", "clippy::all",
    "-W", "clippy::pedantic",
    "-W", "clippy::nursery",
    "-W", "clippy::cargo"
]

[cargo]
allFeatures = true
buildScripts = { enable = true }
target = "x86_64-unknown-linux-gnu"

[completion]
autoimport = { enable = true }
postfix = { enable = true }
snippets = { custom = {} }

[diagnostics]
enable = true
experimental = { enable = true }
disabled = []

[files]
excludeDirs = ["target", ".git", "hostdir"]

[hover]
actions = { enable = true }
memoryLayout = { enable = true }
links = { enable = true }

[imports]
granularity = { enforce = true }
group = { enable = true }
prefix = "self"
merge = { glob = true }

[inlayHints]
bindingModeHints = { enable = true }
chainingHints = { enable = true }
closureReturnTypeHints = { enable = true }
lifetimeElisionHints = { enable = "always" }
typeHints = { enable = true }
parameterNames = { enable = true }
discriminantHints = { enable = true }

[lens]
enable = true
debug = { enable = true }
run = { enable = true }
methodReferences = { enable = true }
implementations = { enable = true }

[procMacro]
enable = true
attributes = { enable = true }
server = null

[rustfmt]
extraArgs = ["--config", "hard_tabs=false,tab_spaces=4"]
overrideCommand = null

[semanticHighlighting]
operator = { enable = true }
punctuation = { enable = true }
specialization = { enable = true }
strings = { enable = true }
numbers = { enable = true }

[signatureInfo]
detail = true
documentation = { enable = true }

[workspace]
symbol = { search = { scope = "workspace", kind = "all_symbols" } }
`;
}

function generateLuaLSConfigFile() {
    return {
        runtime: {
            version: "Lua 5.4",
            path: ["?.lua", "?/init.lua", "?/?.lua"]
        },
        workspace: {
            library: [
                "${3rd}/luv/library",
                "${workspaceFolder}/.config/nvim",
                "/usr/share/lua/5.4"
            ],
            checkThirdParty: false,
            maxPreload: 2000,
            preloadFileSize: 1000
        },
        diagnostics: {
            enable: true,
            globals: [
                "vim", "awesome", "client", "root", "screen", "mouse",
                "keygrabber", "timer", "dbus", "lfs", "cairo", "gears",
                "wibox", "awful", "beautiful", "naughty", "menubar",
                "hotkeys_popup", "declarative", "ruled"
            ],
            disable: ["lowercase-global", "undefined-global"],
            severity: { "undefined-global": "Warning" }
        },
        format: {
            enable: true,
            defaultConfig: {
                indent_style: "space",
                indent_size: "4",
                continuation_indent_size: "4",
                quote_style: "double",
                max_line_length: "120",
                table_separator_style: "comma",
                trailing_table_separator: "smart",
                detect_end_of_line: true,
                end_of_line: "lf"
            }
        },
        completion: {
            enable: true,
            keywordSnippet: "Both",
            callSnippet: "Both",
            displayContext: 5
        },
        hover: {
            enable: true,
            viewString: true,
            viewNumber: true
        },
        signatureHelp: { enable: true },
        telemetry: { enable: false }
    };
}

// Run if called directly
if (require.main === module) {
    writeConfig();
}

module.exports = {
    generateVscodeSettings,
    generateClangdConfigFile,
    generateRustAnalyzerConfigFile,
    generateLuaLSConfigFile
};