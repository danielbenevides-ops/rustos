#!/usr/bin/env node

/**
 * Generate debug launch configurations for rustOS
 * Supports CodeLLDB, GDB, and Delve
 */

const fs = require('fs');
const path = require('path');

const VSCODE_DIR = '.vscode';
const LAUNCH_FILE = path.join(VSCODE_DIR, 'launch.json');

function ensureDir(dir) {
    if (!fs.existsSync(dir)) {
        fs.mkdirSync(dir, { recursive: true });
    }
}

function generateLaunchConfig() {
    return {
        version: "0.2.0",
        configurations: [
            // Rust - CodeLLDB
            {
                name: "Rust: Debug (CodeLLDB)",
                type: "lldb",
                request: "launch",
                program: "${workspaceFolder}/target/debug/${workspaceFolderBasename}",
                args: [],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                sourceLanguages: ["rust"],
                initCommands: [
                    "command alias p print",
                    "command alias bt thread backtrace all",
                    "command alias frame frame variable"
                ],
                preLaunchTask: "cargo build"
            },
            {
                name: "Rust: Debug Test (CodeLLDB)",
                type: "lldb",
                request: "launch",
                program: "${workspaceFolder}/target/debug/deps/${workspaceFolderBasename}-*",
                args: [],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                sourceLanguages: ["rust"],
                preLaunchTask: "cargo test --no-run"
            },
            {
                name: "Rust: Attach to Process (CodeLLDB)",
                type: "lldb",
                request: "attach",
                pid: "${command:pickProcess}",
                stopOnEntry: false,
                sourceLanguages: ["rust"]
            },
            {
                name: "Rust: Debug Unit Test (CodeLLDB)",
                type: "lldb",
                request: "launch",
                program: "${workspaceFolder}/target/debug/deps/${workspaceFolderBasename}-*",
                args: ["--test-threads=1", "--nocapture"],
                cwd: "${workspaceFolder}",
                env: {
                    RUST_BACKTRACE: "1",
                    RUST_LOG: "debug"
                },
                stopOnEntry: false,
                sourceLanguages: ["rust"]
            },

            // Rust - GDB
            {
                name: "Rust: Debug (GDB)",
                type: "gdb",
                request: "launch",
                program: "${workspaceFolder}/target/debug/${workspaceFolderBasename}",
                args: [],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                setupCommands: [
                    {
                        text: "set print pretty on",
                        description: "Enable pretty printing",
                        ignoreFailures: false
                    },
                    {
                        text: "set print object on",
                        description: "Print object types",
                        ignoreFailures: false
                    },
                    {
                        text: "set print static-members on",
                        description: "Print static members",
                        ignoreFailures: false
                    },
                    {
                        text: "set print vtbl on",
                        description: "Print vtables",
                        ignoreFailures: false
                    }
                ],
                preLaunchTask: "cargo build"
            },
            {
                name: "Rust: Debug with GDB (Remote)",
                type: "gdb",
                request: "launch",
                program: "${workspaceFolder}/target/debug/${workspaceFolderBasename}",
                args: [],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                target: "localhost:1234",
                remote: true,
                gdbpath: "gdb",
                autorun: [
                    "set pagination off",
                    "set print pretty on"
                ]
            },

            // C/C++ - CodeLLDB
            {
                name: "C/C++: Debug (CodeLLDB)",
                type: "lldb",
                request: "launch",
                program: "${workspaceFolder}/build/${workspaceFolderBasename}",
                args: [],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                sourceLanguages: ["c", "cpp"],
                initCommands: [
                    "command alias p print",
                    "command alias bt thread backtrace all"
                ],
                preLaunchTask: "meson build"
            },
            {
                name: "C/C++: Debug (GDB)",
                type: "gdb",
                request: "launch",
                program: "${workspaceFolder}/build/${workspaceFolderBasename}",
                args: [],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                setupCommands: [
                    { text: "set print pretty on", ignoreFailures: false },
                    { text: "set print object on", ignoreFailures: false }
                ],
                preLaunchTask: "meson build"
            },

            // Go - Delve
            {
                name: "Go: Debug (Delve)",
                type: "go",
                request: "launch",
                mode: "debug",
                program: "${workspaceFolder}",
                args: [],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                showLog: true,
                buildFlags: "-tags=debug",
                env: {
                    GOFLAGS: "-buildvcs=false"
                }
            },
            {
                name: "Go: Debug Test (Delve)",
                type: "go",
                request: "launch",
                mode: "test",
                program: "${workspaceFolder}",
                args: ["-test.v", "-test.run", "${selectedText}"],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                showLog: true
            },
            {
                name: "Go: Attach (Delve)",
                type: "go",
                request: "attach",
                mode: "local",
                processId: "${command:pickProcess}",
                cwd: "${workspaceFolder}",
                showLog: true
            },
            {
                name: "Go: Debug Remote (Delve)",
                type: "go",
                request: "launch",
                mode: "remote",
                remotePath: "${workspaceFolder}",
                port: 2345,
                host: "127.0.0.1",
                program: "${workspaceFolder}",
                cwd: "${workspaceFolder}",
                showLog: true
            },

            // Python - debugpy
            {
                name: "Python: Debug",
                type: "python",
                request: "launch",
                program: "${workspaceFolder}/src/main.py",
                args: [],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                console: "integratedTerminal",
                justMyCode: true,
                env: {
                    PYTHONPATH: "${workspaceFolder}/src"
                }
            },
            {
                name: "Python: Debug Test (pytest)",
                type: "python",
                request: "launch",
                module: "pytest",
                args: ["-v", "--tb=short", "${workspaceFolder}/tests"],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                console: "integratedTerminal",
                justMyCode: true
            },

            // Node.js
            {
                name: "Node.js: Debug",
                type: "node",
                request: "launch",
                program: "${workspaceFolder}/src/index.js",
                args: [],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                console: "integratedTerminal",
                env: {
                    NODE_ENV: "development"
                },
                sourceMaps: true,
                outFiles: ["${workspaceFolder}/dist/**/*.js"]
            },

            // Zig
            {
                name: "Zig: Debug",
                type: "lldb",
                request: "launch",
                program: "${workspaceFolder}/zig-out/bin/${workspaceFolderBasename}",
                args: [],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                sourceLanguages: ["zig"],
                preLaunchTask: "zig build"
            },

            // Embedded/Remote
            {
                name: "Embedded: Debug (OpenOCD + GDB)",
                type: "gdb",
                request: "launch",
                program: "${workspaceFolder}/target/thumbv7em-none-eabihf/debug/${workspaceFolderBasename}",
                args: [],
                cwd: "${workspaceFolder}",
                stopOnEntry: true,
                target: "localhost:3333",
                remote: true,
                gdbpath: "gdb-multiarch",
                autorun: [
                    "target extended-remote localhost:3333",
                    "monitor reset halt",
                    "load",
                    "monitor reset init"
                ],
                setupCommands: [
                    { text: "set print pretty on", ignoreFailures: false }
                ]
            },
            {
                name: "Embedded: Debug (probe-rs + CodeLLDB)",
                type: "lldb",
                request: "launch",
                program: "${workspaceFolder}/target/thumbv7em-none-eabihf/debug/${workspaceFolderBasename}",
                args: [],
                cwd: "${workspaceFolder}",
                stopOnEntry: true,
                sourceLanguages: ["rust"],
                initCommands: [
                    "target create ${workspaceFolder}/target/thumbv7em-none-eabihf/debug/${workspaceFolderBasename}",
                    "probe-rs attach --chip STM32F407VG --speed 4000"
                ],
                preLaunchTask: "cargo build --target thumbv7em-none-eabihf"
            },

            // XBPS Package Debug
            {
                name: "XBPS: Debug Build",
                type: "lldb",
                request: "launch",
                program: "/usr/bin/xbps-src",
                args: ["pkg", "${workspaceFolder}/xbps/${workspaceFolderBasename}.template"],
                cwd: "${workspaceFolder}",
                stopOnEntry: false,
                sourceLanguages: ["shell"],
                env: {
                    XBPS_DISTDIR: "${workspaceFolder}",
                    XBPS_HOSTDIR: "${workspaceFolder}/hostdir"
                }
            },

            // Composite configurations
            {
                name: "Full Stack: Client + Server",
                type: "node",
                request: "launch",
                program: "${workspaceFolder}/server/target/debug/server",
                args: [],
                cwd: "${workspaceFolder}/server",
                console: "integratedTerminal",
                preLaunchTask: "cargo build --manifest-path server/Cargo.toml"
            }
        ],
        compounds: [
            {
                name: "Rust: Client + Server",
                configurations: ["Rust: Debug (CodeLLDB)", "Rust: Debug Test (CodeLLDB)"],
                stopAll: true
            },
            {
                name: "Go: Client + Server",
                configurations: ["Go: Debug (Delve)", "Go: Debug Test (Delve)"],
                stopAll: true
            },
            {
                name: "Full Stack Debug",
                configurations: ["Rust: Debug (CodeLLDB)", "Go: Debug (Delve)"],
                stopAll: true
            }
        ]
    };
}

function generateTasksConfig() {
    return {
        version: "2.0.0",
        tasks: [
            {
                label: "cargo build",
                type: "cargo",
                command: "build",
                args: ["--workspace"],
                problemMatcher: ["$rustc"],
                group: { kind: "build", isDefault: true },
                detail: "Build all workspace packages"
            },
            {
                label: "cargo build --release",
                type: "cargo",
                command: "build",
                args: ["--workspace", "--release"],
                problemMatcher: ["$rustc"],
                group: "build"
            },
            {
                label: "cargo test --no-run",
                type: "cargo",
                command: "test",
                args: ["--workspace", "--no-run"],
                problemMatcher: ["$rustc"],
                group: "test"
            },
            {
                label: "cargo clippy",
                type: "cargo",
                command: "clippy",
                args: ["--workspace", "--all-targets", "--", "-D", "warnings"],
                problemMatcher: ["$rustc"],
                group: "build"
            },
            {
                label: "cargo fmt",
                type: "cargo",
                command: "fmt",
                args: ["--all", "--", "--check"],
                problemMatcher: [],
                group: "build"
            },
            {
                label: "meson build",
                type: "shell",
                command: "meson",
                args: ["setup", "build", "--buildtype=debug"],
                options: { cwd: "${workspaceFolder}" },
                problemMatcher: ["$gcc"],
                group: { kind: "build", isDefault: true }
            },
            {
                label: "meson compile",
                type: "shell",
                command: "meson",
                args: ["compile", "-C", "build"],
                options: { cwd: "${workspaceFolder}" },
                problemMatcher: ["$gcc"],
                group: "build"
            },
            {
                label: "zig build",
                type: "shell",
                command: "zig",
                args: ["build"],
                options: { cwd: "${workspaceFolder}" },
                problemMatcher: [],
                group: { kind: "build", isDefault: true }
            },
            {
                label: "xbps-src pkg",
                type: "shell",
                command: "./xbps-src",
                args: ["pkg", "${fileBasenameNoExtension}"],
                options: { cwd: "${workspaceFolder}" },
                problemMatcher: [],
                group: "build"
            },
            {
                label: "docker build",
                type: "shell",
                command: "docker",
                args: ["build", "-t", "${workspaceFolderBasename}:dev", "."],
                options: { cwd: "${workspaceFolder}" },
                problemMatcher: [],
                group: "build"
            }
        ]
    };
}

function writeConfigs() {
    ensureDir(VSCODE_DIR);

    const launch = generateLaunchConfig();
    fs.writeFileSync(LAUNCH_FILE, JSON.stringify(launch, null, 2));
    console.log(`Generated ${LAUNCH_FILE}`);

    const tasks = generateTasksConfig();
    const tasksFile = path.join(VSCODE_DIR, 'tasks.json');
    fs.writeFileSync(tasksFile, JSON.stringify(tasks, null, 2));
    console.log(`Generated ${tasksFile}`);

    console.log('\nDebug configurations generated!');
    console.log('Supported debuggers:');
    console.log('  - CodeLLDB (Rust, C/C++, Zig)');
    console.log('  - GDB (Rust, C/C++, Embedded)');
    console.log('  - Delve (Go)');
    console.log('  - debugpy (Python)');
    console.log('  - Node.js built-in');
}

if (require.main === module) {
    writeConfigs();
}

module.exports = {
    generateLaunchConfig,
    generateTasksConfig
};